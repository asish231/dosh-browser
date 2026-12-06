# Research pass — 04-cookie-origin-isolation (v1)

S2 PROVE. Every hypothesis was independently stress-tested: all load-bearing claims re-verified against the repo, the vendored crate sources (reqwest 0.12.28, cookie_store 0.22.1, cookie 0.18.2), and the repo venv (Python 3.14.7, httpx 0.28.1); math re-derived from scratch; counterexamples hunted. The failing test was RUN and its root cause isolated to an exact line chain. Every file:line below was read this pass.

## Verdict table

| Hypothesis | Verdict | One-line why |
|---|---|---|
| H1 — one home-grown origin-keyed store, two projections, drain deleted | **PROVEN** (with blast-radius amendments) | Core mechanism verified end-to-end (name-keyed maps, origin destroyed at write, drain re-scoping, single choke point, trait shape); but the fix list must add 4 restore/persistence sites the proposal missed, and existing tests must be REWRITTEN (not merely "kept passing") |
| H2 — fork deep-copy, divergence-only | **PROVEN** | `fork()` has zero production call sites (tests only) — no flow relies on jar aliasing; Arc-share verified; copy-cost bound corrected (worst case ~12 MB/~10 ms, not ~1 MB/1 ms) but Θ(\|Σ\|) holds |
| H3 — Python full-record serialization, wildcard structurally impossible | **PROVEN** (blast radius larger than stated) | Wildcard empirically reproduced (replayed to evil.example, good.example, anything.test, sub.good.example); monoid derivation sound; mechanism ALREADY EXISTS in-repo (profile.py); but fix list must add loom.py:266-268 + fetch.py:309-310/654-656 |
| H4 — partition parity (double key) | **PROVEN (weakened)** | PSL gap verified in BOTH lanes' live matchers (reqwest Jar never wires a PSL; `Domain=com` accepted and replays to every `.com` host — empirically confirmed); BUT reqwest's `CookieStore` trait is partition-blind (third-party routing can't flow through the hook), and Python "parity" is a module + test only — `PartitionedCookieJar` is dead code in the live request path |
| H5 — hermetic red/green suite | **PROVEN** | Red set verified: wildcard replay (ran it), failing expired test (ran it — FAILED at session.rs:2687 as predicted by the model), fork aliasing, new_tab collision; one wording fix: "existing tests keep passing" → they keep passing *semantically* only after source rewrite of direct map access |

---

## Per-hypothesis evidence

### H1 — the seam data model, the drain, and the store swap

**Verified exactly as claimed:**

- `runtime.rs:76-84` — `InnerSeam` holds `cookies`/`cookie_attrs`/`cookie_expiry`/`cookie_tombstones`, all `Mutex<HashMap<String,_>>` keyed by cookie **name only**. Origin is destroyed at write time: `host_set_cookie` (runtime.rs:383-444) inserts by `pc.name` with no origin, path, or host-only flag beyond the attribute string; `host_get_cookie` (runtime.rs:371-381) returns **all** seam cookies filtered only by expiry (`expiry.get(*k).map(|e| *e > now)`) — no origin/path/Secure/HttpOnly filter. The read-side filter H1 calls impossible is confirmed impossible: the data never enters the record.
- `runtime.rs:844-848` — `load_document` sets `seam.0.url` synchronously on every document load; `session.rs:297-313` — `get_or_create_runtime` reuses the tab's runtime across navigations and refreshes `seam.0.url`, never clearing cookie state. Write-time origin is available exactly where H1 says.
- `session.rs:398-530` — the drain's cookie section. Pivot: `self.current_tab().url` (session.rs:405). Seam→HTTP re-add: `self.network.cookie_jar.add_cookie_str(&cookie_str, &url)` (session.rs:464) against the **current page's URL** — the re-scoping. HTTP→seam: `cookie_jar.cookies(&url)` split on `;` (session.rs:495-527), `map.insert(n, v)` by name — the collapse. Tombstone reconciliation (session.rs:509-521): if the seam has network, a tombstoned name reappearing in the jar is treated as a server re-set (tombstone cleared); else the name is re-deleted in the jar.
- `network.rs:135` — `cookie_jar: Arc<reqwest::cookie::Jar>` inside `#[derive(Clone)] NetworkEngine`; both clients built with `.cookie_provider(Arc::clone(&cookie_jar))` at `network.rs:159-170` — the single choke point, verified as the ONLY place reqwest clients are built with cookie support in production code (all other `Client::new()` hits are tests or the seam's provider-less fallback client, runtime.rs:494/570).
- `session.rs:1448` — `forked_session.network = self.network.clone()` (H2 evidence, below).
- `dosh-browser-core/Cargo.toml:12` — reqwest 0.12 with `cookies` feature (Cargo.lock: 0.12.28).

**Exhaustive blast radius (stress item a) — every consumer of the seam cookie maps:**

Direct map consumers (compile-break when the 4 maps are deleted — each must be migrated to the store API):

| # | Site | What it does | Verdict vs H1's interface |
|---|---|---|---|
| 1 | runtime.rs:371-381 | `host_get_cookie` read (cookies + expiry) | Becomes the store's js-projection; `url` from seam — same inputs H1 specifies |
| 2 | runtime.rs:383-444 | `host_set_cookie` writes all 4 maps + deletion push to jar (runtime.rs:434) | Becomes store write anchored to `seam.0.url`; deletion push becomes store delete (no re-scoped `add_cookie_str`) |
| 3 | runtime.rs:772-775 | `InnerSeam` init of the 4 maps | Replaced by store handle (network store or runtime-local fallback, per the ws_ledger pattern at runtime.rs:86-92/780) |
| 4 | session.rs:406-527 | Drain reads all 4 + writes both directions | **Deleted** (drain keeps console/localStorage/sessionStorage/post sections — session.rs:362-394 verified) |
| 5 | session.rs:552-561 | `current_cookies` reads the name→value map | Becomes js-projection for current tab URL — **shape preserved** (`HashMap<String,String>`), so every downstream consumer keeps compiling |
| 6 | session.rs:567-612 | `Session::set_cookie` writes all 4 + `network.set_cookie` (network.rs:209-211) | Becomes single store write |
| 7 | shell.rs:1193-1196 | **checkpoint restore writes `*jar = from_str(cookies)` directly into the seam map** | MUST become store write — missed by the proposal |
| 8 | shell.rs:1374-1377 | **state restore does the same** | MUST become store write — missed by the proposal |
| 9-12 | session.rs:2618/2623/2678-2685; runtime.rs:1797/1800/1806/1809 | tests poke `cookie_attrs`/`cookie_expiry`/`cookies` maps directly | Must be REWRITTEN against the store API (see H5 caveat) |

Indirect consumers via `current_cookies()` (shape-preserving under H1 — verified by reading each):

- session.rs:1602 & 1705 — login/OTP verdicts pass `Some(&cookies)` to `login::verify_logged_in` (login.rs:412-467, signature `Option<&HashMap<String,String>>`) — works unchanged.
- shell.rs:1010 (the `cookies` command, values-gated), 1149 (checkpoint save), 1222 (`state.snapshot`), 1236 (count), 1288-1301 (`state.diff` name-level diff), attestation.rs:173 (`inspect_attestation` clearance names) & 463-475 (handshake checkpoint save), datadome.rs:363 (`contains_key("datadome")`) — all consume name→value; all survive the js-projection shape.
- Wire-jar consumers: session.rs:495 (drain, deleted), tests session.rs:2626-2688/shell.rs:2606-2709 (call `cookie_jar.cookies(&url)` — the `CookieStore` trait method, available on the new store), sdk.rs:588 (test writes jar) — all compatible.
- Writer surface (complete): reqwest response hook (implicit), runtime.rs:434 (JS deletion), session.rs:464/488/519 (drain), network.rs:210 (`NetworkEngine::set_cookie` ← session.rs:570 ← attestation.rs:572-589 `resume_handshake`), sdk.rs:588 (test). After H1: writers = the trait hook + the store API. `attestation.resume` (shell.rs:2533-2540 → session.set_cookie) keeps working; note its hardcoded `https://example.com/` fallback URL (attestation.rs:563-566) — a pre-existing mild over-scoping, not introduced by H1.

**Answers to the specific stress questions (a):**

1. *Does deleting the drain's cookie section break checkpoint restore?* **No** — restore (shell.rs:1156-1215) reads `chk["cookies"]` from SQLite and writes the seam map; it never calls the drain. But sites #7/#8 above are compile-breaking migrations the proposal must add to the fix list, and — for the brief's "one cookie record format for both lanes" — the Rust **save** sites (shell.rs:1149, 1222, attestation.rs:463) should adopt H3's full-record JSON schema, otherwise the Rust checkpoint format stays lossy `{name: value}` even after H1. H1 as written leaves the Rust persistence schema unspecified.
2. *Does the Rust lane still need cookies in `tab.headers` anywhere?* **No.** `Tab.headers` (session.rs:53, struct at 47-59) is written at exactly 3 places — navigation push (session.rs:94 via `tab.push(..., Some(result.headers), ...)` at session.rs:752), checkpoint restore (shell.rs:1177), state restore (shell.rs:1358) — and has **zero readers** in the entire crate (exhaustive grep; the `tabs` command outputs only id/url/active at shell.rs:1436-1447; the only other `headers` reads are `Page.headers` in history JSON and the sealed-ledger `s.headers` at shell.rs:798 — different structs). The restore writes stuff a cookie name→value map into a field whose contract is "last response headers" — it is a dead write that corrupts the field's meaning until the next navigation overwrites it. **Fix: delete shell.rs:1175-1179 and 1356-1360 cookie branches; nothing reads them.**

**The reqwest trait (stress item b) — verified in the vendored source:**

`reqwest-0.12.28/src/cookie.rs:9-14` — the trait is **exactly two methods**:

```rust
pub trait CookieStore: Send + Sync {
    fn set_cookies(&self, cookie_headers: &mut dyn Iterator<Item = &HeaderValue>, url: &url::Url);
    fn cookies(&self, url: &url::Url) -> Option<HeaderValue>;
}
```

- `iter_cookies_any` does **not exist** in this trait (the stress question's alternative guess is wrong; the proposal's statement is right).
- Request path (`CookieService`, same file, `service` mod): on request, `if req.headers().get(COOKIE).is_none() { add_cookie_header(headers, &**cookie_store, &url) }` — the store's `cookies(&url)` result is attached as the Cookie header **only when the request doesn't already carry one**. On response: `set_cookies` with the response's Set-Cookie headers and the request URL. This skip-if-present behavior is a clean seam for H4 (see below).
- `ClientBuilder::cookie_provider<C: CookieStore + 'static>(Arc<C>)` (async_impl/client.rs:1210) erases to `Arc<dyn CookieStore>` internally — so `Session`/`NetworkEngine` must keep a **concrete `Arc<DoshCookieStore>` handle** alongside for the store-API methods (js-projection, fork deep-copy, partition writes). Standard pattern; not a blocker, but unstated in the proposal.
- `session.rs:7` already imports `reqwest::cookie::CookieStore` — the drain's `cookie_jar.cookies(&url)` calls compile unchanged against the new store.

**PSL gap (stress item c, H4's premise) — verified in the vendored crate sources:**

- cookie_store 0.22.1 has `public_suffix` in **default features** (Cargo.toml `[features]`), and `CookieStore::insert` checks PSL **only if `self.public_suffix_list` is `Some`** (cookie_store.rs:279-295).
- reqwest 0.12.28 **never calls `with_suffix_list`** (zero grep hits in reqwest/src) — `Jar(RwLock<cookie_store::CookieStore>)` derives Default with `public_suffix_list: None`. **The current Rust lane applies NO public-suffix rejection.**
- Therefore `Set-Cookie: sid=x; Domain=com` from `a.com` passes `CookieDomain::Suffix("com").matches("a.com")` (cookie_domain.rs:71-76: `suffix == url_host || (is_host_name && url_host.ends_with(suffix) && url_host[len-suffix.len()-1..].starts_with('.'))` → `"a.com"`.ends_with("com") ✓, `url_host[1..]` = ".com" starts with "." ✓) and is stored; it then domain-matches **every `.com` host**. The proposal's "RFC-legal, PSL gap" row is correct, and I independently confirmed the same matcher semantics empirically in the Python lane (below).

**Drain call-site count:** 13 production sites — session.rs:676, 887, 1050, 1138, 1229, 1334, 1549 (7) + shell.rs:887, 935, 1567, 1784, 1801, 1862 (6; 2700/2708 are inside `mod tests` at shell.rs:2604). The proposal's "13" is exact. Drains fire on every navigation (session.rs:676/887) and after act/eval/trace passes — the re-scoping trigger is unavoidable in the current design.

**H1 residual check — the runtime-local fallback store:** session runtimes are always built WITH network (`get_or_create_runtime` → `Runtime::new_with_network(..., Some(...))`, session.rs:305-310), so in the live session path there is exactly ONE store; the runtime-local fallback exists only for direct `Runtime::new()` tests (runtime.rs:1791+). No dual-store merge reappears in production. Disclosed fallback is test-lane-only — acceptable per the ws_ledger precedent.

### H2 — fork isolation

- `session.rs:1437-1470` — `fork()`: `forked_session.network = self.network.clone()` (1448); `NetworkEngine` is `#[derive(Clone)]` with `cookie_jar: Arc<reqwest::cookie::Jar>` (network.rs:128-146) — the Arc clone **shares** the jar: any cookie write in the fork mutates the parent's jar and vice versa. Verified.
- **Call sites (the proposal's flagged open question, now answered): `fork()` has exactly one caller — its own test** (`session.rs:2590`, `test_session_fork_speculative_execution`). No shell command, skillion trigger, sdk, mcp, or server path calls `session.fork()` (exhaustive grep for `.fork()` / `fn fork` across src: runtime.rs:1401 is `fork_parena`, unrelated to cookies). **No flow depends on jar aliasing** — divergence-only semantics break nothing.
- Deep-copy precedent in the same function: `forked_session.local_storage = self.local_storage.clone()` (session.rs:1452) is a value-clone (HashMap of HashMaps) — the cookie deep-copy matches the existing pattern. Cost bound corrected in Math section (Θ(|Σ|) confirmed; the constant is worse than stated but still negligible vs the O(DOM) `fork_parena`).

### H3 — Python full-record serialization

**Empirically re-verified in the repo venv (Python 3.14.7, httpx 0.28.1) — all proposal claims reproduce:**

1. `httpx.Cookies.set("sid", "secret")` → record `domain=''`, `domain_specified=False`, `domain_initial_dot=False`, `path='/'`, `secure=False`, `expires=None` (proposal said `path='/'`, `secure=False`, `expires=None`, `domain_specified=False` — exact match).
2. The restored cookie replays to **every** host — I probed `evil.example`, `good.example`, `anything.test`, AND `sub.good.example` via `jar.add_cookie_header`: all four received `Cookie: sid=secret`.
3. `DefaultCookiePolicy.domain_return_ok` (3.14.7 source printed): `dotdomain = domain` when domain falsy, then `req_host.endswith(dotdomain) or erhn.endswith(dotdomain)` — **no empty-domain guard** (the guard `if domain and not domain.startswith(".")` only ADDS a dot for non-empty domains; empty falls through to `dotdomain = ""`).
4. Full-record contrast: constructing an `http.cookiejar.Cookie` with `domain="good.example", domain_specified=True, secure=True, expires=<future>, rest={"HttpOnly": None}` and `jar.set_cookie(...)` → sent to `good.example` ✓ and `sub.good.example` ✓, **`Cookie: None` to `evil.example`** ✓. H3's restore mechanism is empirically validated.
5. Hostile-suffix probe: `httpx.Cookies.set("pwn", "1", domain="com")` → accepted, replayed to `a.com` AND `b.com` (not `.org`) — the Python lane has the **same PSL gap** as the Rust lane (http.cookiejar carries no PSL), which strengthens H4's "both lanes need the partition safety net" rationale.

**All persistence roundtrips enumerated (stress item e) — the fix list is LONGER than the proposal's:**

| # | Site | Shape today | Full-record verdict |
|---|---|---|---|
| 1 | shell.py:378-389 `_live_cookie_map` | name→value collapse | H3's serializer goes here ✓ (as proposed) |
| 2 | shell.py:391-408 `_restore_cookie_map` | `client.cookies.set(name, value)` → empty domain | H3's direct-Cookie construction goes here ✓ |
| 3 | shell.py:821-829 `checkpoint` | `json.dumps([{name,value}])` from `client.cookies` | ✓ as proposed |
| 4 | shell.py:834-852 `restore` | pairs → `_restore_cookie_map` | ✓ as proposed |
| 5 | shell.py:855-875 `state.snapshot` | `_live_cookie_map` | ✓ |
| 6 | shell.py:931 `state.rollback` | `_restore_cookie_map` | ✓ |
| 7 | **loom.py:266-268** `_checkpoint_and_close_locked` | `[{name,value}]` from `client.cookies` — **missed by the proposal** | MUST be added: Loom eviction checkpoints flow into `restore` → the same wildcard bug; fixing shell.py alone leaves the Loom→restore chain poisoned |
| 8 | **fetch.py:309-310** | `client.cookies.set(key, value)` copying an impersonated session's cookies — empty domain in the LIVE fetch path | MUST be added: re-creates wildcard cookies on every curl_cffi fetch |
| 9 | **fetch.py:654-656** | same pattern copying a plain-client fallback | MUST be added |
| 10 | **profile.py (entire module)** — ALREADY full-record | SQLite `cookies` table with (name, value, domain, path, secure, expires, http_only, same_site, host_only, partition_key, created_at) (profile.py:240-252); `_cookie_to_dict` (profile.py:46-77); `apply_to_client` constructs `http.cookiejar.Cookie` with full attributes + `jar.set_cookie` (profile.py:294-345); wired live at session.py:263-265 (restore) and session.py:755/2188/2926 (`save_from_client`) | **The proposal's mechanism already exists and is running in-repo** — H3 should converge shell.py/loom.py onto profile.py's record format/helpers rather than invent a second schema |

Legacy-checkpoint consumers: none found beyond shell.py's own restore (the proposal's "S2 must confirm" — confirmed: no other code parses the checkpoint `cookies` column; `state.diff` shell.py:879-881 diffs names only, tolerant of record dicts).

**Edge found in profile.py's restore:** `apply_to_client`'s exception fallback (profile.py:340-342) does `client.cookies.set(name, value, domain=domain.lstrip(".") or None, path=path)` — empty domain → `None` → httpx default `""` → wildcard. Worse: a wildcard record that entered the jar via the buggy shell restore is saved by `save_from_client` with `domain=""`, and `_cookie_to_dict` derives `host_only = not domain_specified = True` — so the empty domain **survives the profile roundtrip** and re-materializes as a wildcard on the next `apply_to_client`. The `domain ≠ ""` assertion H3 proposes must therefore also guard profile.py's restore (and its fallback), or the bug re-enters through the profile path.

`new_tab` (session.py:637-643): `tid = tab_id or f"tab_{len(self._tabs) + 1}"` then `self._tabs[tid] = Tab(tid)` — explicit-id collision silently replaces a live tab; auto-id regenerates a closed id (`{tab_1, tab_2}` minus tab_1 → `len+1 = 2` → destroys live `tab_2`). H3's fix claim verified exactly.

### H4 — partition parity

Verified for the math and the gap (above): `Domain=com` is domain-match-legal without PSL in both lanes; partition containment `(a.com, a.com)` makes it invisible at `b.com` — the derivation holds (see Math).

**Two amendments discovered:**

1. **The reqwest `CookieStore` trait is partition-blind.** `set_cookies(headers, url)` and `cookies(url)` carry no top-site/frame context. A partitioned store behind the hook can derive `(top, top)` from the URL alone (top-level navigations) but CANNOT know the partition of a third-party subresource request/response through the trait. H4's "wiring is `load_document`/frame-hydration passing the partition key" understates this: third-party routing requires either (a) `NetworkEngine.fetch` pre-attaching the Cookie header via the store's partitioned projection (clean, because `CookieService` skips the store when a Cookie header is already present — verified in the vendored source) **and** partition-tagging response writes out-of-band (the NetworkEngine pipeline owns the request context), or (b) a thread-local partition context around the dispatch. (a) is implementable in THIS repo's architecture — `NetworkEngine` already owns the full pipeline (network.rs:383+) — but it means the trait impl is a default/top-level path, not the partitioned path. H4's effort estimate (S-M) is for the schema; the frame-lane routing is M by itself.
2. **Python parity is module-only.** `PartitionedCookieJar`/`request_cookies`/`store_response_cookies` have **zero consumers outside their own test file** (`tests/test_s6_partitioning.py:15-20` is the only importer; grep across the repo confirms no session/fetch/network code routes cookies through partition.py). The Python lane's LIVE cookie behavior is the plain unpartitioned httpx jar. So H4 in Rust would make Rust *more* partitioned than Python's live path; true cross-lane consistency would additionally require wiring partition.py into the Python request path (a new scope) or disclosing the divergence. The brief's "the Rust lane must not regress it" refers to a spec module, not live behavior.

Both amendments keep H4's core (the schema field + top-level partition + the PSL safety net) intact; the field is cheap now and expensive to retrofit, as the proposal argues.

### H5 — hermetic red/green

- **T10 (wildcard replay): RED today — empirically demonstrated** (replayed to 4 hosts including `evil.example`).
- **The failing test `test_expired_cookie_removed_not_resurrected` (session.rs:2663-2692): RUN — FAILED at session.rs:2687** (`assert!(!session.current_cookies().contains_key("short"))`), with the full root-cause chain isolated (Counterexamples §C1). It is a genuine red test for the merge model and must stay red until the store swap (or the minimal deletion-string fix) lands.
- **T5 (fork isolation): RED today by mechanism** — `fork()` shares the jar (session.rs:1448 + network.rs:135); no production caller depends on aliasing (H2), so the red test breaks nothing.
- **T1/T2 (cross-origin leak): RED today by mechanism trace** — see Counterexamples §C2 for the full end-to-end attack chain (A's host-only `sid` re-scoped into B's jar on the first drain at B; **and B's own same-name cookie clobbered by A's residue** — a cross-origin WRITE the audit did not enumerate).
- **T13 (new_tab): RED by code read** (session.py:637-643).
- **Caveat on "existing tests keep passing" (T7):** the tests at session.rs:2604-2692 and runtime.rs:1789-1810 pass *semantically* under H1, but their SOURCE pokes the seam maps directly (`rt.seam.0.cookie_attrs` at session.rs:2618, `cookie_expiry` at 2623/2678/2685, `rt.seam.0.cookies` at runtime.rs:1797/1800/1806) — every one of those lines is a compile error after the maps are deleted. H5's wording should be "kept passing after mechanical rewrite against the store API."

---

## Math re-derivations

### M1 — RFC 6265bis §5.1.3 domain-match (re-derived from the RFC text, then checked against two implementations)

Definition: string S domain-matches domain-string D iff (1) S = D (both canonicalized to lowercase), or (2) all of: (a) D is a suffix of S, (b) the last character of S not included in D is %x2E ("."), (c) S is a host name (not an IP literal). Host-only flag (Domain attribute absent) restricts matching to rule (1) only.

The proposal's table, re-derived row by row (all rows confirmed):

| Cookie | Request host H | Derivation | Match? |
|---|---|---|---|
| host-only `site-a.example` | `site-a.example` | host-only ⇒ rule 1: identical | ✅ |
| host-only `site-a.example` | `site-b.example` | rule 1 fails | ❌ |
| host-only `site-a.example` | `sub.site-a.example` | rule 2 holds ((a) suffix ✓ (b) preceding "." ✓ (c) hostname ✓) but host-only ⇒ rule 1 only | ❌ |
| `Domain=example.com` | `example.com` | rule 1 | ✅ |
| `Domain=example.com` | `www.example.com` | (a) ✓ (b) "." ✓ (c) ✓ | ✅ |
| `Domain=example.com` | `notexample.com` | (a) suffix ✓ (b) preceding char "t" ✗ | ❌ |
| `Domain=example.com` | `192.0.2.9` | rule 1 ✗; (c) IP ✗ | ❌ |
| `Domain=com` (hostile) | `a.com` | (a) ✓ (b) "." ✓ (c) ✓ | ✅ — RFC-legal; PSL rejection (6265bis §5.3) is the only defense, absent in both lanes' live matchers |

Adversarial additions (stress item c), derived and then empirically probed through `http.cookiejar.DefaultCookiePolicy.domain_return_ok` (cookie domains stored with leading dot):

| Case | Derivation | Empirical (Python matcher) | cookie_store-0.22.1 (source) |
|---|---|---|---|
| `Domain=.example.com` vs `Domain=example.com` | RFC 6265 §5.2.3: leading %x2E stripped before matching → identical records | `.example.com` accepts example.com/www.example.com, rejects notexample.com | cookie-0.18.2 `domain()` strips the dot (lib.rs:777-785); cookie_store `TryFrom<&str>` strips it again (cookie_domain.rs:126-141) — same `Suffix("example.com")` |
| `Domain=EXAMPLE.COM` | §5.1.3: canonicalized lowercase | (matcher receives lowercase-stored domains) | cookie_store canonicalizes with `idna::domain_to_ascii` (cookie_domain.rs:128-141) — lowercases + punycodes; `url::Url` hosts are already lowercase. **H1's home-grown store must do the same canonicalization** (or disclose an ASCII-only approximation) |
| `Domain=com` vs `b.com` | (a) ✓ (b) "." ✓ (c) ✓ | `domain_return_ok('.com', 'b.com') = True` — and the full-jar probe sent `pwn=1` to both `a.com` and `b.com` | `Suffix("com").matches("b.com")` = true (cookie_domain.rs:71-76); PSL check skipped (no list wired) |
| empty domain `""` | (not an RFC case — restore-path artifact) | `domain_return_ok('', 'anything.test') = True` — the wildcard | n/a (Rust never stores empty domains) |

**Cross-implementation consistency:** cookie_store-0.22.1's `CookieDomain::matches` (cookie_domain.rs:68-83) implements exactly §5.1.3 (equality for HostOnly; suffix + preceding-dot + `is_host_name` for Suffix); http.cookiejar's `domain_return_ok` implements the same three conditions with its dot-prefix convention. The proposal's domain-match table is correct in both.

### M2 — RFC 6265bis §5.1.4 path-match (re-derived)

Request-path RP path-matches cookie-path CP iff (1) CP = RP, or (2) CP is a prefix of RP and CP ends with "/", or (3) CP is a prefix of RP and the first character of RP after the CP-prefix is "/". cookie_store's implementation (cookie_path.rs:21-31) is literally this formula. Proposal's table re-derived and confirmed for RP=`/account/inbox`: `/`→rule 2 ✅, `/account`→rule 3 ✅, `/account/`→rule 2 ✅, `/account/inbox`→rule 1 ✅, `/acc`→(b fails: next char "o", CP doesn't end "/") ❌, `/foo` vs RP=`/foobar` ❌.

Stress additions (derived, not in the proposal):

| CP | RP | Derivation | Match? |
|---|---|---|---|
| `/foo/` | `/foobar` | rule 2/3 need CP to be a prefix: `/foobar`.starts_with(`/foo/`) = false | ❌ (trailing-slash trap — the inverse of `/account/` above) |
| `/` | `/anything` | rule 2 | ✅ (universal, as in the proposal) |
| `/foo` | `/` | not a prefix | ❌ |
| `Path=` (empty attr) | any | §5.2.4: empty/invalid Path ⇒ default-path (§5.1.4 computes from the request URI, typically "/") — **H1's record must apply default-path, never store an empty path** | via default-path |
| `""` (empty path string, if ever stored) | `/account` | rule 3 vacuously: first char after the empty prefix is `/` | would match everything — must be made unreachable by the default-path rule |

### M3 — the wildcard monoid proof (H3, re-derived and verified)

In the free monoid (Σ*, ·, ε): `s.endswith(τ) ⟺ ∃σ ∈ Σ*: s = σ·τ`.
For τ = ε: the witness σ = s always exists ⇒ **∀s: s.endswith(ε)** — the empty suffix is contained in every string.
In `domain_return_ok`: `dotdomain = "."+domain` if `domain` non-empty and not dot-prefixed, else `dotdomain = domain`; for domain = ε this yields dotdomain = ε, so `req_host.endswith(ε) or erhn.endswith(ε)` is **true for every request host** (source verified; behavior verified: 4/4 hosts received the cookie). The disjunction makes it worse — either operand suffices.
Converse: ∀τ ≠ ε ∃s: ¬s.endswith(τ) (take any s with |s| < |τ|, e.g. s = ε). So universal matching ⟺ τ ∈ {ε}.
Conclusion (unchanged from the proposal, now independently derived): the wildcard is exactly the empty-domain case; excluding ε from the restore codomain (host-only records carry the concrete host; restore asserts `domain ≠ ""`) makes it **structurally impossible**. The empirical contrast (full-record `good.example` cookie: sent to good.example + sub.good.example, NOT evil.example) confirms the codomain restriction is sufficient.

### M4 — fork copy cost (H2, corrected)

Copy is per-record O(record size); records are bounded by the 4 KB-per-cookie practical limit (RFC 6265bis §6.1 implementation limit convention). Total = Θ(|Σ| · r̄) where r̄ = average record size. With |Σ| = 3×10³ (proposal's typical bound):
- Proposal's claim: ≤ ~1 MB, < 1 ms → assumes r̄ ≈ 350 B. **Plausible for the typical case but not the bound.**
- Corrected worst case: 3×10³ × 4 KB = **12 MB**; sequential memcpy at ~1-10 GB/s ⇒ **~1-12 ms**, plus per-record BTreeMap insert allocations. Still negligible against the existing O(DOM) `fork_parena` (runtime.rs:1401) — the conclusion stands; the constant was understated. State the worst case honestly in the revision.

### M5 — merge-lattice non-confluence (re-derived; stress item d)

Formalization. State = (J, S, T): J = cookie_store's map keyed (domain, path, name); S = the seam's `HashMap<String,String>` keyed name; T = tombstones keyed name. Events: `j_set` (server Set-Cookie → J upsert via reqwest hook), `s_set` (JS write → S upsert by name), `s_del` (JS expired write → S remove + T[name] + deletion push at current URL), `D` (drain: D₁ seam→HTTP at current URL, then D₂ HTTP→seam at current URL).

**Theorem (non-confluence).** S's key space (names) is a strict quotient of J's key space (domain, path, name) whenever two live records share a name. The drain D₂ lifts J→S through this quotient (last header pair wins, session.rs:527 `map.insert(n, v)`), destroying the distinction; D₁ then re-projects the collapsed value into J under a key **derived from the current URL** (session.rs:464), which need not be either original key. D therefore emits writes that correspond to no original event — the merged state is a function of interleaving order, not of the event set.

**Proof by exhibit N1 (same-origin, two records, one name).** At `a.example`: server sets `x=1` host-only (J key: HostOnly(a.example), "/", x) and `x=2` `Domain=example.com` (J key: Suffix(example.com), "/", x). Both match a.example; `jar.cookies(&url)` returns both pairs ("x=1; x=2" — order per cookie_store's map iteration, cookie_store.rs:211-237); D₂ collapses to S[x] = "2" (last insert wins). Any later D₁ re-adds "x=2" (seam attrs for a server-set cookie are empty — D₂ never persisted the Domain attribute into the seam) host-only at a.example → **upserts the HostOnly(a.example), "/", x slot from "1" to "2"**. The host-only record `x=1` is permanently destroyed; only the domain-wide `x=2` remains. Reordering the same event set (drain between the two `j_set`s) yields a different J — non-confluent. This mismerge requires **no cross-origin navigation at all** — it is strictly stronger than the audit's cross-origin read leak: it is a same-origin destructive write caused by the drain's own round-trip.

**Proof by exhibit C2 (cross-origin write clobbering — extension of the audit's read-side leak).** Navigate A (`a.example`, server sets host-only `sid=a`; the drain at A syncs S[sid]="a"), then navigate B (`b.example`, server sets host-only `sid=b`). The goto drain at B (session.rs:676) runs D₁ first: S still holds A's residue `sid=a` (runtime reuse, session.rs:297-305 — cookie state never cleared), re-added via `add_cookie_str("sid=a", &b_url)` → host-only upsert at b.example → **B's own `sid=b` record is overwritten with A's value "a" in the wire jar**. Every subsequent request to B carries `sid=a` — A's session token is injected into B's server. D₂ then reads back "sid=a" into S. The same event set with a drain ordered before B's `j_set` produces a different jar — non-confluent — and the audit's "re-scoping" is now exhibited as a **cross-origin WRITE** (cookie injection), not only a read leak.

**Does the proposal's single store still mismerge? (hunt result).** Under H1, D is deleted; the store is one map keyed (partition, domain, path, name) with per-key last-write-wins by arrival time. Residual hazards examined:
- Same-name different-path/domain JS writes → distinct keys, no collapse. OK.
- JS delete vs in-flight server set → arrival order decides; identical to browser semantics. OK.
- Concurrent same-key responses → arrival order; browsers race identically. OK.
- reqwest redirect hops → each hop's response passes through the CookieService with that hop's URL (vendored source, ResponseFuture::poll) — per-hop RFC-correct. OK.
- Runtime-local fallback store → test-lane only (verified: session runtimes always get network, session.rs:305-310). OK.
- Restore paths (shell.rs:1193/1374) writing the store directly — per-key upsert, no merge. OK.
**No mismerge found inside the single store.** The lattice genuinely dissolves; the tombstones' entire reason to exist (suppressing re-adds from the *other* store — session.rs:439-443, 505-521) disappears with the second store.

---

## Counterexamples & edge cases

### C1 — the failing test's exact root cause (stress item g; RUN and reproduced)

`test_expired_cookie_removed_not_resurrected` fails at **session.rs:2687** (`assert!(!session.current_cookies().contains_key("short"))`). Root-cause chain, every step file:line-verified:

1. Test sets `short=1; Max-Age=3600` via `host_set_cookie` → seam stores value `1`, attrs `"Max-Age=3600"` (`attrs_string()` preserves ALL attribute segments — parse_set_cookie, session.rs:2223-2252, pushes `(k,v)` pairs for every segment), expiry = now+3600.
2. Two drains keep jar and seam in sync (absolute-expiry re-add via `strip_expiry_attrs` + `Expires=<abs>` — session.rs:458-463 — this path is correct).
3. Test forces `cookie_expiry["short"] = 1.0` (session.rs:2685).
4. Drain: D₁ sees `1.0 <= now` → `expired_names = ["short"]` (session.rs:449-454) — correctly NOT re-added. The seam maps are cleaned (session.rs:468-481). **Then the deletion push** (session.rs:482-487): `deletion = "short=; Max-Age=0; Max-Age=3600"` — the stored attrs string (`"Max-Age=3600"`) is appended **un-stripped**. (Contrast: the live-cookie re-add path strips expiry attrs at session.rs:461; the deletion path does not.)
5. cookie-0.18.2 parses duplicate attributes **last-wins** (parse.rs:170-184: plain assignment `cookie.max_age = {...}` per segment) → the "deletion" is a **live cookie**: `short=""` with Max-Age=3600. cookie_store inserts it (not expired; same key (HostOnly(exp.example.com), "/", short) → upsert — cookie_store.rs:260-296).
6. Same drain, D₂: `cookie_jar.cookies(&url)` now returns `short=` → `map.insert("short", "")` (session.rs:527) → `current_cookies()` contains "short" → **assertion 2687 fails**.
7. Tombstones would not have saved it: the expired path writes no tombstone (session.rs:468-481 has none), and even if it had, the seam_has_network branch (session.rs:509-517) treats any reappearance as a server re-set and **clears the tombstone** — the heuristic cannot distinguish drain-induced re-adds from server re-sets.

**Diagnosis:** the failure is not "which map kept the expired cookie" (the seam correctly dropped it) — it is that the drain's deletion ENCODING is ambiguous (duplicate Max-Age) and the drain's own readback re-imports the poison in the same pass. A minimal pre-H1 fix exists (use `strip_expiry_attrs` or `deletion_string()` — which correctly preserves only Path/Domain, session.rs:2335-2343 — for the deletion push); the H1 store swap dissolves the entire class (no re-add, no readback; expiry is a record field with lazy filter-on-read). **The red test exists today and must gate either fix.**

### C2 — cross-origin cookie injection (extends the audit's read-side leak to a write)

Full chain in M5's exhibit C2 above: A's host-only `sid` residue in the reused runtime's seam is re-added at B's URL by the first drain at B, overwriting B's own same-name jar record. Wire requests to B then carry A's value. T1/T2 in H5 are red with certainty (mechanism trace; no behavior assumption unverified).

### C3 — `tab.headers` corruption by restore (Rust)

shell.rs:1175-1179 and 1356-1360 parse the checkpoint cookie JSON into `HashMap<String,String>` and assign it to `tab.headers` — a field whose contract is "last response headers" (written at session.rs:94/752 from `result.headers`). **No code reads `tab.headers`** (exhaustive grep). The write is dead but corrupts the field until the next navigation. Delete both branches; the live restore is the seam-map write (shell.rs:1191-1198 / 1367-1377), which migrates to store writes under H1.

### C4 — profile.py round-trip perpetuates wildcards (Python)

A wildcard record (empty domain, `domain_specified=False`) saved by `save_from_client` becomes `{domain: "", host_only: True}` (profile.py:64: `host_only = not domain_specified`); `apply_to_client` then restores `Cookie(domain="", domain_specified=False)` → wildcard again, and its exception fallback (profile.py:340-342) passes `domain=None` → `""`. The `domain ≠ ""` guard must be applied at BOTH the shell/loom restore and the profile restore, or the bug re-enters through the profile path after the shell fix.

### C5 — SQLite cache replay (stress item f) — verified NOT a resurrection vector

- Cache HIT returns early from `NetworkEngine::fetch` (network.rs:383-417) constructing `FetchResult` directly from `entry.resp_headers` — it **never passes through reqwest's CookieService**, so `set_cookies` is not re-fired.
- `set-cookie` headers ARE stored in cache entries (cache.rs:158-196 lowercases and stores all response headers; only `no-store` rejects), but grep confirms **no code path feeds cached headers back into the jar** — the cached headers flow only into `Page.headers`/`tab.headers` (both unread) and the ledger.
- 304 revalidation: a real 304 goes through reqwest → its Set-Cookie (if any) fires through the hook once — RFC-correct.
- **Answer to the proposal's open question (1): no out-of-layer resurrection vector exists today.** Residual caution: the guarantee is structural only as long as cache hits keep bypassing the cookie hook — H5 should pin it with a test (cache a response whose headers include Set-Cookie; hit; assert the store is unchanged).

### C6 — `Domain=com` acceptance is live in both lanes (verified, not hypothetical)

Rust: reqwest never wires a PSL (cookie_store's `public_suffix_list` stays `None`; the `public_suffix` default feature compiles the capability but nothing populates it) → `Domain=com` inserts and matches every `.com` host (cookie_domain.rs:71-76). Python: `httpx.Cookies.set("pwn","1",domain="com")` → empirically replayed to `a.com` and `b.com`. The proposal's H4 premise is fact, and partitioning is currently the ONLY containment in either lane.

### C7 — drain-deletion push is URL-relative (pre-existing, H1-relevant)

The JS deletion push (runtime.rs:434) and the drain's expired deletion (session.rs:488) both target the CURRENT page URL. A deletion for a cookie whose jar record has a different Domain attribute deletes nothing (different key) — for JS deletions of Domain-attribute cookies this is accidentally browser-correct (document.cookie can't see the Domain attribute; RFC 6265 §5.5 host-only deletion), but combined with the name-keyed seam it produces the collapse in M5/N1. Under H1 the store-keyed delete replaces both sites with exact-key deletion.

### C8 — §5.4 wire ordering is a behavior CHANGE (disclose)

cookie_store's request values iterate `BTreeMap`s keyed (domain, path, name) (cookie_store.rs:211-237) — **lexicographic**, not RFC 6265 §5.4 (longest-path-first, then earliest-created-first). H1's §5.4 ordering is a spec-conformance improvement but a wire-visible delta vs today's jar; H5's ordering test should pin §5.4 AND record the delta as disclosed.

---

## Discovery

1. **`tab.headers` is a dead, corrupted field** (C3): restores stuff cookie maps into it; nothing reads it; navigation overwrites it. Deleting the restore writes is free and required for the fix.
2. **profile.py already implements H3's mechanism end-to-end and is LIVE** (session.py:263-265, 755, 2188, 2926): full-record SQLite + JSON persistence, direct `http.cookiejar.Cookie` construction on restore. H3 should converge shell.py/loom.py onto this schema (one record format, as the brief demands) instead of adding a second one. The wildcard re-entry edge (C4) comes with it.
3. **`PartitionedCookieJar` is dead code in the Python live request path** — only `tests/test_s6_partitioning.py` imports it. The Python lane's live cookie behavior is the unpartitioned httpx jar. H4's "parity" target is a spec module, not live behavior; promoting discovery: wiring partition.py into the Python fetch path is its own topic (or part of H4's scope).
4. **fetch.py:309-310 and 654-656 re-create empty-domain cookies in the live fetch path** (impersonated-session copy and TLS-fallback copy) — fixing only shell.py/loom.py leaves active wildcard writers.
5. **Cross-origin cookie INJECTION (write), not just leak** (M5/C2): the drain's re-add overwrites the destination origin's own same-name jar record with the source origin's value. The audit listed exfiltration; injection into B's jar (and B's server) is the sharper edge and belongs in T1/T2's assertions.
6. **Same-origin name-collapse mismerge (M5/N1)**: two records of ONE origin with the same name (host-only + Domain-attribute) collapse and destructively re-write — the two-store lattice mismerges even without any cross-origin navigation.
7. **Duplicate-Max-Age deletion encoding** (C1): the drain's expired-deletion string embeds stale Max-Age; cookie crate parses last-wins; the deletion becomes a live re-add. Independent one-line fix available pre-H1 (`strip_expiry_attrs`/`deletion_string`), red test already in the tree.
8. **`iter_cookies_any` does not exist** — the reqwest 0.12.28 `CookieStore` trait is exactly `{set_cookies, cookies}` (verified in the vendored source); the request path skips the store when a Cookie header is already present (a usable hook for H4's partitioned pre-attach).
9. **The `Arc<dyn CookieStore>` type erasure** in `cookie_provider` means the concrete `Arc<DoshCookieStore>` handle must be kept alongside for store-API calls (js-projection, deep-copy, partition writes).

## Verification trail

All checks this pass (read-only; every file:line was read, every command run):

**Rust core (dosh-browser-core/src):**
- runtime.rs:66-101 (InnerSeam fields incl. all 4 cookie maps + ws_ledger disclosure comment), 371-381 (host_get_cookie unfiltered), 383-444 (host_set_cookie + deletion push at 434), 494/570 (seam client clone, provider-less fallback), 772-780 (init), 809-810 (host callables registered), 844-848 (load_document sets seam url), 1401 (fork_parena), 1789-1810 (networkless seam tests poking maps).
- session.rs:7 (CookieStore import), 47-103 (Tab struct, push), 163-190 (Session fields), 297-313 (get_or_create_runtime reuse), 362-394 (drain console/storage sections), 398-530 (drain cookie section — full read), 548-620 (current_cookies + set_cookie), 650-756 (process_fetch_result, Page build, push), 838-860 (form POST), 883-893 (goto_html drain), 1437-1470 (fork), 2222-2352 (parse_set_cookie, ParsedCookie::{expiry_epoch, is_expired, attrs_string, to_cookie_string, deletion_string}), 2364-2383 (strip_expiry_attrs, is_cookie_attr_key), 2406 (mod tests), 2465-2710 (all cookie tests; 2575-2596 fork test; 2604-2629 attrs test; 2631-2661 deletion test; 2663-2692 expired test).
- shell.rs:55-82 (command help), 156-161/368-403/437-473 (SQLite schema + checkpoint/state CRUD), 669-670 (idempotency clear at 256), 790-815 (sealed headers — different struct), 995-1055 (cookies command), 1057-1078 (cookies.set/auth.import), 1143-1215 (checkpoint save + restore — tab.headers write at 1177, seam write at 1193), 1216-1241 (state.snapshot), 1283-1337 (state.diff), 1345-1388 (state.restore — tab.headers at 1358, seam at 1374), 1436-1447 (tabs command — no headers read), 1505-1527 (history traverse), 2525-2540 (attestation.resume), 2604 (mod tests), 2606/2689-2709 (cookie sync tests).
- network.rs:120-180 (NetworkEngine + cookie_provider choke point), 209-211 (set_cookie), 380-445 (cache HIT early return — no cookie hook), 541-618 (dispatch/store paths read).
- cache.rs:105-229 (lookup, insert, update_on_304 — headers stored wholesale, no set-cookie consumer), cache_sqlite.rs:144-229 (get_result/store/renew).
- attestation.rs:165-185 (inspect uses current_cookies), 455-475 (handshake checkpoint save), 542-600 (resume_handshake → session.set_cookie, example.com fallback at 563-566).
- login.rs:412-467 (verify_logged_in signature + cookie usage).
- assist.rs:85-94 (cookies step → cookies command), datadome.rs:363 (contains_key), sdk.rs:586-603 (test jar write), security.rs:65-66 (cookie_violates_policy — unrelated to storage).
- Greps: `cookie` across all .rs (complete consumer list assembled); `add_cookie_str|set_cookies|cookie_jar` (complete writer list); `.fork()` (one test caller); `tab.headers|t.headers` (3 writes, 0 reads); `with_suffix_list|public_suffix` in reqwest (0 hits).
- **Test run:** `cargo test -p dosh-browser-core --lib test_expired_cookie_removed_not_resurrected` → **FAILED at session.rs:2687** (assertion `!current_cookies().contains_key("short")`).

**Vendored crate sources (~/.cargo/registry/src/index.crates.io-…):**
- reqwest-0.12.28/src/cookie.rs (trait def lines 9-14; Jar impl; CookieService skip-if-present + response set_cookies), async_impl/client.rs:1210 (cookie_provider signature), Cargo.toml (cookies feature → dep:cookie_store, default features on).
- cookie_store-0.22.1: Cargo.toml [features] (public_suffix default), cookie_store.rs:46-48/91-97 (public_suffix_list Option + with_suffix_list), 249-296 (insert: PSL check only if list present; DomainMismatch), 211-237 (matches — BTreeMap iteration, non-§5.4 ordering), cookie_domain.rs:12-83 (§5.1.3 exact; matches impl; IP/host checks), 126-141 (TryFrom: leading-dot strip + idna::domain_to_ascii), cookie_path.rs:9-31 (§5.1.4 exact).
- cookie-0.18.2: parse.rs:155-200 (attribute loop — duplicate max-age last-wins), lib.rs:777-785 (domain() strips leading dot).

**Python lane (webresearch/):**
- shell.py:378-408 (_live_cookie_map/_restore_cookie_map), 821-829 (checkpoint), 834-852 (restore), 855-875 (state.snapshot), 879-881 (state.diff cookies), 931 (state.rollback), 298-347 (store save/get).
- loom.py:258-281 (_checkpoint_and_close_locked — name→value checkpoint on eviction).
- session.py:263-265 (Profile.apply_to_client at startup), 637-643 (new_tab), 755/2188/2926 (save_from_client), 1526/1611/1729/1772 (dict(client.cookies) login reads).
- fetch.py:32-35 (_enforce_cookies), 309-310 (empty-domain copy), 654-656 (empty-domain copy).
- profile.py:46-77 (_cookie_to_dict), 215-276 (save_cookies full-record SQLite+JSON), 294-345 (apply_to_client — direct Cookie construction; empty-domain fallback at 340-342).
- engine/partition.py:1-200 (double-key model, _registrable host-keyed disclosure, request_cookies); consumers grep → tests/test_s6_partitioning.py only.
- Greps: cookie roundtrips across all .py (complete list in H3 table).

**Venv experiments (.venv, Python 3.14.7, httpx 0.28.1):**
1. `httpx.Cookies.set("sid","secret")` → `domain='' domain_specified=False domain_initial_dot=False path='/' secure=False expires=None`.
2. Wildcard replay: `sid=secret` delivered to evil.example, good.example, anything.test, sub.good.example (all four).
3. `DefaultCookiePolicy.domain_return_ok` source printed — no empty-domain guard (`dotdomain = domain` falsy branch + endswith).
4. Full-record restore (`Cookie(domain="good.example", domain_specified=True, secure, expires, HttpOnly rest)`) → good.example ✓, sub.good.example ✓, evil.example → `Cookie: None`.
5. Domain-match adversarial table through `domain_return_ok`: `.example.com`×{example.com ✅, www ✅, notexample ❌}, `.com`×{a.com ✅, b.com ✅}, IP host ❌, empty domain ✅ (wildcard).
6. `httpx.Cookies.set("pwn","1",domain="com")` → replayed to a.com AND b.com (Python-lane PSL gap).

**Spec basis:** RFC 6265bis §5.1.3 (domain-match), §5.1.4 (path-match + default-path), §5.2.2-5.2.4 (attribute processing, leading-dot strip, empty-Path default), §5.3 (storage model; PSL rejection), §5.4 (Cookie header ordering), §5.5 (document.cookie), §6.1 (size limits) — re-derived from the RFC rules and cross-checked against both implementations' source.

**Open items passed to S3/S4:** (1) H1's fix list must include shell.rs:1177/1193, 1358/1374 migrations + a decision on the Rust checkpoint schema (full-record for cross-lane parity); (2) H3's fix list must include loom.py:266-268, fetch.py:309-310/654-656, and the profile.py empty-domain guard (C4); (3) H4's wiring needs the partition-blind-trait amendment (pre-attached Cookie header via the skip-if-present hook + out-of-band response partition tagging) and an explicit statement that Python parity is module-only; (4) H5 wording: existing tests require mechanical rewrite; add a cache-replay pin (C5) and a §5.4 ordering pin with the disclosed delta (C8).
