# Proposal — Cookie Origin Isolation (v1)

## Internal reasoning

**The leak is a data-model bug, not a filter bug.** The verified evidence shows the Rust seam stores cookies in four `HashMap<String, _>` maps keyed by *cookie name only* (`runtime.rs:71-101`: `cookies`, `cookie_attrs`, `cookie_expiry`, `cookie_tombstones`). The origin of a cookie is destroyed at write time — it never enters the record. No read-side filter can recover information that was never stored. Therefore every fix that operates at the drain (`session.rs:362-530`) is doomed to approximate: the drain's only origin input is the *current* tab URL (`session.rs:400-402`), which is a property of the moment, not of the records.

**The drain's merge is provably origin-illiterate.** `drain_runtime_telemetry` re-adds every seam cookie via `add_cookie_str(&cookie_str, &url)` against the current page's URL (`session.rs:468` region). reqwest's Jar scopes a cookie with no `Domain` attribute to the URL's host — this is how the existing same-origin test works at all (`session.rs:2630-2640` proves the mechanism lands host-only cookies). So a host-only cookie written at origin A is silently re-issued as a host-only cookie of origin B on the first drain after navigation. The same-name keying adds a second, dual failure: two origins writing `sid` clobber each other in the seam, and a JS deletion on B tombstones the *name* (`cookie_tombstones: HashMap<String, f64>`), suppressing A's distinct `sid` from visibility — cross-origin denial on top of cross-origin leak.

**Why the tombstones exist at all.** Every line of tombstone logic (`session.rs:439-443`, `505-521`) is about "don't re-add from the *other* store." Tombstones are an artifact of having two stores (wire jar + seam jar) that must be reconciled by a lazy, origin-blind merge. The failing-test machinery (`test_expired_cookie_removed_not_resurrected`, `session.rs:2663`) is a symptom of merge ordering, not of any browser semantic. This is the key architectural inference: **delete the second store and the merge lattice — including tombstones — dissolves.** One store, two pure projections (wire header, `document.cookie`), origin captured synchronously at write time.

**This architecture rewards the store swap.** The project's CRITICAL RULE is home-grown everything, and reqwest 0.12.28 (with the `cookies` feature, `Cargo.toml:12`) exposes `reqwest::cookie::CookieStore` as a trait with exactly two methods (`set_cookies` from response headers, `cookies(&url)` for the request header), attachable via `ClientBuilder::cookie_provider`. Both network clients are already built through one choke point (`network.rs:159-170`). Replacing `Arc<reqwest::cookie::Jar>` with a home-grown `DoshCookieStore` is mechanical, keeps every wire request flowing through our own code, and *deletes* more code than it adds (the ~130-line cookie section of the drain plus the four seam maps go away). The origin is available at write time: `load_document` sets `seam.0.url` synchronously on every document load (`runtime.rs:844-848`), and `get_or_create_runtime` refreshes it (`session.rs:300-303`).

**The Python bug is the same disease in a different organ.** `_live_cookie_map` collapses the jar to `{name: value}` (`shell.py:378-388`), destroying domain/path/secure/expiry at serialization time; `_restore_cookie_map` then calls `client.cookies.set(name, value)` with httpx's default `domain=""` (`shell.py:391-406`), and the checkpoint/restore paths inherit the same shape (`shell.py:822-828`, `843-852`, `931`). I verified empirically in the repo venv (Python 3.14.7, httpx 0.28.1): `httpx.Cookies.set("sid","secret")` builds `domain=''`, `domain_specified=False`, `path='/'`, and the restored cookie is replayed to **every** host — `evil.example`, `good.example`, `anything.test` all received `sid=secret`. The responsible matcher (`DefaultCookiePolicy.domain_return_ok`, source printed from the venv) computes `dotdomain = domain` when the domain is falsy, then tests `req_host.endswith(dotdomain)` — and `"".endswith("")`-style suffix tests are vacuously true. There is no empty-domain guard in 3.14. Fix at the record level again: full-record serialization, direct `http.cookiejar.Cookie` construction on restore.

