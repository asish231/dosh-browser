# Full Audit Report — 2026-11-29

> Complete audit of the dosh-browser repository: both lanes (Rust primary `dosh-browser-core/`, Python companion `webresearch/`), the `minidom.js` engine (14,691 lines), all test suites, docs, and the REST/MCP/daemon security surfaces.
> Method: full-suite runs + live end-to-end smoke tests of both lanes + six parallel deep audits (Rust core, Python lane, engine API inventory, docs/plans, capability parity, interface security). Every claim carries a `file:line` citation or a command result.

## 1. Verdict

The engineering culture is unusually honest (150+ in-code disclosed-limit markers, honest verdicts, hermetic-test discipline), **but the current tree is not what the docs claim**: the Rust suite has **10 failing tests**, the Python suite has **2 failures + a test file that cannot even import**, there is a **critical unauthenticated RCE** in the skillion proc runner, and the primary Rust lane lacks **TLS fingerprint parity, proxy support, file upload, and pixel screenshots** — the four highest-leverage capabilities for real-world agent browsing.

## 2. Test-suite reality (run 2026-11-29)

| Suite | Result |
|---|---|
| `cargo test dosh-browser-core --lib` | **310 passed, 10 FAILED** |
| `cargo test doshgentv8-core --lib` | 51 passed, 0 failed |
| `pytest tests/` | **1,193 passed, 2 failed, 8 skipped, 1 collection error** |

- Collection blocker: `tests/test_platform_upgrades.py:19` — `from webresearch.engine.runtime import Context` (symbol no longer exported). The whole suite aborts without `--continue-on-collection-errors`.
- Rust failures: `attestation` x2 (clearance probe returns `probe_failed`; `v8_sin_1e10` math check fails), `sdk` x3 (SSRF IpFilter blocks `127.0.0.1` loopback mock servers; a static `.css` request compiled as an API endpoint), `session::test_expired_cookie_removed_not_resurrected` (expired cookie still in jar), `skillion` x2 (proc wall-timeout kill writes no `error` verdict; WASM module `value type opcode @+24` compile rejection), `step` x2 (SSRF loopback; click fires but ACD delta reports `mutated_count:0`).
- Python failures: `test_caps_reports_unavailable_capabilities` (honesty-manifest drift in BOTH directions: `canvas pixels` no longer unavailable — it was built; `caret/selection` still listed unavailable — it exists at `minidom.js:12681`, tested at `tests/test_engine_apis.py:625`), and `test_tools_schema_exposes_stealth` (stale `stealth` tool).
- Commands: Rust registry = **86** (asserted at `shell.rs:3437`), Python = **76** (verified import). Doc numbers 33/36/41/45/55/56 are all stale.

## 3. Security issues (fix first)

1. **CRITICAL — unauthenticated RCE via skillion proc runner.** `skillion.rs:1162` spawns `Command::new("sh").arg("-c")`. Without an operator pin (the default), `verify_ed25519_signature_with_pin` returns `valid:true, "integrity_only_self_signed"` for any manifest-embedded key (`skillion.rs:242-247`); empty `origins` skips the origin check (`skillion.rs:881`). Reachable from unauthenticated `POST /v1/invoke` (`server.rs:127`), the attach WS bridge (`server.rs:343`), and MCP `browser_shell` (`mcp.rs:368`).
2. No auth/authz on the Rust REST API or attach bridge (`server.rs:85-92`, binds `127.0.0.1:4747`).
3. Attach WS has no Origin check (`server.rs:227-228`) → cross-site WebSocket hijacking.
4. No session ownership: any caller attaches to any session (`registry.rs:99-124`); `/v1/invoke` uses the shared default session (`server.rs:121`).
5. Python server: auth off by default (`server.py:259`); `--host 0.0.0.0` allowed (`cli.py:21`); tenant isolation bypass via client-controlled `x-tenant-id` (`server.py:268-273`).
6. Cross-origin cookie leak (Rust): per-tab runtime reused across navigations, seam cookie jar never cleared (`session.rs:298-313`), drain re-scopes origin-A cookies to origin B (`session.rs:468-488`).
7. Wildcard cookie replay (Python): `_live_cookie_map` drops domain/path; restore sets cookies with empty domain → sent to every host (`shell.py:392-406`).
8. Local file exfiltration (Python): `upload.file_path` reads any caller path and posts it to a page-controlled form (`server.py:655` → `session.py:1274`); size cap checked after full `read_bytes()`.
9. Secrets at rest, plaintext: Rust checkpoints store the live cookie jar + localStorage (`shell.rs:1146-1150`); Loom journal stores full command arguments (`loom.py:378-382`); `state.snapshot`/`step` serialize the unredacted ledger (`shell.rs:1230`, `telemetry.rs:866`).
10. Unbounded remote DoS: WebCrypto PBKDF2 iterations unclamped (`runtime.rs:255-267`); no rate limits; MCP stdio parse errors get no `-32700` (`bin/dosh.rs:414`).

