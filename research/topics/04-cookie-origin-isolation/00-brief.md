# Brief 04 — Cookie Origin Isolation (Both Lanes)

## Problem (verified audit evidence)
1. **Rust cross-origin leak:** `session.rs:298-313` — `get_or_create_runtime` keys runtimes by tab and reuses them across navigations; the seam cookie jar is never cleared on navigation. `session.rs:468-488` — the drain re-adds JS cookies via `add_cookie_str(&cookie_str, &url)` with url = the *current* page's URL, re-scoping origin-A cookies to origin B. `runtime.rs:371-382` — `host_get_cookie` returns ALL seam cookies unfiltered. Host-only cookies (no Domain attr — the most common form) from site A become readable and re-scoped on site B. SOP break; session-token exfiltration.
2. **Rust `fork()` shares the parent jar:** `session.rs:1448` — `forked_session.network = self.network.clone()`; `Network` is Clone with `cookie_jar: Arc<reqwest::cookie::Jar>` (`network.rs:135`). The advertised "independent speculative session" mutates the parent's auth state.
3. **Rust idempotency/fencing interactions:** `shell.rs:669-670` (`clear()` at 256), `shell.rs:1511-1527` (traverse bypasses epoch + leaves stale runtime).
4. **Python wildcard replay:** `shell.py:392-406` — `_live_cookie_map` collapses the jar to name→value (domain/path/secure/expiry lost); `_restore_cookie_map` does `client.cookies.set(name, value)` with EMPTY domain → http.cookiejar `endswith("")` matches every host. Same bug in `checkpoint` (`shell.py:822`).
5. **Python `new_tab` collision destroys live tabs** (`session.py:639-643`); restore torn-state (`shell.py:830-855`).
6. The double-keyed partitioning model (S6: `(top_site, frame_origin)` jars) EXISTS in the Python lane (`engine/partition.py`) — the Rust lane must not regress it and should adopt consistent semantics.

## What the research must answer
1. The origin-scoping design for the Rust seam jar: key seam cookie state by origin (or clear on navigation)? Re-add cookies against their ORIGINAL origin URL — what data model does the seam need (cookie records with origin, host-only flag, path, secure, expiry)? Derive the correct `document.cookie` visibility rule per RFC 6265bis (domain-match + path-match arithmetic — work the algorithm) and design the seam record to carry it.
2. `fork()` isolation: deep-copy vs re-scope vs snapshot-on-write — complexity and consistency trade-offs (a fork that diverges then re-merges? no — define divergence semantics honestly).
3. Cookie expiry/resurrection: the failing test `test_expired_cookie_removed_not_resurrected` proves merge-order bugs; derive the correct merge lattice (HTTP jar ↔ seam jar ↔ tombstones) with the tombstone semantics for JS deletions.
4. Python full-record serialization: (name, value, domain, path, secure, expires, host_only, http_only) round-trip through checkpoints/snapshots/Loom; prove the wildcard bug is structurally impossible after the fix (http.cookiejar domain-match derivation).
5. Test plan: hermetic tests that simulate the attack (site A sets `sid=x` host-only; navigate to B; assert B's `document.cookie` excludes it; assert the wire jar sends nothing to B).

## Success looks like
One cookie record format for both lanes, the exact seam-drain algorithm, fork semantics, the tombstone/merge lattice, and the RFC 6265bis domain/path match derivations — implementable as a focused patch to `session.rs`/`runtime.rs`/`shell.py`/`session.py` with a security-test suite.