**What a naive solution gets wrong** (each is the obvious patch and each fails):
1. *Filter `host_get_cookie` by current URL* — impossible (seam has no origin data) and insufficient (the wire jar was already poisoned by the drain's re-add).
2. *Clear the seam on navigation* — breaks JS-only cookies (never round-tripped through a server), still leaves the wire jar poisoned, and re-scoping re-occurs for any JS write after navigation.
3. *Keep two stores but add origin fields to seam records* — re-creates a three-way merge (wire ↔ seam ↔ tombstones) that must be proven confluent; the current code demonstrates how hard that is (13 drain call sites, `shell.rs:887…2708`).
4. *Python: set `domain=<current host>` on restore* — still loses `host_only`/`secure`/`expires`/`http_only` and mis-scopes `Domain`-attributed cookies; partial-record restore is the same class of bug at lower intensity.
5. *Fork: snapshot-on-write or re-scope tricks* — cookies have no rescope semantics; the honest fork semantic is deep-copy + divergence-only (never merges back), exactly like a real browser's duplicated profile. Deep-copy cost is trivially bounded (see H2 math) against the current O(1) `Arc` clone that mutates the parent's auth state (`session.rs:1448` region: `forked_session.network = self.network.clone()`; `network.rs:135`: `cookie_jar: Arc<reqwest::cookie::Jar>` inside a `#[derive(Clone)]` struct).

**Partitioning is load-bearing, not decorative.** `partition.py` already implements the double-keyed `(top_site, frame_origin)` model with a disclosed no-PSL approximation (host-keyed `_registrable`, over-partitions subdomains, never under-isolates — `partition.py:13-41, 99-106`). Adopting the same key in the Rust store is (a) brief-mandated consistency, and (b) the safety net for the PSL gap: a hostile `Set-Cookie: sid=x; Domain=com` is domain-match-legal per RFC 6265bis (see H1 math), but with partitioning it lives only in `(a.com, a.com)` and is invisible to every other top site and every third-party frame. Over-partitioning breaks subdomain SSO (`a.com` → `x.a.com` navigations) — this is the disclosed cost already accepted in the Python lane; Rust should inherit the same cost rather than silently diverge.

---

## Hypotheses

### H1 — Rust: one home-grown cookie store, two projections, write-time origin capture

**Mechanism.** New module `dosh-browser-core/src/cookie_store.rs` with `DoshCookieStore: reqwest::cookie::CookieStore + Send + Sync` (interior mutability via `Mutex<BTreeMap<Key, CookieRecord>>`). `NetworkEngine.cookie_jar: Arc<DoshCookieStore>`; both clients get `.cookie_provider(store.clone())` (`network.rs:159-170` is the single choke point). The record:

```
CookieRecord {
  partition: (Site, Site),   // (top_site, frame_origin); default (top, top) for top-level docs
  name, value: String,
  domain: String,            // canonicalized lowercase; host string when host_only
  host_only: bool,           // Domain attribute absent ⇒ true
  path: String,              // default "/" (RFC 6265bis §5.1.4 default-path)
  secure: bool, http_only: bool,
  expires: Option<f64>,       // absolute epoch secs; None = session cookie
  created_at: f64,           // RFC 6265 §5.4 wire ordering (retained on upsert per §5.3)
}
Key = (partition, domain, path, name) — same triple cookiejar uses, extended by partition.
```

Writers (only two, both carry context synchronously): server `set_cookies(headers, url)` from the reqwest hook — parse with the existing `parse_set_cookie` (`session.rs:2223`, move into the module) — and JS `host_set_cookie` via the seam, anchored to `seam.0.url` (set by `load_document`, `runtime.rs:844-848`). Readers (pure projections):
- `wire(u,t) = { r : part(r)=part(u) ∧ (r.host_only ? host(u)=r.domain : domain-match(host(u), r.domain)) ∧ path-match(path(u), r.path) ∧ (r.secure ⇒ secure(u)) ∧ ¬expired(r,t) }`, serialized longest-path-first then oldest-`created_at`-first (RFC 6265 §5.4).
- `js(u,t) = { r ∈ wire(u,t) : ¬r.http_only }` — this is `document.cookie`.

Deletion (JS `Max-Age=0` or expired write) removes the record; server re-set re-inserts (last write wins per key, `created_at` retained). The drain's cookie section (`session.rs:400-530`) and the four seam maps (`runtime.rs:76-97`) are **deleted**; the drain keeps only console/posts/navigation telemetry. Runtimes built without network get a runtime-local store — the disclosed pattern already used for `ws_ledger` (`runtime.rs:86-90`) — so existing networkless tests (`runtime.rs:1791+`) keep passing. `Session::current_cookies` (`session.rs:552`) becomes the js-projection for the current tab URL, so shell cookie evidence stops leaking cross-origin values. `Session::set_cookie` (`session.rs:558+`) writes once into the store instead of two jars.

**Math — RFC 6265bis domain-match (§5.1.3), worked.** Define: string S *domain-matches* D iff (1) S = D (both canonicalized lowercase), or (2) D is a suffix of S ∧ the last character of S not included in D is "." ∧ S is a host name (not an IP literal). Concrete cases:

| Cookie | domain, host_only | Request host H | Trace | Match? |
|---|---|---|---|---|
| `sid` set at A (no Domain attr) | `site-a.example`, T | `site-a.example` | host-only ⇒ equality: H = domain | ✅ |
| same | `site-a.example`, T | `site-b.example` | H ≠ domain | ❌ |
| same | `site-a.example`, T | `sub.site-a.example` | host-only ⇒ equality fails even though domain-match holds | ❌ |
| `Domain=example.com` | `example.com`, F | `example.com` | rule 1: identical | ✅ |
| `Domain=example.com` | `example.com`, F | `www.example.com` | suffix ✓; char before suffix is "." ✓; hostname ✓ | ✅ |
| `Domain=example.com` | `example.com`, F | `notexample.com` | suffix ✓ ("notexample.com" ends "example.com") but preceding char is "t" | ❌ |
| `Domain=example.com` | `example.com`, F | `192.0.2.9` | rule 1 ✗; rule 2c fails (IP) | ❌ |
| `Domain=com` (hostile) | `com`, F | `a.com` | "a.com" ends "com"; preceding char "." ⇒ rule 2 holds — **RFC-legal** | ✅ ← the PSL gap; neutralized by partitioning (record confined to `(a.com,a.com)`, invisible at `b.com`) |

**Math — path-match (§5.1.4), worked.** Request-path RP path-matches cookie-path CP iff (1) CP = RP, or (2) CP is a prefix of RP and CP ends with "/", or (3) CP is a prefix of RP and the first character of RP after the CP-prefix is "/". With RP = `/account/inbox`:

| CP | Trace | Match? |
|---|---|---|
| `/` | rule 2 (prefix, ends "/") | ✅ (universal) |
| `/account` | rule 3 (next char "/") | ✅ |
| `/account/` | rule 2 | ✅ |
| `/account/inbox` | rule 1 | ✅ |
| `/acc` | prefix ✓ but next char "o" ✗, CP doesn't end "/" | ❌ |
| `/foo` (vs RP=`/foobar`) | prefix ✓ but next char "b" ✗ | ❌ (the classic prefix trap) |

**Predicted outcome.** The audit attack is double-locked: at `https://site-b.example/`, `js(u_B)` excludes A's host-only `sid` both by partition (`(b,b) ≠ (a,a)`) and by host equality; `wire(u_B)` likewise, so the Cookie header to B is empty. `document.cookie` semantics conform to RFC 6265bis §5.6 (HttpOnly invisible to JS, Secure-only-in-secure-context, absolute expiry preserved — no drain-time lifetime reset). The existing same-origin tests (`session.rs:2630-2693`) pass unchanged.

**Feasibility.** Effort: M-L (~2-4 focused days; new module ~350 lines; deletions exceed additions in `session.rs`/`runtime.rs`). Risk: medium — mechanical risks are the provider swap and `Cookie`-header ordering parity (mitigated by pinning §5.4 ordering in tests); semantic risk is any missed drain-equivalent behavior (expiry pruning becomes lazy filter-on-read plus prune-on-write — strictly simpler).
**Proven by:** the hermetic red→green differential of tests T1-T4/T7-T9 (H5) — several must fail on today's code. **Disproven by:** a required behavior that only the lazy two-store merge provides (e.g., a shell flow expecting cookie writes to reach the wire jar only after a drain), or a reqwest 0.12 provider constraint that blocks the swap.

### H2 — Rust: `fork()` deep-copies the store; divergence-only semantics, honestly disclosed

**Mechanism.** At `fork()` (`session.rs:1442-1470`), replace the shared-store consequence of `forked_session.network = self.network.clone()` with `store.deep_copy()` into the fork's `NetworkEngine` (the Arc clone of everything *else* in `NetworkEngine` — rate limiter, ledger, cache — is fine to keep shared; only cookie state must diverge, matching the existing deep copies of `local_storage` (`session.rs:171`, a value-clone) and `fork_parena`). Document the semantics in `fork`'s doc comment: **the fork never re-merges; it diverges permanently** — identical to a real browser's duplicated profile. No API performs or promises a join.

**Math.** Copy cost: Θ(|Σ|) records, each O(1) strings bounded by the 4 KB-per-cookie RFC limit; with |Σ| ≤ 3×10³ typical, ≤ ~1 MB and < 1 ms — negligible against the already-O(DOM) `fork_parena`. Divergence formalization: post-fork, parent and fork evolve as independent transition systems over Σ_P × Σ_F with disjoint write sets; we define **no join operator**. Declaring a merge (as "speculative session that re-merges" might tempt) would require a record-level provenance lattice with conflict resolution — rejected as dishonest scope; today's code silently "merges" by aliasing, which is the bug (a fork's logout mutates the parent's auth state).
**Predicted outcome.** Fork writes (set/delete/expiry) are invisible to the parent and vice versa; "independent speculative session" becomes literally true.
**Feasibility.** Effort: S (<0.5 day). Risk: low — but S2 must enumerate `fork()` call sites in shell commands to confirm no flow depends on aliasing (unverified this turn; flagged).
**Proven by:** T5 (fork isolation) red on today's code (fork deletion removes parent's cookie), green after. **Disproven by:** a shell flow that requires the fork to share post-fork cookie writes with the parent (would be a semantics decision to renegotiate, not a patch).