## 4. Functional bugs (silent-fake-success class)

**Rust:** navigation swallows runtime/script failures and marks the tab loaded (`session.rs:665-682`); history traverse bypasses the `document_epoch` fence and leaves the stale runtime (`shell.rs:1511-1527`); idempotency cache `clear()` at 256 entries wipes all replay protection (`shell.rs:669`); expired cookies resurrect; `fork()` shares the parent cookie jar (`session.rs:1448`); `apply_action` discards eval results for click/type/submit (`runtime.rs:1221-1231`); screenshot/caps export report success when the disk write fails (`shell.rs:1763`); `restore()`/`rewind()` half-commit and lie (`shell.rs:1199`, `session.rs:1429`); poisoned-lock silent divergence (`session.rs:363-404`); unbounded growth (console logs, `post_messages`, checkpoints, INSERT-only SQLite tables); ~400 `unwrap()/expect()` in request-path files.

**Python:** `restore()` torn state + success note (`shell.py:830-855`); `new_tab` id collision destroys a live tab (`session.py:639`); cross-tab storage data loss (`session.py:325-360`); `act`/`trace` fabricate `status:200` (`session.py:2062`); `accept:false` on `browser_respond_dialog` silently lists dialogs (`dispatch.py:121`); login fallback POSTs credentials to any `submit_url` with no same-origin check (`session.py:1570`), and the MCP schema omits those fields (`tools.py:347`); the error envelope misses the dispatcher's own error types (`shell.py:510`); **Loom restore-on-reattach is dead code** — checkpoint ids `loom_{sid}_{ts}` never match `startswith(session_id)` (`loom.py:264` vs `:204`); Python MCP first tool call after daemon startup fails (`mcp.py:225`).

## 5. Parity gaps vs. real agent browsers

Ranked: (1) Rust lane TLS = rustls, not Chrome (`Cargo.toml:12`) — the curl_cffi JA3/JA4 parity is Python-only; (2) CSS cascade drops every selector containing `:` (`minidom.js:2320`) and matches only single compound selectors (`:2383`), zero `@media`/`@supports`/`@font-face` handling, `matchMedia` always false (`:5354`); (3) no pixel-faithful screenshot in either lane; (4) no proxy support in the Rust core; (5) navigation Sec-Fetch headers stamped on every subresource (`network.rs:444`) + `"dosh-browser"` UA fallback (`:447`); (6) no Cloudflare/Turnstile solver (their sweep: 6/16 sites blocked); (7) images never fetched (no `Image`, no `naturalWidth`); (8) no file upload in the Rust lane; (9) no dblclick/contextmenu/hover, one identical point per click, `pageX===clientX`, fabricated screenX/Y; (10) no external automation protocol/SDK; (11) UA frozen at Chrome 124 over V8 15.2; (12) no WebRTC, no WebGL GLSL, no text shaping/bidi, iframe pixels decomposed, WASM i64-on-i32 (Python lane), no HTTP/2 fingerprint shaping, no HTTP/3; (13) **no default per-navigation wall budget** — `wall_limit: 0.0` disarms the watchdog; cnn.com took 221 s.

## 6. Engine API inventory (minidom.js)

Absent: WebCodecs, WebGPU, Writable/TransformStream, window Cache API, ReportingObserver, `HTMLTemplateElement.content`, execCommand, all touch events, IME/composition, dblclick/contextmenu/auxclick, bluetooth/usb/serial, PaymentRequest, SpeechRecognition, `CSS.supports`, Element.animate/WAAPI, view transitions, SharedArrayBuffer, Image loading, `@media`/`@container`/`@font-face`, CSS transforms, aspect-ratio, nesting, Sanitizer API.

