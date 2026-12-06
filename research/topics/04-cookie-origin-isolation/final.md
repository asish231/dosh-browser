# Final — 04-cookie-origin-isolation (ACCEPTED, 9.2 — round 3 of 3)

**Status:** ACCEPTED per 10-scores-v3.md (E 9.5 / F 9.0 / I 9.0 / N 9.5 / R 9.0 → avg **9.2** ≥ 8.0). This is the implementable design: one self-contained document carrying the accepted v3 deltas (09-revision-final.md) on top of the surviving v2 (06-research-v2.md). Every code fact below was verified by read/grep/run across three rounds; the final pass re-ran the full suite independently (310 passed / 10 failed, membership stable across four reproductions).

**What this design kills:**

1. **Cross-origin cookie residue read + injection** through the reused runtime seam (the audit's Tier-0 finding — the read leak needs NO drain at all: inline scripts read the prior origin's residue from the reused runtime).
2. **The live HttpOnly bug** — `document.cookie` returns HttpOnly values today, and a JS write mints real HttpOnly cookies (`capitalize_attr` preserves `"httponly"`, session.rs:2351; the seam stores `attrs_string()`, runtime.rs:399-402; D₁ re-adds attrs, session.rs:452-464).
3. **The Python wildcard replay** — `httpx.Cookies.set(name, value)` with empty domain replays to every host; the Loom eviction→restore chain replays a session's cookies cross-host.
4. **The cookie anchor red** — `test_expired_cookie_removed_not_resurrected` (session.rs:2687): the drain's deletion push `format!("{n}=; Max-Age=0; {attrs}")` embeds unstripped attrs, so a stored future `Expires` overrides the `Max-Age=0` and the cookie resurrects.
5. **The dead Loom restore leg** — `loom_{sid}_{ts}` checkpoint ids never match `_restore_locked`'s bare-`sid` prefix test; restore silently yields a fresh empty session (monitors and clearance-resume inherit this hole today).

---

## 1. The store (Rust core, `cookie_store.rs`, ~600-750 LOC — PR-C/PR-D)

### 1.1 Record model and key