### H3 — Python: full-record serialization; wildcard replay structurally impossible; `new_tab` collision fixed

**Mechanism.** One record schema both lanes (JSON): `{name, value, domain, host_only, path, secure, http_only, expires, partition}`.
- `_live_cookie_map` (`shell.py:378`) returns full records from `client.cookies.jar` (each `http.cookiejar.Cookie` carries `domain`, `domain_specified` ⇒ `host_only = ¬domain_specified`, `path`, `secure`, `expires`, `get_nonstandard_attr("HttpOnly")`).
- `_restore_cookie_map` (`shell.py:391`) constructs `http.cookiejar.Cookie` objects directly and `jar.set_cookie(...)` — **not** `httpx.Cookies.set`, which hard-codes `secure=False, expires=None, domain_specified=False` (verified in the venv). `set_cookie` inserts without re-validation: faithful restore of a previously-validated jar.
- Checkpoint (`shell.py:822`), restore (`846`), `state.snapshot` (`860`), state restore (`931`) all round-trip the full records; `save_checkpoint` persists JSON text so no SQLite migration is needed.
- Legacy checkpoints (`[{name,value}]`): restore host-only against `host(chk["url"])` (the checkpoint already stores its URL, `shell.py:828`), with a disclosure note — or skip-and-warn; S2 tests both (see rejection candidates).
- `new_tab` (`session.py:637-643`): explicit `tab_id` collision raises `ValueError`; auto-id scans `max numeric suffix + 1` instead of `len+1` (today, closing `tab_1` from `{tab_1, tab_2}` regenerates `tab_2` and silently destroys a live tab — the assignment `self._tabs[tid] = Tab(tid)` replaces).