Approximate (disclosed): WebRTC data-channel `send()` black-holes; ResizeObserver fires once per observe; IntersectionObserver ignores thresholds/rootMargin (ratio only 0|1); Shadow DOM without style encapsulation; customElements without `attributeChangedCallback`/auto-upgrade; Permissions.query → granted for everything vs geolocation denied vs Notification denied (incoherent trio); speechSynthesis never fires onstart/onend; `elementFromPoint` returns `document.body`.

Click path vs. real browsers: no hit-testing/retargeting; `focus()` runs even when mousedown was prevented; checkbox/radio `input`/`change` fire before pointerdown with no revert-on-preventDefault; `detail` hardcoded 1; no hover action (drag prelude hovers at (0,0)).

Strong (verified present): MutationObserver real; Trusted Types enforced; custom WASM engine; pointer capture; popover light-dismiss; sticky/floats/flex-wrap/grid; 10-step W3C trusted pointer cascade; Selection/Range/caret real (`:12681`); real rAF frame clock (`__rafQueue` at `:4463`); keyframes/transitions on the frame clock.

## 7. Doc/honesty mismatches

README badge "V8 15.9" vs linked stock prebuilt `v8` 152.2.0 (**V8 15.2**) — the 15.9 fork is not compiled; two docs (DCP plan, Pruning audit) present uncompiled C++ patches as active; "fingerprint parity" claim is Python-lane-only; command-count drift (33/36/41/45/55/56 vs real 86/76); AGENTS.md self-contradictions (caret, rAF, skills registry, bfcache, binary WS); four cited audit docs don't exist in the tree; test-count drift with no canonical source; Pruning doc still marks built features as stubbed; lane reading-filter divergence (example.com translations kept/dropped; HN list emitted 3x in the Rust projection — token waste); `.venv/bin/dosh` resolves to the Python CLI, not the primary product; packaging gaps (no Linux aarch64, no Docker, broken `cargo install --git`, not on PyPI, research-only license).

## 8. Priority roadmap

- **Tier 0 — Security (days):** fail proc runner closed; token auth on `/v1/*` + WS Origin check; remove MCP `tools/call` fallthrough; one redaction chokepoint; full cookie-record serialization + origin scoping + fork isolation; PBKDF2 clamp; upload allowlist.
- **Tier 1 — Correctness (1–2 weeks):** default per-navigation wall budget; fix the 10 red tests; honest failure propagation (screenshots, restore, rewind, apply_action, mark_runtime_loaded); idempotency FIFO+TTL; atomic restore/rollback; Loom reattach fix; reading-projection dedup.
- **Tier 2 — Front door of the real web:** Chrome-shaped TLS + HTTP/2 fingerprint for the Rust lane; proxy + Sec-Fetch derivation; real CSS selector matcher + `@media` + `matchMedia`; Cloudflare/Turnstile lane + human-handshake sidecar UI; pixel-faithful PNG screenshot; image subresource loading.
- **Tier 3 — Fidelity:** transforms; dblclick/contextmenu/hover + spec-correct click sequence; ResizeObserver/IntersectionObserver upgrades; customElements lifecycle; shadow-DOM encapsulation; touch events; text shaping/bidi/`@font-face`; WebGL GLSL; Rust-lane upload; persona coherence.
- **Tier 4 — Differentiators:** parallel tab execution; agent memory + semantic query + scheduled re-visits; native automation protocol + SDK; screencast; compile the actual V8 fork (or demote patch claims); doc single-source-of-truth pass.

## 9. What is genuinely good

The disclosure culture (150+ inline markers, `caps` manifest, site-sweep doc, token-never-echoed), the network stack (SSRF/robots/CORS/partitioning/SingleFlight/RateLimiter), the causal trace, hermetic-test discipline (1,244 Python + 320 Rust tests mostly green), and SPA hydration that genuinely works (0/16 sites blocked by SPA architecture; the V8 lane runs the nvidia.com class ~180x faster than the old QuickJS lane).
