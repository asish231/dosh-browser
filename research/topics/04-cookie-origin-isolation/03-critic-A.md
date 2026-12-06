# Critique A — 04-cookie-origin-isolation (v1)

S3 CRITIQUE, ADVERSARIAL. I attacked the research's proof quality on the six assigned axes. Every attack below was checked against the repo, the vendored crate sources, or my own probes (the failing test re-run; four fresh venv probes against the repo's own `profile.py` module). Attacks are numbered; each names the claim under attack, the attack, the evidence, and a severity.

---

## Attacks

### Attack 1 — C2 injection exhibit: the interleaving VERIFIES, but the research under-sells it (read leak needs no drain at all); and the restore lanes carry the same injection class today, undrawn

**Claim under attack** (02-research M5/C2): "Navigate A (`a.example`, server sets host-only `sid=a`; the drain at A syncs S[sid]="a"), then navigate B (`b.example`, server sets host-only `sid=b`). The goto drain at B (session.rs:676) runs D₁ first: S still holds A's residue `sid=a` … re-added via `add_cookie_str("sid=a", &b_url)` → host-only upsert at b.example → **B's own `sid=b` record is overwritten with A's value "a"**."

**Attack.** I reconstructed the exact step sequence to break the ordering — the exhibit requires B's own `sid=b` to be in the jar *before* the drain's re-add (otherwise the re-add is harmless). The interleaving holds, and is actually worse than stated:

1. `goto` (session.rs:633) awaits `network.fetch` (session.rs:641) — **inside** the fetch, B's response passes reqwest's `CookieService`, whose response path calls `set_cookies` with the request URL (reqwest-0.12.28/src/cookie.rs:166-172) → jar record `(HostOnly(b.example), "/", sid)="b"` is created *before* `process_fetch_result` is entered.
2. `process_fetch_result` (session.rs:650) → `get_or_create_runtime(&result.final_url)` (session.rs:669 region) — the tab's runtime is reused and only `seam.0.url` is refreshed; cookie state is never cleared (session.rs:297-313, read this pass).
3. **`rt.run_scripts` executes B's inline scripts BEFORE the drain** (session.rs:672-674 precedes the drain at 676). `host_get_cookie` (runtime.rs:371-381) reads the seam's name-keyed map filtered only by expiry → B's own `document.cookie` returns A's `sid=a` **with no drain involved at all** — the read leak is pure runtime-reuse, pre-drain.
4. `drain_runtime_telemetry` (session.rs:676): D₁ (seam→HTTP first — verified, the drain's own comment "seam -> HTTP first") rebuilds `"sid=a"` and calls `add_cookie_str(&cookie_str, &url)` with url = current tab URL (session.rs:~464) → `Jar::add_cookie_str` → `store_response_cookies` → `insert` upserts the same key `(HostOnly(b.example), "/", sid)`: **"b" → "a"** (cookie_store.rs:321-335, `entry().insert()` whole-record replacement; last write wins because the drain is the last writer in the sequence).
5. D₂ (session.rs:495-527) reads the poisoned jar back into the seam. Every subsequent request to B carries `sid=a`. Injection confirmed.

**Reachability via name-keyed seam** (the brief's question): yes — the seam maps are `Mutex<HashMap<String,_>>` keyed by name only (runtime.rs:76-84, read this pass: `cookies`/`cookie_attrs`/`cookie_expiry`/`cookie_tombstones`). A's residue and B's own cookie are the *same seam record*; there is no origin field to distinguish them and nothing clears the record on navigation. The overwrite is reachable exactly because the residue survives as a bare name.

**The completeness gap**: the same injection class is reachable through the persistence lanes today. Checkpoint restore (shell.rs:1191-1198) and state restore (shell.rs:1367-1377) wholesale-replace the seam's cookie map with origin-less name→value pairs (`*jar = serde_json::from_str(c)`); the *next* drain's D₁ then re-adds every restored pair at the **current** tab URL. A checkpoint saved at A, restored while on B, injects A's cookies at B through the identical mechanism. The research flags those sites as compile-breaking migrations (blast-radius rows 7/8) but never draws this live instance.

**Severity: MINOR** (the exhibit itself survives my attack — see What survives; the attack is on completeness: pre-drain read leak + restore-lane instance unstated).

---

### Attack 2 — H1's two-projection design: the projections do NOT re-introduce injection, but the fix's WRITE path is under-specified in two RFC-critical rules — one of which is a REGRESSION VECTOR against today's code

**Claim under attack** (01-proposal H1: "Writers (only two, both carry context synchronously): server `set_cookies` … and JS `host_set_cookie` via the seam, anchored to `seam.0.url`"; 02-research H1 verdict PROVEN with no write-path caveats).

**Attack on the merge question first (the brief's exact question).** The projections are pure reads: `wire(u,t)` and `js(u,t)` never write. For a request to origin O they do not "merge" per-origin records at all — they emit **every** matching record, ordered longest-path-first then earliest-`created_at`-first (§5.4, proposal's wire formula). "What wins on conflict" for same-name records: nothing is dropped; the §5.4 position decides which value the server sees first. No write-back exists anywhere. So the two-projection design does **not** re-introduce C2-class injection. That part of H1 is sound.

**But the write path has two undeveloped rules:**

(i) **JS-write domain-match rejection (RFC 6265bis §5.3 steps 5-7) — a regression vector.** Today, `document.cookie = "sid=x; Domain=b.com"` from a page at `a.example` is stored in the seam (host_set_cookie, runtime.rs:383-410 — no validation against the page URL), but the drain's D₁ re-add is **rejected** by cookie_store: `if !cookie.domain.matches(request_url) { return Err(CookieError::DomainMismatch) }` (cookie_store.rs:288-292, read this pass), and `store_response_cookies` swallows the error silently (cookie_store.rs:80-87). So today a foreign-Domain JS write **never reaches the wire**. Under a naive H1 store that accepts a JS write with its *declared* Domain (the record model stores `domain` + `host_only` from the parsed attribute), the record would sit keyed `domain=b.com` and **match b.com requests — any page could plant cookies for any origin**. Injection reborn through the fix's own write path. Neither the proposal nor the research derives the §5.3 rejection requirement for the JS writer; H1's "PROVEN" verdict is conditional on an unstated rule.

(ii) **HttpOnly overwrite protection (§5.6: non-HTTP writes must not overwrite an existing HttpOnly cookie at the same key).** cookie_store's insert *has* this check but keys it on the request URL's **scheme** (`cookie.is_http_only() … && !is_http_scheme(request_url)` → `NonHttpScheme`, cookie_store.rs:298-302) — it never fires for https-anchored writes, i.e. all of them here. Today a JS same-name write clobbers the jar's HttpOnly record via D₁'s bare re-add (see Attack 7); under H1 the JS write goes directly to the store and the store must implement the abort itself. The proposal's `js()` projection excludes `http_only` from *reads* (§5.6 read side ✓) but neither document specifies the *write-side* protection — a session-fixation vector (XSS replaces a server-marked-HttpOnly session cookie).

(iii) Related, verified today-live and never elevated by the research: D₂'s readback `jar.cookies(&url)` **includes HttpOnly cookies** (cookie_store `matches()` keeps `http_only` for http-scheme request URLs — cookie_store.rs:229-237, `(false, false) => cookies.collect()`), D₂ stuffs them into the seam, and `host_get_cookie` has no `http_only` filter (runtime.rs:371-381) → **any server-marked-HttpOnly cookie value is readable via `document.cookie` today**. The research cites the missing filter in passing (H1 verification bullet) but never draws the consequence.

**Severity: MAJOR** (the fix's spec omits two write-path rules; naive implementation of H1 as written regresses the foreign-Domain vector and preserves the HttpOnly-fixation vector).

---

### Attack 3 — `current_cookies`: the name-collapse disease survives H1 one level down, with an UNSPECIFIED conflict rule, at a consumer that reads VALUES (login verdicts)

**Claim under attack** (02-research blast-radius row 5): "session.rs:552-561 … Becomes js-projection for current tab URL — **shape preserved** (`HashMap<String,String>`), so every downstream consumer keeps compiling."

**Attack.** The brief's N1 question: two cookies, same name, different path/domain, ONE origin — the classic session+tracking pattern (`sid` at `/`, `sid` at `/account`; H1's store keeps them as distinct keys `(partition, domain, path, name)` — good, the key model survives N1). The wire projection serializes both, §5.4 path-length sort first — the proposal's formula specifies it, so **yes, the design implements the origin's path-length sort for the Cookie header**. But the js-projection has TWO consumers with different shapes: the `document.cookie` *string* (fine — §5.6 serialization) and `current_cookies`, which must collapse the matching set into a **name-keyed HashMap**. Which same-name record's value survives the collapse is specified NOWHERE — proposal or research. If the projection iterates §5.4 order and inserts sequentially, last-insert wins → the *shortest-path / newest* record survives — the **opposite** of §5.4's first-position semantics.

This is not cosmetic: downstream consumers read values. `login.rs:457-461`: `if let Some(val) = cookies.get(name) { if !val.is_empty() { cookie_hint = true; …` — the logged-in/OTP verdict depends on **which** record survives when two same-name records differ in value emptiness. `state.diff` (shell.rs:1288-1301) diffs at name level → spurious diffs. `datadome.rs:363` is presence-only (safe). The research verified the shape "keeps compiling" but never derived the collapse rule — the exact name-collapse disease the topic set out to kill, surviving inside the fix, at a security-relevant consumer. The proposal's "document.cookie semantics conform to RFC 6265bis §5.6" claim is false for this view whenever two same-name records match the current URL.

**Severity: MAJOR** (spec hole in the fix; cheap to close — specify "first in §5.4 order wins" or return the §5.6 string and let shell code parse it).

---

### Attack 4 — N1's arithmetic is UNSOUND as written: the "last pair" that wins is HashMap-random, not the deterministic "x=2" the research derives

**Claim under attack** (02-research M5/N1): "`jar.cookies(&url)` returns both pairs ("x=1; x=2" — order per cookie_store's map iteration, cookie_store.rs:211-237); D₂ collapses to S[x] = "2" (last insert wins) … **The host-only record `x=1` is permanently destroyed**."

**Attack.** I read the cited source. cookie_store 0.22.1's maps are **HashMap, not BTreeMap**: cookie_store.rs:15-21 — `#[cfg(not(feature = "preserve_order"))] type Map<K,V> = HashMap<K,V>;` and `matches()`/`get_request_values` iterate `self.cookies.iter()` (cookie_store.rs:211-237) over that HashMap. `preserve_order` (the indexmap feature) is **not enabled anywhere in the dependency graph**: reqwest's dependency on cookie_store enables no features (reqwest Cargo.toml:244-246), dosh-browser-core enables only reqwest's `cookies` (dosh-browser-core/Cargo.toml:12), and cookie_store's resolved dependencies in Cargo.lock contain **no `indexmap`** (checked). Rust's `HashMap` iterates in per-process randomized order (`RandomState`). Therefore: whether `x=2` or `x=1` is the *last* header pair — and hence which value wins D₂'s `map.insert(n, v)` (session.rs:527) and which jar record D₁'s bare re-add later overwrites — **is a coin flip per process**. In the "x=1"-last ordering, S[x]="1", D₁'s bare re-add of "x=1" upserts the host-only record onto itself (no-op), the Suffix record keeps "2", and **no destruction occurs** — the exhibit's deterministic conclusion is false in half of all processes.

Consequences: (a) a hermetic test asserting the specific N1 destruction would flake ~50% across runs — H5's test design inherits this; (b) the research states a behavior of a vendored source it explicitly cites and misreads it; (c) paradoxically the **thesis survives and strengthens**: the merged state is a function of the process hash *seed*, not merely of event order — non-confluence is even worse than derived — but the exhibit as written is not the proof it claims to be. The honest fix for the writeup: state the order is unspecified/random, and define N1's observable as "the surviving value and destroyed record vary per process", which is itself the strongest possible statement of the drain's brokenness.

**Severity: MAJOR** (a false deterministic claim about cited code, in a load-bearing proof; the conclusion survives only after restatement).

---

### Attack 5 — C8's "BTreeMap lexicographic" is factually wrong: today's wire order is per-process RANDOM, which changes the disclosed §5.4 delta

**Claim under attack** (02-research C8): "cookie_store's request values iterate `BTreeMap`s keyed (domain, path, name) (cookie_store.rs:211-237) — **lexicographic**, not RFC 6265 §5.4."

**Attack.** Same evidence as Attack 4: they are HashMaps; iteration order is unspecified and randomized per process, not lexicographic. The §5.4 conclusion survives (H1's §5.4 ordering IS a wire-visible behavior change that must be disclosed and pinned), but the real delta is bigger than described: today the *same jar* emits different Cookie-header orderings in different processes — nondeterministic wire behavior, which H1's ordering rule also fixes as a side effect. The research's characterization of today's behavior must be corrected before the disclosure is honest.

**Severity: MINOR** (conclusion survives; the description of the baseline is wrong).

---

### Attack 6 — PSL fix boundary: the fix set delivers NO net to Python and a deferred net to Rust; the repo's own data-list precedent (trackers.py) contradicts the "cannot embed" position the research inherits; and the dependency tree already contains the PSL machinery the research says is absent

**Claim under attack** (02-research C6: "partitioning is currently the ONLY containment in either lane"; H4 PROVEN-weakened; and the uncritically inherited partition.py:26 position "an honest engine cannot embed the Public Suffix List").

**Attack, three prongs:**

(a) **The net is not delivered by this fix set.** Rust: the research's own amendment says the trait is partition-blind and frame routing is "M by itself"; the proposal's rejection candidate says "if time-boxed, ship H1 with the field present and routing deferred." With routing deferred, containment rests solely on the top-level partition derived from the request URL — which does contain the top-level cross-site case, but the research never states this reduced guarantee; it presents H4's containment as proven while its own amendment undermines delivery. Python: H3 fixes serialization; the live request path stays the **unpartitioned** httpx jar (research Discovery 3: `PartitionedCookieJar` is dead code; wiring is "its own topic"). So after H1+H3+H4-as-scoped, the Python lane has **zero** defense against the C6-verified live `Domain=com` replay, and the Rust lane's defense is deferred. C6's closing line is still true after the fix — which is the problem.

(b) **The repo precedent contradicts "cannot embed."** `trackers.py:17-43` ships `_TWO_LEVEL_SUFFIXES`, commented verbatim: *"Multi-level public suffixes (subset of the Public Suffix List) so registrable-domain computation is correct for common cases"* — consumed by `registrable_domain()` (trackers.py:44-56) — and it additionally merges **remote** lists (`_merge_remote_list`, trackers.py:141+). `partition.py:26` asserts the opposite ("an honest engine cannot embed the Public Suffix List"). The repo holds both positions simultaneously; the research cites neither and inherits partition.py's without confronting trackers.py. A PSL-subset data list is therefore *already precedent-set* in this codebase — the no-Chromium rule bans engine code, not data files, and trackers.py is the proof.

(c) **Minimal safe rule without full PSL — derivation.** Let D be a canonicalized `Domain` attribute, H the response host. Danger ⟺ D is a public suffix or shorter than H's registrable domain. Without the PSL, "D is not a public suffix" is **undecidable for multi-label D** (syntactically, `co.uk` and `example.com` are indistinguishable: both are two-label suffixes of a host). Hence every list-free acceptance rule is either (1) **unsafe** for multi-label suffixes (accept D iff it contains a dot → `Domain=co.uk` replays to every `*.co.uk` host), (2) **site-breaking** (accept D iff it strips ≤1 label from H → rejects `www.example.com` setting `Domain=example.com`, the most common legitimate pattern), or (3) **list-backed**. Since (1) and (2) are unacceptable, the minimal honest v1 rule *requires a list*, and the minimal list is exactly the trackers.py shape: **reject `Domain=D` iff (i) D has no embedded dot (kills `Domain=com`, the C6 exhibit), OR (ii) D ∈ the multi-level suffix subset (kills `Domain=co.uk` for the common cases).** Residue: exotic multi-label suffixes outside the subset — disclosed, and contained by partitioning when H4's routing lands. Anything weaker is a disclosed live vulnerability; anything stronger breaks real sites.

Additionally, missed feasibility facts: cookie_store's `public_suffix` feature is **on by default** (cookie_store Cargo.toml `[features] default = ["public_suffix", …]`; Cargo.lock resolves `publicsuffix-2.3.0` into the tree), and `CookieStore::with_suffix_list` is compiled and available — but **reqwest's `Jar` structurally cannot take a suffix list** (its inner `CookieStore` is private; no public setter — reqwest cookie.rs:31, zero passthrough), so today's lane cannot wire PSL rejection at all, and **H1's provider swap is precisely the step that makes PSL rejection possible**. The `publicsuffix` crate does not bundle the data (`LIST_URL` → publicsuffix.org; `List::from_str` needs the file), so a full-PSL route means shipping one data file — the trackers.py precedent question again. The research verified "reqwest never calls `with_suffix_list`" but missed both the structural block and the already-compiled capability.

**Severity: MAJOR** (residual exposure understated; a precedent-backed, derivable defense is available and uncited; the fix set's own delivery of the net is not stated honestly).

---

### Attack 7 — C1 verifies exactly, the minimal pre-H1 fix WORKS — but the drain's string-construction disease is bigger than C1: the INVERSE disease (attributes silently DROPPED for server-set cookies) fabricates path-divergent duplicates and destroys Secure/HttpOnly, and the research never enumerates it

**Claim under attack** (02-research C1: root cause = un-stripped Max-Age in the deletion string; "A minimal pre-H1 fix exists (use `strip_expiry_attrs` or `deletion_string()` …)").

**Verification of C1 — confirmed end-to-end.** The deletion construction is exactly `format!("{n}=; Max-Age=0; {attrs}")` (session.rs:~483-486, read this pass), with attrs = `attrs_string()` = "Max-Age=3600" for the test's cookie (parse_set_cookie pushes every segment — session.rs:2247-2249; attrs_string preserves all — session.rs:2304-2317) → `"short=; Max-Age=0; Max-Age=3600"`. cookie-0.18.2 assigns `max_age` per segment, last-wins (parse.rs:170-184, read this pass) → a live cookie; cookie_store upserts the same key (cookie_store.rs:321-335); the **same-pass** D₂ readback (session.rs:495-527) re-imports `short=` into the seam → `current_cookies()` contains "short" → I re-ran the test myself: **FAILED at session.rs:2687** (`assert!(!session.current_cookies().contains_key("short"))`), independently confirming the research's red claim.

**The minimal fix works — verified against the vendored insert semantics.** `deletion_string()` produces `"short=; Max-Age=0"` (preserves only Path/Domain — session.rs:2335-2343); cookie_store's insert then takes the expired branch: `else if cookie.is_expired() { old_cookie.expire(); return Ok(StoreAction::ExpiredExisting); }` (cookie_store.rs:308-311), and `matches()` filters `!c.is_expired()` (cookie_store.rs:225-226) → the jar readback excludes `short` → D₂ does not re-import → both assertions (2687, 2689-2690) pass. The minimal pre-H1 fix is therefore sound, and `host_set_cookie`'s deletion push already uses `deletion_string()` (runtime.rs:434) — the drain is the odd one out.

**Enumeration of the drain's `add_cookie_str` constructions** (the brief's question — Expires? SameSite? Secure leaking?):

| # | Site | Construction | Disease |
|---|---|---|---|
| 1 | Live re-add, session.rs:~455-464 | `{n}={v}` + `"; {attrs}"` (+ absolute `Expires` after `strip_expiry_attrs` when an expiry entry exists) | Expiry attrs stripped correctly (strip matches `max-age`/`expires` case-insensitively — session.rs:2364-2383); **but the INVERSE disease below** |
| 2 | Expired-deletion push, session.rs:~482-487 | `{n}=; Max-Age=0; {attrs}` — UN-stripped | **C1** — also flips on a stale `Expires=<future>` attr (same disease, second attribute; Secure/SameSite/Path/Domain in the deletion are harmless or intentional) |
| 3 | Tombstone reconcile, session.rs:~519 | bare `{n}=; Max-Age=0` | no attribute disease (deletes only the bare host record at the current URL — C7 territory) |

**The missed disease is the inverse of C1, on construction #1.** D₂ stores ONLY `(name, value)` for server-set cookies (session.rs:495-527 — `cookie_attrs` is never written), so for every server-set cookie the seam has **no attrs** → D₁'s re-add is BARE `{n}={v}` at the current URL. Consequences, all today-live and none drawn by the research: (a) cookie_store recomputes the **default-path from the current URL** (cookie crate §5.1.4), so a server cookie set with `Path=/account` gains a fabricated **twin record** at the URL-derived path — the cookie is replayed on paths the server never scoped; (b) when the recomputed path coincides, the upsert **replaces the whole record with `secure=false, http_only=false`** (entry().insert()) — the drain itself strips Secure and HttpOnly from server cookies on every navigation; (c) stale seam attrs **cross-contaminate**: a name first set by JS (`Path=/js`) then re-set by the server keeps `attrs="Path=/js"`, so D₁ re-adds the *server's* value under the *JS's* path — a third fabricated record. These make the minimal pre-H1 fix strictly smaller than the disease (it fixes only the resurrection) — which materially strengthens H1's store-swap case but exposes an enumeration gap in the research's own "every consumer enumerated" claim.

**Severity: MAJOR** (proof-enumeration gap on the same code path the research diagnosed; the minimal-fix boundary is drawn too generously).

---

### Attack 8 — profile.py convergence is UNSAFE: profile.py's restore over-scopes every host_only cookie to all subdomains — verified empirically against the repo's own module; the research validated the mechanism only for the case real session cookies almost never are

**Claim under attack** (02-research H3 row 10 + Discovery 2): "profile.py … **ALREADY** full-record … `apply_to_client` constructs `http.cookiejar.Cookie` with full attributes + `jar.set_cookie` (profile.py:294-345) … **H3 should converge shell.py/loom.py onto profile.py's record format/helpers** rather than inventing a second schema."

**Attack.** The research's H3 empirical validation (its venv experiment 4) constructed a record with `domain_specified=True` — a **Domain-attribute cookie**. It never tested `host_only=True` restore, which is the shape of `Set-Cookie: sid=x` with no Domain attribute — the dominant real-world session cookie. I ran four probes against the repo's own `profile.py` in the repo venv (`/Users/asishsharma/dosh-browser/.venv`, Python 3.14.7, httpx 0.28.1):

- **Probe B (the convergence target's normal path):** save a host_only record `{domain: "good.example", host_only: true}` → `load_cookies()` → `apply_to_client()` → jar contains `Cookie(domain="good.example", domain_specified=False)` (profile.py:309-327: `domain_specified = bool(domain) and not host_only`) → **replays `sid=S` to BOTH `good.example` AND `sub.good.example`**. A pure-jar probe (Probe A) confirms the same: `DefaultCookiePolicy.domain_return_ok("good.example", req(sub.good.example)) == True` — the default policy does a liberal suffix test with **no `domain_specified` check** (`DomainStrictNonDomain` is off by default). RFC 6265 §5.3: a cookie with no Domain attribute (host-only-flag=true) must be returned to the **exact host only**. So profile.py's restore converts every host-only cookie into a subdomain-matching cookie — and `apply_to_client` runs at every session startup (session.py:263-265). Converging shell.py/loom.py onto these helpers, as Discovery 2 recommends, **propagates the over-scope into every checkpoint/restore path**.
- **Probe P2/P4 (the research's C4 edge — confirmed):** `{domain: "", host_only: true}` (the shape the buggy shell restore produces) survives `save_cookies` → `load_cookies` → `apply_to_client` and **replays to all four probe hosts** (good.example, sub.good.example, evil.example, anything.test); the full roundtrip from an httpx empty-domain cookie reproduces it end-to-end. The research's C4 is real exactly as stated.
- **Probe P3 (the exception fallback — new):** a record with an unparseable `expires` takes the fallback (profile.py:340-342, `client.cookies.set(name, value, domain=domain.lstrip(".") or None, path=path)`) — for a host-only record this passes a NON-empty domain, which httpx sets with `domain_specified=True` → the record restores as a **Domain cookie** (replays to subdomains) **and loses host_only/secure/http_only** silently. The fallback is a second, independent over-scoping path the research does not mention.

**Also worth noting (discovery-grade context):** the same liberal-policy looseness applies to the *live* httpx jar — host-only cookies received from real servers also replay to subdomains in the Python lane's live traffic. That is a lane-wide §5.3 conformance hole adjacent to, but distinct from, the wildcard bug; the parent may want it promoted. It does not excuse the convergence recommendation: H3's fix list must add a host-only send-side guard (custom `CookiePolicy` with `DomainStrictNonDomain`, or a match-time host_only check) at `apply_to_client` AND the converged shell/loom restore — otherwise the "structurally impossible" wildcard fix ships with a scope violation of the same disease class at lower intensity.

**Severity: MAJOR** (the recommended convergence target is empirically buggy in the dominant case; the research's H3 "PROVEN" rests on an incomplete empirical test of exactly the mechanism it wants to standardize on).

---

### Attack 9 — C5 (cache-replay non-vector) verifies; the persistence lanes are raw-map writes (no Set-Cookie replay anywhere) — but the restore-lane injection instance is undrawn and the Rust checkpoint schema decision is unowned

**Claim under attack** (02-research C5: cache hits bypass the cookie hook; "no code path feeds cached headers back into the jar"; C3: `tab.headers` has zero readers).

**Verification — C5 survives.** network.rs:383-417: a fresh cache hit `return`s a `FetchResult` built directly from `entry.resp_headers` **before any reqwest call** — `set_cookies` cannot fire. cache.rs:161-184 stores all response headers lowercased (set-cookie included; only `no-store` rejects), and my writer grep (all `add_cookie_str`/`set_cookies` consumers: runtime.rs:434, session.rs:~464/488/519, network.rs:210 ← session.rs:570 ← attestation.rs:572-589, sdk.rs:588 test) confirms **nothing** feeds cached headers into the jar. Cached headers flow only into `FetchResult.headers` → `Page` (session.rs:743) / `tab.push` (session.rs:752). C5's structure holds; the research's "pin it with a test" caution is right.

**tab.headers zero readers — verified, with one latent hazard.** Writes: shell.rs:1177, 1358 (restore stuffing) + session.rs:94/752 (push). Reads: none — my greps found no `.headers` read on any `Tab` receiver anywhere in the crate; the `tabs` command emits only id/url/active (shell.rs:1436-1447). **Hazard the research missed:** `Tab` derives `Serialize` (session.rs:46) — the first future "dump tab" command serializes the cookie map stuffed into `headers` into command output. Deleting the restore writes (C3's fix) is even more warranted than stated.

**The persistence lanes (the brief's question — do snapshot/checkpoint restore replay Set-Cookie through the store or raw headers?):** neither. Checkpoint restore (shell.rs:1174-1198) and state restore (1356-1377) parse the cookies JSON into name→value HashMaps and (a) stuff `tab.headers`, (b) **wholesale-replace the seam's cookies map** (`*jar = serde_json::from_str(c)`) — no Set-Cookie strings, no `add_cookie_str`, no wire-jar write. So no attribute-disease in the restore lane — but the restored records are origin-less, and the next drain re-adds them all at the current URL (Attack 1's restore-lane injection). Finally, the schema decision is unowned: the research says the Rust save sites "should adopt H3's full-record JSON schema" — a "should" attached to no hypothesis. Legacy checkpoints have no origin stored, so restore faces the same never-stored-information problem the proposal itself used to kill the read-side-filter class of fixes (01-proposal Internal reasoning: "no read-side filter can recover information that was never stored"). Either the fix owns the schema migration (full records forward, skip-with-disclosure for legacy pairs) or it re-scopes legacy cookies — the exact disease, one layer up.

**Severity: MINOR** (mechanisms verified; the attack is completeness: restore-lane instance undrawn, schema decision unowned, Serialize hazard noted).

---

## What survives

Attacks I attempted that FAILED to break the research's claims — stated explicitly:

1. **C2's interleaving.** I tried to break the ordering (does B's response really land before the drain's re-add? Is the drain's write really last?). It does and it is: `network.fetch` (session.rs:641) completes the response (reqwest `set_cookies`, cookie.rs:166-172) *before* `process_fetch_result` → `run_scripts` → drain (676); D₁'s upsert is the final write and wins. The read leak is even pre-drain (runtime reuse alone). Could not break the exhibit — only sharpen it.
2. **C1's root-cause chain and the minimal fix.** The exact string (`short=; Max-Age=0; Max-Age=3600`), cookie-0.18.2's last-wins duplicate parsing (parse.rs:170-184), cookie_store's upsert-then-readback poison, and the test's RED state — I re-ran `cargo test --lib test_expired_cookie_removed_not_resurrected` myself: **FAILED at session.rs:2687**. The minimal fix passes by vendored-source trace (insert expires the existing record at cookie_store.rs:308-311; `matches` filters expired at :225-226). Could not break it.
3. **C5's cache-replay non-vector.** Early return verified at network.rs:383-417; exhaustive writer grep found no cached-header→jar path. Could not break it.
4. **`tab.headers` zero readers.** Verified by grep across the crate; no read of the field exists. (The `Serialize` derive on `Tab` is a latent hazard, not a live reader.)
5. **The wildcard monoid proof (M3) and C4.** The derivation is sound and the empty-domain replay is empirically real — I reproduced the full roundtrip (httpx empty-domain → profile save → profile apply → replay to evil.example and every other host) with the repo's own module. Could not break it.
6. **The reqwest trait shape and the skip-if-present hook.** The trait is exactly `{set_cookies, cookies}` (reqwest cookie.rs:9-15); the request path attaches the store's header **only when no Cookie header is present** (cookie.rs:242-245) — H4's pre-attach design premise is real.
7. **H2's fork aliasing.** `NetworkEngine` is `#[derive(Clone)]` with `cookie_jar: Arc<reqwest::cookie::Jar>` (network.rs:132-135), both clients built with `.cookie_provider(Arc::clone(&cookie_jar))` (network.rs:159-170), `fork()` does `forked_session.network = self.network.clone()` (session.rs:1448) — the Arc shares the jar. Deep-copy is the only divergence fix.
8. **H1's key model against N1.** Under `(partition, domain, path, name)` keying, same-name different-path/domain records survive as distinct keys, and the wire projection's §5.4 longest-path-first sort IS specified in the proposal's formula — so the classic session+tracking pattern is handled browser-correctly on the wire. My attacks hit the write-path rules (Attack 2) and the `current_cookies` collapse (Attack 3), not the key model.

## Scoring inputs

| Dimension | Score | Justification |
|---|---|---|
| Evidence | 6 | Mostly reproducible (I re-ran the red test and re-probed the venv), but three defects: a false deterministic claim about cited vendored code (N1 order, Attack 4), a mischaracterized baseline (C8's BTreeMap, Attack 5), and an empirical validation of the convergence target that skipped the dominant record shape (Attack 8). |
| Feasibility | 7 | The swap mechanics are solidly verified (trait shape, single choke point, Arc-erasure caveat), but the unowned schema decisions (Rust checkpoint format, legacy restore origin — Attack 9) and the two unspecified write-path rules (Attack 2) add real implementation risk inside H1's stated effort. |
| Impact | 9 | The injection/mismerge/root-cause triad is exactly Tier-0 and my Attacks 1/7 *strengthen* the case for the store swap by adding today-live diseases (HttpOnly read leak, path-divergent duplicates, flag destruction) the fix removes. |
| Novelty/Honesty | 7 | Single-store deletion is the right architecture and honestly argued, but a hash-seed-dependent merge presented as a deterministic proof and a convergence recommendation built on an untested case fall short of this program's own honesty bar. |
| Risk-fit | 6 | The fix as specified leaves a regression vector (naive JS-write domain acceptance is worse than today's DomainMismatch rejection), an unspecified security-relevant collapse (login verdicts), and delivers no PSL net to Python — all addressable, none addressed. |

Average: 7.0 → REVISE.

## Verification trail

All checks this pass (read-only except this file; every file:line read, every command run):

**Repo Rust core** (`dosh-browser-core/src/`):
- runtime.rs:66-101 (InnerSeam: 4 name-keyed cookie maps + ws_ledger disclosure), 371-381 (host_get_cookie — expiry filter only, no HttpOnly), 383-444 (host_set_cookie + deletion push at 434 via `deletion_string`), 844-848 (load_document sets `seam.0.url` synchronously).
- session.rs:7 (`use reqwest::cookie::CookieStore`), 47-103 (Tab struct, `Serialize` derive at 46, push writes `self.headers`), 297-313 (get_or_create_runtime reuse — no cookie clear), 362-394 + 395-530 (drain — full read: pivot `current_tab().url`, D₁ live re-add + absolute-Expires strip, expired-deletion `{n}=; Max-Age=0; {attrs}`, D₂ `map.insert(n,v)` readback, tombstone reconcile), 548-620 (current_cookies; set_cookie dual-write), 633-646 (goto → fetch → process_fetch_result ordering), 650-676 (run_scripts BEFORE drain), 1442-1455 (fork), 2222-2352 (parse_set_cookie, expiry_epoch, attrs_string, to_cookie_string, deletion_string), 2364-2383 (strip_expiry_attrs — strips max-age AND expires), 2655-2692 (failing test; assertion at 2687).
- shell.rs:1143-1215 (checkpoint save: `to_string(&session.current_cookies())`; restore: `tab.headers = hdr` at 1177, `*jar = from_str(c)` at 1191-1198), 1345-1390 (state restore: same at 1358/1367-1377), 1436-1447 (tabs command — id/url/active only), 1505-1527 (history traverse — no cookie writes; traverse restores snapshots only), drain sites 887/935/1567/1784/1801/1862 (+2700/2708 tests).
- network.rs:128-146 (`#[derive(Clone)]`, `cookie_jar: Arc<reqwest::cookie::Jar>`), 155-172 (both clients `.cookie_provider(Arc::clone(&cookie_jar))`), 205-215 (`set_cookie` → add_cookie_str), 380-445 (cache-hit early `return Ok(FetchResult{...entry.resp_headers...})`).
- attestation.rs:555-600 (resume_handshake: hardcoded `https://example.com/` fallback, `cookies_map` name→value ingest via session.set_cookie).
- login.rs:412-467 (verify_logged_in — reads cookie VALUES: `cookies.get(name)` + `!val.is_empty()`).
- cache.rs:26-28/52/105-229 (headers stored lowercased wholesale; only `no-store` rejects).
- Greps: `tab.headers|t.headers` (3 writes, 0 reads), `add_cookie_str|set_cookies|cookie_jar` (complete writer list), `drain_runtime_telemetry` (13 production sites confirmed), `to_string(&tab…)` (Tab never serialized whole), `preserve_order` (absent from all Cargo.tomls).
- **Test run:** `cargo test --lib test_expired_cookie_removed_not_resurrected` → **FAILED at session.rs:2687** (independently reproduced).

**Vendored crates** (`~/.cargo/registry/src/index.crates.io-…/`):
- reqwest-0.12.28/src/cookie.rs:9-15 (trait = exactly two methods), 31 (`Jar(RwLock<cookie_store::CookieStore>)` — no public suffix-list setter), 121-165 (`add_cookie_str` → `store_response_cookies`), 166-181 (`set_cookies`/`cookies`), 235-250 (CookieService: skip-if-present `req.headers().get(COOKIE).is_none()`), util.rs:81-90 (add_cookie_header).
- cookie_store-0.22.1: Cargo.toml `[features]` (`public_suffix` in default; `preserve_order` optional), cookie_store.rs:15-21 (**`Map = HashMap`** without preserve_order), 60-99 (`store_response_cookies` swallows insert errors), 208-237 (`matches`: HashMap iteration; keeps http_only for http-scheme URLs), 249-296 (`with_suffix_list` exists), 298-335 (insert: NonHttpScheme scheme-keyed HttpOnly check; DomainMismatch; **expired → `old_cookie.expire()`**; whole-record upsert), Cargo.lock (cookie_store deps: no `indexmap`; `publicsuffix-2.3.0` present).
- cookie-0.18.2/src/parse.rs:155-200 (per-segment assignment — duplicate `max-age` last-wins).
- publicsuffix-2.3.0/src/lib.rs:29 (`LIST_URL` → publicsuffix.org; data not bundled).

**Python lane** (`webresearch/`):
- profile.py:46-77 (`_cookie_to_dict`: `host_only = not domain_specified`), 84-105 (Profile init), 148-213 (load_cookies), 215-280 (save_cookies — full-record SQLite+JSON), 294-345 (apply_to_client: `domain_specified = bool(domain) and not host_only`; direct Cookie construction; fallback `client.cookies.set(..., domain=domain.lstrip(".") or None)`).
- shell.py:378-408 (`_live_cookie_map` name→value; `_restore_cookie_map` → `client.cookies.set(name, value)` empty-domain), 821-829 (checkpoint `[{name,value}]`).
- loom.py:258-281 (`_checkpoint_and_close_locked` — same name→value shape).
- fetch.py:305-312, 650-658 (`client.cookies.set(key, value)` empty-domain copies in the live fetch path).
- session.py:263-265 (apply_to_client at startup — live restore path), 637-643 (new_tab collision).
- engine/partition.py:24-28 (`_registrable` host-keyed; docstring "an honest engine cannot embed the Public Suffix List"), 163-190 (`request_cookies`).
- engine/trackers.py:17-43 (`_TWO_LEVEL_SUFFIXES` — embedded PSL subset, verbatim comment "subset of the Public Suffix List"), 44-56 (`registrable_domain`), 58+ (`SEED_ENTITIES`), 141+ (`_merge_remote_list` — remote list merge precedent).

**Venv probes** (`/Users/asishsharma/dosh-browser/.venv`, Python 3.14.7, httpx 0.28.1; scripts in /tmp, profiles in /tmp/wr_probe_profiles; repo read-only):
1. Probe A (pure http.cookiejar): `Cookie(domain="good.example", domain_specified=False)` → **sent to good.example AND sub.good.example**, not evil.example; `domain_return_ok("good.example", req(sub.good.example)) == True`.
2. Probe B (profile.py end-to-end, host_only record): save → load → `apply_to_client` → jar stores `domain_specified=False` → **replays to good.example AND sub.good.example** (subdomain over-scope — Attack 8).
3. Probe P2 (C4, empty domain): `{domain:"", host_only:true}` → apply → **wildcard to all 4 probe hosts** (research's C4 confirmed).
4. Probe P3 (fallback, unparseable expires): host_only record takes the exception fallback → restores as a domain cookie → **replays to sub.good.example**, attrs lost.
5. Probe P4 (full C4 roundtrip): httpx empty-domain cookie → `save_from_client` → `{domain:"", host_only:true}` → `apply_to_client` → **wildcard to all hosts** (C4 roundtrip confirmed end-to-end).

**Spec basis:** RFC 6265bis §5.1.3/§5.1.4 (proposal's tables — re-derived in 02-research, consistent with cookie_store's cookie_domain.rs:68-83 and cookie_path.rs), §5.3 steps 5-7 (domain-match rejection on receipt — the unstated H1 write-path rule), §5.3 host-only-flag (exact-host return — violated by profile.py restore, Attack 8), §5.4 (Cookie-header ordering — longest path first, then earliest creation), §5.6 (document.cookie serialization order + non-HTTP HttpOnly overwrite protection).

**Open items for S4/reviser, in priority order:** (1) H1's JS-write path must specify §5.3 domain-match rejection and §5.6 HttpOnly overwrite protection — without them the fix regresses the foreign-Domain vector (Attack 2); (2) specify the `current_cookies` same-name collapse rule or change its shape (Attack 3); (3) correct N1/C8 to HashMap-random ordering and restate N1's observable as per-process nondeterminism (Attacks 4-5); (4) add host-only send-side enforcement to H3's fix list at `apply_to_client` AND the converged restore before converging (Attack 8); (5) own the Rust checkpoint schema decision and the legacy-checkpoint restore policy (Attack 9); (6) add the minimal PSL rule (single-label + multi-level-subset rejection, trackers.py precedent) or state the delivered containment honestly per lane (Attack 6); (7) re-run the red suite twice per test to catch the hash-order flake (Attack 4).