- Record: `{partition, name, value, domain, host_only, path, secure, http_only, same_site, expires, created_at}`.
- Store key: `(partition, domain, host_only, path, name)` — the 6265bis identity (host_only in the key kills the v1 HostOnly/Suffix string collision, the research's own M5/N1 exhibit).
- `created_at = epoch_secs_f64()` (session.rs:2104-2109): ulp is 2⁻²² s ≈ 0.24 µs at present epochs — sub-µs same-bucket ties are real, and the **server writer** (multi-`Set-Cookie` responses, 2-5 cookies in one `set_cookies` call) is the co-equal tie source. Retained on upsert per §5.3 step 11.3; restore preserves it, never re-stamps.

### 1.2 Concurrency contract

- **One `std::sync::RwLock`** around the nested index maps + records. The store is handed to reqwest via `cookie_provider<C: cookie::CookieStore + 'static>(Arc<C>)` (async_impl/client.rs:1208-1215); the trait is `Send + Sync` and the store lives inside the Send+Sync Client, called from tokio workers under `block_in_place(|| handle.block_on(...))` (runtime.rs:527-529) — **a plain `HashMap` store does not compile; the locking cannot be skipped mid-PR.**
- **Per-session stores, no global lock:** each `NetworkEngine::new` builds its own jar (network.rs:156-157); each `Session::new` its own engine (session.rs:240). 120 concurrent sessions = 120 independent stores. Worst case ≈ 10³ ops/s/store (the pathological js anchor + ~50 wire lookups/s); writer duty cycle 0.005-0.025%.
- **Lock scope: clone-k-then-sort.** Acquire read → L candidate lookups → clone the k matched records → release → §5.4 sort/filter outside the lock. Rejected: sort-under-lock (at E3's degenerate 500-record anchor it runs ~10³ Θ(k log k) sorts/s under the read lock while Set-Cookie harvests queue on the write lock; the clone costs ~50 µs/read ≈ 5% of one core at 10³/s — the figure E3 already discloses). Parse happens *before* the write lock; the write path is ≤ L hash hops + upsert, O(1) amortized. The optional store-version counter (sort-result cache) is an optimization, not a dependency. Fleet-wide at the pathological anchor: 120 × (0.5-5% of a core) ≈ 0.6-6 cores — bounded.

### 1.3 Three projections, one record set

The agent-evidence projection is the load-bearing fix (the two-projection v1 blinded every agent consumer — login verdicts read exactly the HttpOnly-marked hint names):

- `wire(u, t)` — server-facing; **includes** http_only.
- `js(u, t)` — `document.cookie`; §5.6: **excludes** http_only, **refuses** http_only writes.
- `agent_evidence(u, t)` — all records matching the current tab's origin, **including http_only**, returned as RECORDS.

`current_cookies()` becomes a **derived** name→value view (first record per name in §5.4 order — deterministic, never last-insert-wins), so presence-only consumers compile unchanged; `current_cookie_records()` is the new internal record API (06-research-v2.md:39).

### 1.4 Write-path rules — three writer classes, all enforcing §5.3

- **Server writer** (set-from-response, anchored at the **response URL**, never a declared foreign domain): full §5.3 steps 5-7 domain rejection. The drain's D₁ bare re-add dies with the swap.
- **JS writer** (`document.cookie` setter, anchored at the document origin):
  - **(a) A JS write carrying `HttpOnly` is ignored entirely** — nothing stored, nothing visible (RFC 6265 §5.3 step 10 / 6265bis §5.7 step 15, verified verbatim from the primary source: "abort these steps and ignore the cookie entirely"). Strip-and-store — the v2's rule (a) — was a spec violation AND fingerprint-observable (a browser leaves nothing where a stripped cookie would leave a visible non-HttpOnly twin). Rule (b), the overwrite-abort (§5.3 step 11.2), was already conformant and stands.
  - Foreign-Domain JS writes rejected at the writer (today's live `DomainMismatch` rejection must not regress); `__Secure-`/`__Host-` prefix policy wired in (security.rs:65-103 exists, zero production callers today).
- **Agent writer** (`Session::set_cookie` / checkpoint restore / programmatic writers — the **principal**): retains HttpOnly write rights, anchored at an explicit URL. Python's hardcoded foreign-domain writers (mcp.py:304/307) re-anchor at the session's current URL through this class — a flagged design decision in the migration PR, never a silent pass-through.

**Abort rules (complete list):** JS+HttpOnly create → ignore entirely; JS overwrite of http_only → abort; any-writer foreign-Domain → reject (§5.3 steps 5-7); public-suffix `Domain` → deny via the embedded PSL subset (single-label + the trackers.py multi-level set, ~66 entries; the exotic-suffix residue disclosed). SameSite: stored, enforcement deferred, disclosed in caps.

### 1.5 Imposed ordering — the six-key sort (§5.4)

**`path length DESC, created_at ASC, name ASC, domain ASC, host_only DESC, path ASC`** — imposed by explicit sort at projection; NEVER inherited from container order (cookie_store 0.22.1 has no creation-time field — topic 01's independent grep confirms; today's wire order is per-process random).

- The `path ASC` tie-break is the round-3 fix. On wire/js it never fires: every matching cookie-path is a `/`-boundary prefix of the request path (§5.1.4), and two equal-length prefixes of the same string are the same string — equal path length ⟹ equal path there.
- But `agent_evidence` and the audit view are **per-origin, not path-matched**: same-name/same-domain/same-host_only records at *different equal-length paths* tie under all five v2 keys, and the derived collapse would pick values in **HashMap iteration order** — nondeterminism re-entering through the exact mechanism the design exists to fix (the concrete pair: host-only `sid=""` at `/aa` and host-only `sid="abc"` at `/bb`, same `example.com`, same created_at bucket).
- Totality is structural: within one projection call the partition is constant, so two distinct matched records differ in ≥1 of (name, domain, host_only, path) — the final keys enumerate exactly those. `value ASC` is unnecessary: identical key tuples cannot occur twice (the tuple is the store key).

### 1.6 Candidate-domain index

`(partition, domain) → path → name`. §5.1.3 rule 2 makes the domain-match candidates for host H exactly `{H} ∪ {H[i..] : H[i−1] = '.'}` — at most labels(H)+1 lookups (L, exact bound). This is the shippability condition for `document.cookie` at the 500-cookie/3×10³-record anchor: Θ(labels + k_matched), not Θ(|Σ|). **Ties in tests are manufactured by direct record construction with equal `created_at`** (production stamps `epoch_secs_f64()` with no injection seam); run the ordering test ≥2×.

### 1.7 Audit view

`cookies --all-origins` (operator surface, topic-04-owned): metadata only — names, attrs, domains, paths, expiry; **no values**, hence no reveal gate (the invariant's clean case: no value leaves the store). The per-origin `cookies` command keeps today's surface: names-only default, `values=len` ungated, `values=raw` gated + audited.

### 1.8 The drain

Deleted with the swap: the seam drain's 13 production call sites go; expiry/tombstone logic lives **inside the store**, where it always should have. No transport adapter ever sees a drain op (topic 01's interim provider surface has none: add-cookie-str / ordered-matches-for-URL / set-from-response / clear-domain).

## 2. The consumers (Rust)

Ten consumers of the record/derived APIs; the four **value-reading** consumers — login verdict (session.rs:1602), OTP verdict (:1705), `state.diff` (shell.rs:1288-1301), the `values=raw` branch — migrate to **any-record semantics**: `records.iter().any(|r| r.name == name && !r.value.is_empty())`. Why: with two same-name records (host-only + Domain), the derived view shows only the §5.4-first value — a value-reading consumer can be blinded by an empty-valued first record even when a second record is non-empty (the E2 masking rule); any-record is strictly MORE evidence than today's last-drain-wins. Presence-only consumers (clearance detection attestation.rs:170-177 over `CLEARANCE_COOKIE_NAMES`, datadome.rs:363, checkpoint/snapshot saves) stay on the derived view.

**All four value-reading migrations ride inside PR-D (the atomic swap).** Sequenced separately (v2: swap step 2, consumers step 3), `verify_logged_in` compiles unchanged against the derived map while the masking case silently flips `verified → failed` — "signature preservation is what makes the migration non-breaking" is precisely what makes that window silent. The compile radius is unchanged (the consumers are in it anyway); shipping surface + semantics in one PR is the honest shape.

**The N8 reveal-gate invariant** (enters the reader spec and E8's decision):

> The N8 reveal gate binds to the VALUE, not to the branch — every agent-facing surface that emits cookie VALUES carries `reveal_allowed()` + `audit_reveal`; surfaces that emit names, metadata, lengths, or verdicts stay ungated per today's precedent (shell.rs:995-1048: the default and len branches are ungated). `current_cookie_records()` is an internal API — every EMITTING consumer of it carries the gate.

- `state.diff`: output stays **name-level** (preserving the registered contract "values never", shell.rs:58, and the `["sid"]` pin at shell.rs:3270); comparison is record-aware over the full key (partition, domain, host_only, path, name) — a name lands in `changed` if any record for it differs in value or key-composition; **values are compared, never emitted**. A record- or value-emitting diff shape would open an ungated value channel through a command with no reveal gate — forbidden unless the gate travels with it.
- `values=raw`: emits per-origin RECORDS (name, value, domain, path, host_only, secure, http_only, same_site, expires) with the gate exactly where it sits today (shell.rs:1004-1026); the audit message's `count` is the per-origin **record** count. The per-origin record adapter kills the E2-at-the-gate case: every record for the origin is shown, so an empty-valued host-only twin cannot hide a non-empty Domain twin.
- The len branch migrates to per-record rows (name, value_len, domain, path) in PR-E **with the assist.rs `extract_names` dedup** — without it, same-name records would synthesize `-H 'cookie: SID=$SID; SID=$SID'` (assist.rs:171-180 has no dedup; :214-221 emits the placeholders; module doc :22-23 already promises values never echoed).

## 3. Fork semantics (PR-F, after PR-C)

Today's `fork()` (session.rs:1446-1453) copies the engine — an Arc share, so the fork's fetches append to the **parent's** ledger — and copies neither `network_ledger` nor `gate_secret_reveal`. The policy: **copy-at-fork, inherit-then-diverge** (~3 lines at session.rs:1448 + a ~10-LOC `NetworkLedger::deep_copy()`):

1. Deep copy the parent's ledger — records, rules, sealed evidence, `allow_secret_reveal`, `reveal_audit` (fields at telemetry.rs:285-302).
2. `forked_session.network.ledger = fork_ledger.clone()` — the engine's ledger Arc (network.rs:147), so the fork's fetches append to the **fork's** ledger.
3. `forked_session.network_ledger = fork_ledger` — the session field (session.rs:178, pub).
4. **`gate_secret_reveal` copied** (the session-field mirror of the N8 gate, session.rs:198-200, default false :263 — flipped together with the ledger flag at shell.rs:2213-2217). The v2 omitted it from both field lists; without the copy a reveal-on parent forks into a reveal-off child on two independent stores.
5. Cookies: deep copy via the store's records API. **Unimplementable pre-swap** — reqwest's `Jar` is opaque (`Jar(RwLock<CookieStore>)`, private field, no accessor; the doc routes advanced scenarios to reqwest_cookie_store; only `cookies(&url)` + `add_cookie_str` exist) — hence PR-F after PR-C. Post-PR-C it is a map clone: Θ(|Σ|·r̄), worst ~12 MB / ~10 ms, blocking writers on that one session only (per-session stores bound the blast radius) — disclosed in the caps.

**Promotion stays the only fork→parent evidence flow** (records → `Session::set_cookie` / `auth.import` ON the parent, audited by the parent's own actions). Fresh-empty was rejected: it blinds the fork to pre-fork history, orphans reveal flips made on the fork, and still leaves the parent polluted unless the engine is re-pointed anyway. Not copied (unchanged): checkpoints, document_epoch, identity_tracker, console logs, idempotency cache, frame runtimes; `session_pool` noted, out of cookie scope.

## 4. The Python lane (webresearch/, H3-v2 — ~1.5-2 days)

### 4.1 Step (0) — the Loom restore id-repair (1 line; this topic owns it)

Checkpoint ids are `cid = f"loom_{entry.session_id}_{int(time.time())}"` (loom.py:264); `_restore_locked` matches `row["id"].startswith(session_id)` (loom.py:204) — always false for loom ids, so `_restore_locked` returns None and `attach` falls through to a fresh same-sid session returning `restored: False` (loom.py:134-139; the restore path returns `restored: True`, :210-218). The checkpoints table has **no session-id column** (shell.py:159-163: id/created/tab_id/url/title/html/cookies/storage/history — the session id lives only inside the id string), so the repair matches the id's prefix:

```python
if row.get("id", "") == session_id or row.get("id", "").startswith(f"loom_{session_id}_"):
```

The exact-match arm is kept for forward compatibility; the trailing `_` delimiter makes the prefix unambiguous (`s_ab12` cannot prefix-match `loom_s_ab12cd34_…`); `list_checkpoints` orders `created DESC` (shell.py:322), so the first match is the newest checkpoint — correct restore semantics under repeated evictions. The shell `restore` command's exact-id lane (`get_checkpoint(cid)`, shell.py:834) is separate and works today; the repair touches only the loom-internal match.

**T14's vacuity fixed:** the test gains, ahead of its scoping asserts, `assert result["restored"] is True` + an assertion that the reattached session's live jar contains the cookie — "restore never ran" becomes a hard failure instead of a vacuous pass. With the repair alone, T14 finally exercises the chain and goes **red for the right reason** (restore fires; the empty-domain wildcard replays cross-host — the bug the test exists to catch, visible for the first time); the record-format convergence (step 2) then greens it. Without step (0), T14 is vacuous-red before and red-after forever. The machinery exists: `daemon_factory(max_live/ttl_seconds)` (tests/test_loom.py:20-42) drives eviction in CI; the httpx MockTransport handler pattern observes request headers. Today `tests/test_loom.py` has zero cookie references (grep-verified).

### 4.2 Then, in order

1. Guard-first profile.py restore: match-time host-only guard + exception-fallback removal (profile.py:~344) + `domain ≠ ""` assertion.
2. Record-format convergence: `_live_cookie_map`/`_restore_cookie_map`, checkpoint/restore/snapshot/rollback, and loom.py:266-268 onto the profile record format + helpers. The structural fix: **empty domain is excluded from the restore codomain by construction + assertion** — the wildcard becomes impossible, not merely unfixed.
3. The writers (§4.3), each with a per-site review row in the migration PR — a list that cannot be enumerated cannot be verified converged.
4. The `new_tab` collision fix (session.py:637-643).

### 4.3 The writer enumeration — eleven wildcard writers + the live-path additions

The eleven (the empty-domain class and its name-collapsed feeders — no "etc."):

1. shell.py:402 — `_restore_cookie_map` set branch, `client.cookies.set(name, value)`, no domain
2. shell.py:~407 — the **setitem branch**, `client.cookies[name] = value` (invisible to a `cookies.set` grep)
3. loom.py:266-268 — eviction checkpoint save, the `[{name, value}]` collapse
4. attestation.py:454 — resume ingestion, no domain
5. attestation.py:461 — resume ingestion, no domain
6. fetch.py:309-310 — empty-domain copy
7. fetch.py:654-656 — empty-domain copy
8. session.py:1526 — `dict(self.client.cookies)` name-collapsed snapshot save
9. session.py:1611 — same shape
10. session.py:1729 — same shape
11. session.py:1772 — same shape

The structural fix kills 1-7 at the writers and 8-11's feeds at the save sites. **The live-path writers join the migration list** (none is an empty-domain writer, so their absence from the *wildcard* count is defensible; their absence from the *migration* list was not): mcp.py:304 (`_datadome`, hardcoded `.tripadvisor.com`) and :307 (`g-recaptcha-response`, same foreign domain) — re-anchored at the session's current URL through the agent-writer class; search.py:150-153 — four synthetic `.duckduckgo.com` bootstrap writers; profile.py:~344 — the exception fallback, removed by the guard-first step.

## 5. The partition contract (honest)

- **v1 ships NO partitioning semantics.** The `partition` field is carried for forward-compatibility: every stored record domain-matches its set-URL under §5.3 steps 5-7, so `partition == registrable(record.domain)` for every non-residue record and reads select by the same registrable — functionally derivable from the domain key, changing no observable behavior. "Top-level origin isolation" was a derived no-op misnamed as a property; de-phrased. The residue class (where `top()` and the cookie's registrable diverge) is the disclosed PSL-subset gap.
- **Response-side partition tagging is dropped — on the real reason:** reqwest's `CookieStore` trait is exactly two methods and `ResponseFuture::poll` fires `set_cookies` unconditionally with only (headers, url) (cookie.rs:11-15/:285-289); no partition context can flow through the trait. The follow-up sketch (task-local partition context scoped around dispatch) states **scope-lifetime ≈ the dispatch window** — task-locals DO propagate through `block_in_place(|| handle.block_on(...))` under the pinned tokio 1.54.1 (`task_local!` lowers to `std::thread_local!`; `block_in_place` runs its closure on the same thread; `block_on` polls bare) — the v2's false propagation constraint is withdrawn.
- AGENTS.md:246's partitioning overclaim is routed to the docs topic (parent-level item, still awaiting a receiver).

## 6. The red/green suite (H5-v2) + the baseline triage

**Baseline — verified four times independently (including the final verifier's own run): 10 reds =**

- **4 SSRF-config** (sdk.rs:592, sdk.rs:636, attestation.rs:886, step.rs:480): localhost sinks without the per-test exemption. Repaired in PR-A with the E5-shaped test-local repair: `session.network = NetworkEngine::new(cfg)` + `session.network_ledger = session.network.ledger.clone()` (both fields pub, session.rs:178-183; sibling pattern network.rs:772/821/869; production default `block_private_ips: true` untouched, network.rs:57).
- **1 cookie anchor** (session.rs:2687, PR-B's target).
- **5 other-lane definite** (fenced to their own lanes; the swap's attribution contract only ever claimed the anchor): attestation.rs:758 (V8 numerics), skillion.rs:1478 (wasm compile), step.rs:396 (ACD mutation), **sdk.rs:495** — the sdk compile-filter defect: the test seeds the ledger directly (six `ledger.append` calls, sdk.rs:444-479, **no network anywhere**), `compiled: 3` with the `text/css` `app.css` record compiled as an endpoint, `skipped_non_api_records: 0`; definitively NOT SSRF-derived — and **skillion.rs:1421** — the wall-budget timeout fires and the run errors correctly, but the error-verdict row never lands in `skillion_audit` (the failing assert is the audit-row check; the preceding wall-budget asserts pass). The last two attributed by fresh runs and reproduced identically by the final verifier.

**Rust suite:** T1 cross-origin read+wire+injection; T2 under fetch; T3 same-host navigation; T4 JS→wire same-origin; T5/T6 fork isolation/expiry; T7 deletion/resurrection **rewritten against the store API** (`test_cookies_sync_bidirectional` re-expressed to assert visibility without drains — it currently pins the mechanism PR-D deletes); T8 Domain-expansion + partition containment; T9 match unit tables + the host_only-key collision case; **T15 HttpOnly getter leak + setter overwrite protection (red today)**; **T16 prefix/PSL rejection cases**; **T17 cache-replay pin** (cache a response with Set-Cookie; hit; assert store unchanged); **T18 §5.4 ordering pin** — ties by direct record construction with equal `created_at`; case set includes the M5′ host-only/Domain pair (same name/path-length/created_at → resolves at domain/host_only) AND the path-variant pair (unresolvable under the old five keys, resolved by `path ASC`); run ≥2×; **T19 restore-retention into a runtime-less session (red today)**.

**Python suite:** T10 wildcard replay; T11 attribute round-trip; T12 legacy checkpoint migration; T13 new_tab collision; **T14 the Loom chain end-to-end** (§4.1). Every red test runs at least twice (hash-order flake discipline).

## 7. The PR sequence (red count tracked)

| PR | Contents | Baseline reds after |
|---|---|---|
| baseline | — | **10** (4 SSRF + 1 cookie + 5 other-lane) |
| **PR-A** pre-flight | triage table published; 4 exemption repairs; rows attributed | **6** |
| **PR-B** | C1 minimal fix: `deletion_string()` (session.rs:2336-2344 — preserves Path/Domain only) replaces the unstripped-attrs deletion push (session.rs:480-487); anchor green | **5** |
| **PR-C** | store module + match/unit tables + candidate-domain index + deny table (pure, no dependents) | **5** |
| **PR-D** | atomic swap: store + three projections + drain deletion + the 4 value-reading consumer migrations + gate re-bind + test rewrites; store-dependent reds (T15 both halves, T19) red→green in-PR; **baseline greens: zero** | **5** |
| **PR-E** | schema: save sites full-record, len-branch per-record rows + assist.rs dedup, shell.rs:3270 pin rewrite (name-level), E6 legacy migration | **5** |
| **PR-F** | fork: cookie deep copy + ledger copy-at-fork + `gate_secret_reveal` (after PR-C) | **5** |

**PR-B's choice, explicit:** it lands **before** PR-D (the swap deletes the drain; after PR-D the fix would be dead code), so the anchor greens pre-swap and **the swap greens zero baseline reds**. The alternative (skip PR-B → the swap greens exactly one, the anchor) was considered and rejected: it leaves a known live resurrection bug unfixed for the store's whole build time purely to fatten the swap's differential — the opposite of round-1 directive 13's intent (fix the live bug while the swap is in flight). The swap's deletion-semantics no-regression proof is carried by T7 + T18, not by the anchor. **Post-swap invariant:** the 5 remaining reds are exactly the other-lane set (attestation.rs:758, skillion.rs:1478, step.rs:396, sdk.rs:495, skillion.rs:1421), **identically red before and after; any drift is a misattribution alarm.** H2-v2 is no longer floating: PR-F is its slot.

## 8. Cross-topic contracts (all two-sided now)

- **Topic 01 (TLS parity) — the seam.** 04 owns the store API, records, ORDER, projections; 01 owns the wire contract + transport adapters (wreq + reqwest impls). The seam surface is **not** a flat `add_cookie_str`: adapters call the store's writer APIs by class; the JS writer never transits the transport seam. **Order: imposed by 04, enforced by 01's adapter + harness asserts.** Topic 01's flat 5-op `SessionCookieStore` trait (with its drain op) is dead per both topics' final artifacts; the drain/tombstone logic lives inside 04's store. Census reconciliation: 01's 13-line `cookie_jar` census (5 production: session.rs:464/488/495/519, runtime.rs:434; 8 test asserts) counts the seam's method surface; 04's 9-region blast radius counts compile-coupled migration regions; the production intersection is inside 04's regions, the test asserts re-expressed by the suite rewrite. 01's no-creation-time-field grep corroborates 04's ordering work; their interim preserve_order proxy tiebreak upgrades to true `created_at` exactly when this store lands. Whichever lane lands first, 04's swap replaces a provider, not a contract.
- **Topic 08 (skillion hardening) — the audit view + the callable.** 04's one-line acknowledgment (their acceptance condition 1): *04 owns `host_get_cookie` origin scoping via the store swap's js-projection; 08 owns the callable-exposure contract and the frozen-host-surface regression test that pins the scoping; 12's origin-scoped callable rides 04's swap, not a D1-internal filter.* The `cookies --all-origins` audit-view surface is not named in 08's final.md — it stays 04-owned (value-free by construction), with 08's consumer-side pin being the frozen-host-surface regression row their final.md already binds to 04's swap.
- **Topic 05 (turnstile lane) — the clearance vault.** The vault's detection dependencies are preserved by construction: clearance reads (`CLEARANCE_COOKIE_NAMES` presence checks, attestation.rs:170-177; datadome.rs:363) are presence-only on the agent_evidence derived view, and the **agent writer class retains HttpOnly-write rights** (§5.6's principal carve-out), so HttpOnly clearance cookies (`cf_clearance=abc; Path=/; Secure; HttpOnly` — the repo's own fixture, attestation.rs:849-854) survive save/restore and resume unchanged through the full-record schema.
- **Topic 10 (agent memory) — the context composition.** Monitor context `(profile_id, partition)` composition stands (their context pin is nullable until this topic lands; topic 10 after 04 = one disclosed reset wave). **Monitors inherit the repaired Loom restore:** an evicted monitor reattaches today to a fresh logged-out session — the 7,780-token false-wake class their artifact measures; post-repair + H3-v2 they inherit a working, host-scoped restore. Their memory-table decision is unaffected (memory never rides checkpoints — their C7).
- **Topic 12 (human handshake) — clearance-resume.** The sidecar-driven resume flow inherits the repaired, host-scoped restore: `loom_persisted: true` no longer persists into a hole (their final.md:99 rides this repair).

## 9. The honest price

- **Rust lane ~7-10.5 focused days**, itemized per-PR: PR-A 0.5-1; PR-B 0.25; PR-C 1.5-2.5; PR-D 2.5-3.5 (the trait impl + lock + audit view + four consumer migrations + the suite's reds); PR-E 1-1.5; PR-F 0.5-1.
- **Python lane ~1.5-2 focused days** (H3-v2, including step (0)).
- **Grand total ≈ 8.5-12.5 focused days.** The 3-5-day headline is retired — it priced neither H5-v2's suite nor H6-v2's migration.
- **Module figure ~600-750 LOC** (honest, not the ~450 headline): core store + the ~66-entry PSL-subset deny table + prefix-policy wiring into all three writer classes + the `--all-origins` audit view + the reqwest trait impl + lock story — inside the PR-C+PR-D price.

## 10. Disclosed approximations and residuals

- The loom repair, the fork policy, and the abort rule are verified **by read**; their red→green differentials are implementation-round work (the research passes were read-only on the repo).
- The sync figures are **derived** from the stated anchors (10³ polls/s, ~50 writes/s, 1-5 µs critical sections), not benchmarked.
- The venv probes (wildcard 4/4 hosts reproduced twice; `Domain=com`; host-only over-scope) and the vendored `cookie_store` `matches()`/`insert()` internals are multi-round corroborated, not re-run in the final pass.
- Residuals: the PSL-subset exotic-suffix gap; SameSite enforcement deferred (stored + disclosed); PR-D's large-but-unchanged compile radius; the AGENTS.md:246 docs routing still awaiting a receiver topic (parent-level).
- Contingent on the parent: register topic 08's §10 ownership table (04's acknowledgment is in §8 above); the topic-01 seam contract is now recorded in both topics' final artifacts (04's half here and in 09-revision-final.md; 01's in their 09-revision-final.md:106-110).

*Chain: 04-scores (7.13 REVISE) → 08-scores-v2 (7.27 REVISE) → 10-scores-v3 (**9.2 ACCEPT**). This file is the implementation contract; per-directive verification receipts live in 09-revision-final.md, and the final verifier's independent reproduction in 10-scores-v3.md.*