**Math — the wildcard proof.** In the free monoid Σ*, ∀s: s·ε = s, hence s `endswith` τ ⟺ ∃σ: s = σ·τ. For τ = ε the witness σ = s always exists ⇒ ∀s: `s.endswith(ε)`. Python 3.14's `DefaultCookiePolicy.domain_return_ok` (source verified in the venv) computes `dotdomain = domain` when the domain is falsy and tests `req_host.endswith(dotdomain) or erhn.endswith(dotdomain)` with no emptiness guard — so domain ε yields `return_ok` for **every** host (empirically confirmed: the restored cookie replayed to `evil.example`, `good.example`, and `anything.test`). Conversely ∀d ≠ ε ∃s: ¬s.endswith(d) (any s not having d as suffix, e.g. |s| < |d|) ⇒ scoping is achievable exactly when ε is excluded from the reachable domain values. Therefore: make the restore codomain exclude ε — by construction (host-only records carry the concrete host; the restore path asserts `domain ≠ ""`) — and the wildcard is **structurally impossible**, not merely tested-away. Verified contrast in the venv: a full-record cookie for `good.example` (`domain_specified=True`) was sent to `good.example` and `sub.good.example` but **not** to `evil.example` (`Cookie: None`).
**Predicted outcome.** Restored cookies replay only to RFC-scoped hosts; secure/expiring/host-only/HttpOnly attributes survive checkpoints and snapshots; `new_tab` can no longer destroy live tabs.
**Feasibility.** Effort: M (~1 day). Risk: low-medium — consumers of `_live_cookie_map`'s shape are internal (`shell.py:860, 931`); `dict[str,str]` annotations change to record dicts; legacy-checkpoint migration is the only behavioral judgment call.
**Proven by:** T10-T13 red (T10 replays today — empirically demonstrated) → green. **Disproven by:** a downstream consumer (Loom/skills) that requires the `{name:value}` collapse — none found by grep this turn; S2 must confirm.

### H4 — Partition parity: the Rust store adopts `partition.py`'s double key

**Mechanism.** Records keyed by `(top_site, frame_origin)` exactly as `partition.py:99-106`: `site = scheme://host` (host-keyed; disclosed no-PSL approximation that over-partitions subdomains and never under-isolates), first-party = `(top, top)`. Top-level documents default `(top, top)`; frame runtimes get `(top, frame_origin)` when frame documents hydrate (the `FrameSeed`/`frame_docs` lane exists, `session.rs:1479-1485`). Third-party requests carry only their `(top, frame)` partition — the Python lane's `request_cookies` semantics (`partition.py:167-196`). The Rust lane currently has **no** partitioning (one global jar shared by all tabs/runtimes), so this is parity-creation, not regression.
**Math — why partitioning closes the PSL gap.** The hostile `Domain=com` cookie (shown RFC-legal in H1's table) is stored in partition `(a.com, a.com)`. A top-level navigation to `b.com` reads `(b.com, b.com)` ⇒ invisible. A third-party request to `x.com` from an `a.com` page reads `(a.com, x.com)` ⇒ invisible. Host-keyed same-site comparison makes even `a.com → x.a.com` requests third-party (`partition.py:23-28`), so the over-broad cookie never escapes its top-site partition. Cost, stated honestly: legitimate subdomain SSO (`Domain=a.com` shared `a.com`↔`x.a.com`) is also partitioned away — the same disclosed cost `partition.py` already accepts; consistency beats divergence.
**Predicted outcome.** Cross-lane identical scoping semantics under one record schema; the PSL absence becomes a disclosed, safety-direction-correct approximation in both lanes.
**Feasibility.** Effort: S-M on top of H1 (the record already carries the field; wiring is `load_document`/frame-hydration passing the partition key). Risk: medium — frame-lane routing touches `frame_runtimes` lifecycle (`session.rs:681, 891`).
**Proven by:** T8 (`Domain`-attribute scope-expansion test) and a partition-isolation test. **Disproven by:** a real-site flow requiring first-party cookies on third-party subresource requests (a login-surface compatibility break — Critic A territory).

### H5 — Hermetic security test suite with red/green differential (the falsifiability contract)

**Mechanism.** All tests hermetic (no network): `goto_html` fixtures (`session.rs:2630` style) and venv-level http.cookiejar simulation for Python. Rust: T1 cross-origin host-only leak (A sets `sid`; navigate B; assert `document.cookie` at B excludes it **and** the jar's header for B is empty); T2 wire isolation under fetch; T3 same-host navigation preserves cookies (path change only); T4 JS-set cookie visible to same-origin wire fetch; T5 fork isolation both directions; T6 fork expiry divergence; T7 existing deletion/resurrection tests keep passing; T8 Domain-attribute expansion blocked by partition; T9 unit tables for domain-match/path-match (the exact matrices above as exhaustive unit cases). Python: T10 wildcard replay (restore → request `evil.example` → assert no `Cookie` header; red today — verified empirically this turn); T11 attribute round-trip (secure/expires/host_only/http_only pre == post); T12 legacy checkpoint migration scoping; T13 `new_tab` collision.
**Predicted outcome.** T1, T2, T5, T10, T13 fail on current code and pass after H1-H3; T3, T4, T7 pass before and after (regression guard).
**Feasibility.** Effort: M (~1-1.5 days). Risk: low. **Proven by:** the differential itself — a security suite that cannot fail on the vulnerable code is not evidence (honesty rule). **Disproven by:** any test in the red set that *passes* on current code, which would invalidate the corresponding hypothesis' mechanism.

---

## Rejection candidates

- **H4 is the weakest** — it's the most scope-creep-prone (frame lane, over-partitioning breaks subdomain SSO) and the audit's Tier-0 is the top-level cross-origin leak. It still deserves testing because (a) the brief explicitly demands no-regression/consistency with `partition.py`, (b) the partition field is cheap to carry now and expensive to retrofit, and (c) it is the only PSL-gap safety net. If time-boxed, ship H1 with the field present and routing deferred — the schema decision is the load-bearing part.
- **"Clear the seam on navigation"** — the naive competitor, deliberately not a hypothesis: it destroys JS-only cookies (no server round-trip to repopulate from), leaves the wire jar poisoned by earlier drains, and still re-scopes any post-navigation JS write. Kept here as the foil S2 should formally kill with a counterexample test.
- **H3's legacy-checkpoint migration (host-only-attach vs skip-and-warn)** — the proposer suspects skip-and-warn is the safer default (attach-to-URL could restore a cookie to a *redirect* URL captured at checkpoint time, mildly over-scoping within one host). Host-only-attach preserves the high-value retention case (logged-in sessions survive restart); test both, prefer whichever the adversarial pass can't break.
- **Runtime-local fallback store for networkless runtimes** — a disclosed approximation; the harsher alternative (`host_get_cookie` returns `""` without a store) is more honest-looking but breaks existing networkless tests (`runtime.rs:1791+`) and removes a legitimate offline-testing capability. Flagged for Critic C; the fallback matches the existing `ws_ledger` disclosure pattern (`runtime.rs:86-90`).
- **Tombstone removal** (implied by H1, not separately hypothesized): if S2/S3 finds a resurrection vector *inside* the single store (e.g., the SQLite response cache re-firing `set_cookies` on replay — **unverified this turn**, flagged as an open question), a per-record `deleted_by_js` marker might return. The hypothesis is that it won't be needed; the graveyard should hold the counterexample if it exists.

---

## Verification trail

Checks performed this turn (read-only; all file:line verified):

- `dosh-browser-core/src/session.rs:294-313` — `get_or_create_runtime` keyed by tab id, reuses runtime across navigations, overwrites `seam.0.url`, never clears cookie state.
- `session.rs:400-405` — drain pivot is `current_tab().url` (current page URL).
- `session.rs:437-491` — seam→HTTP re-add via `add_cookie_str(&cookie_str, &url)` (re-scoping); expired handling removes from seam and issues `Max-Age=0` deletions *at the current URL*.
- `session.rs:494-521` — HTTP→seam read via `cookie_jar.cookies(&url)`; name-keyed tombstone reconciliation.
- `session.rs:552-620` — `current_cookies` (name→value seam map exposed to shell); `set_cookie` dual-jar writes.
- `session.rs:1442-1470` — `fork()`: `forked_session.network = self.network.clone()`; `local_storage` value-clone; `Self::new(self.client.clone())`.
- `session.rs:169-171` — `Session` fields (`client`, `local_storage: HashMap<String, HashMap<String,String>>` = deep on clone).
- `session.rs:2223-2287` — `parse_set_cookie`, `expiry_epoch`, `is_expired`, `attrs_string` (record parsing already exists).
- `session.rs:2630-2662, 2663-2693` — existing deletion/persistence and expired-not-resurrected tests (same-origin; document the current machinery).
- `session.rs:880-893` — navigation drains, bumps `document_epoch`, clears frame runtimes; cookie maps untouched.
- `dosh-browser-core/src/runtime.rs:71-101` — `InnerSeam`: `cookies`/`cookie_attrs`/`cookie_expiry`/`cookie_tombstones` all `HashMap<String,_>` **name-keyed**; `network: Option<Arc<NetworkEngine>>`; `url: Mutex<String>`.
- `runtime.rs:371-382` — `host_get_cookie` returns all seam cookies, expiry-filter only, no origin/path/HttpOnly filter.
- `runtime.rs:383-410` — `host_set_cookie` parse/deletion path.
- `runtime.rs:844-848` — `load_document` sets `seam.0.url` synchronously (write-time origin available).
- `runtime.rs:1791-1808` — networkless runtime cookie tests (fallback-store constraint).
- `dosh-browser-core/src/network.rs:128-146` — `NetworkEngine` is `#[derive(Clone)]`, `cookie_jar: Arc<reqwest::cookie::Jar>`.
- `network.rs:159-170` — both clients built with `.cookie_provider(Arc::clone(&cookie_jar))` (single swap choke point).
- `dosh-browser-core/src/shell.rs:668-670` — idempotency cache `clear()` at 256 entries.
- `shell.rs:1507-1527` — history traverse restores a stored snapshot without touching the resident runtime or `document_epoch` (stale-runtime interaction; harmless once the store carries origin — stated in H1 reasoning).
- `webresearch/shell.py:378-388` — `_live_cookie_map` name→value collapse.
- `shell.py:391-406` — `_restore_cookie_map` → `client.cookies.set(name, value)` (httpx default `domain=""`).
- `shell.py:822-828` — checkpoint serializes `[{name,value}]`; `843-852` restore via `_restore_cookie_map`; `860`, `931` — state snapshot/restore share the shape.
- `webresearch/session.py:637-643` — `new_tab` id collision destroys live tabs (`len+1` auto-id + dict overwrite).
- `webresearch/engine/partition.py:1-200` — double-keyed `(top_site, frame_origin)` model; host-keyed `_registrable` no-PSL disclosure; `request_cookies` partition isolation.
- **Venv (`.venv`, Python 3.14.7, httpx 0.28.1)** — empirical: `httpx.Cookies.set` builds `domain='' domain_specified=False path='/' secure=False expires=None`; restored cookie replays to `evil.example`, `good.example`, `anything.test`; `DefaultCookiePolicy.domain_return_ok` source shows `dotdomain = domain` falsy-branch and `endswith` check with **no empty-domain guard**; `path_return_ok` implements §5.1.4 semantics; full-record domain cookie (`domain_specified=True`) scopes correctly (`good.example`/`sub.good.example` yes, `evil.example` no).
- `Cargo.toml:12` + `Cargo.lock` — reqwest 0.12.28 with `cookies` feature (`CookieStore` trait + `cookie_provider` available for H1's swap).

**Open questions for S2 (honest gaps):** (1) does the SQLite response cache replay re-fire `set_cookies` (an out-of-layer resurrection vector)? — unverified; (2) `fork()` shell call sites and whether any flow relies on jar aliasing — unverified; (3) Loom/skill consumers of cookie evidence beyond `shell.py` — grep found none, not exhaustively proven.
