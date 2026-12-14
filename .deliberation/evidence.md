## baseline
Command: `git status --short`
Output: empty.
Result: PASS — no pre-existing workspace edits.

Command: `cat /Users/asishsharma/.codex/skills/ultra-code/SKILL.md` and read its `checklists.md` and `playbooks.md`.
Output: Ultra Code phases require written spec/context/plan/todo/critique/evidence; the Fix a Bug playbook requires reproduce-first, root-cause mapping, tests, and real-product verification.
Result: PASS.

## live-baseline
Observation: Dosh navigated `https://duckduckgo.com/html/?q=what%20is%20photosynthesis`; response body explicitly said “Unfortunately, bots use DuckDuckGo too” and requested an image challenge. Network ledger recorded HTTP 202.
Observation: On a fresh `https://duckduckgo.com/` page, page evaluation returned `navigator.webdriver=false`, `webdriverOwn=true`, `navigator.__proto__.webdriver=undefined`, `navigator.__proto__.constructor.name="Object"`, `typeof Navigator="undefined"`, `typeof document.scripts="undefined"`, and UAData brands `Chromium 146`, `Not;A=Brand 99`, `Google Chrome 146`.
Observation: `security.overview` reported `transport="wreq-parity"` and zero cookies on the DDG page.
Observation: The captured DDG challenge bundle `/dist/g.10c03311e9f5125298a3.js` constructs `x-ddg-challenge-signals` from `fc`, `navigator.webdriver`, and `navigator.__proto__.webdriver`. DDG homepage JavaScript also reports `automated` from `navigator.webdriver===true`.
Observation: Rust/Python transport persona source uses `Not-A.Brand` version `24`, whereas the mini-DOM currently uses `Not;A=Brand` version `99`.
Observation: Captured HAR contains 78 requests with bodies and records the `/html/` response as 202, but its exported request headers are empty. A Dosh navigation to `https://tls.peet.ws/api/all` timed out before a request appeared in the ledger.
Result: PASS — baseline reproduced. Inference limit: these findings prove the visible mismatches and DDG's challenge probes, not the server-side reason it issued the initial 202.

## context-map
Commands: `rg -n "global.navigator|__WR_UA|userAgentData|Not;A=Brand" webresearch dosh-browser-core/src tests`; `sed` of mini-DOM navigator construction, Rust/Python runtime bootstrap, fetch persona, and `tests/test_phase0_persona_slice0.py`; read-only mapping agents reviewed runtime and test call chains.
Output: shared mini-DOM is injected in Rust with `include_str!` and read in Python from disk; Rust sets UA before boot, Python currently sets it after mini-DOM; Rust/Python transport source uses `Not-A.Brand` v24; mini-DOM uses `Not;A=Brand` v99; later APIs extend the same navigator instance; persona test harnesses exist in Python and Rust.
Result: PASS — all affected callers and test entry points identified. No source files changed.

## plan-review
Risk: A narrow prototype fix could break later assignment of `navigator.connection`, serviceWorker, storage, or media APIs.
Resolution: Keep the Navigator instance extensible and leave current non-webdriver properties on the instance for this change.
Risk: A duplicated UAData grease constant could drift again.
Resolution: Inject each lane's configured `sec-ch-ua` before mini-DOM and parse it into the shared JS UAData structure; keep a matching fallback for standalone contexts.
Risk: Replaying the DDG challenge could be mistaken for bypass work or preserve a one-time token.
Resolution: Test only a sanitized static fixture with all challenge tokens and per-request IDs removed; do not submit or solve the challenge.
Risk: This may not stop DDG's initial HTTP 202.
Resolution: Acceptance criteria cover browser contract and coherence only; keep server classifier outcome explicitly unknown.

## plan-review-phase-3-and-4
Commands: read the full affected Navigator construction and extension points, Rust `Runtime::new`/`load_document`/`eval`, Python `run_scripts` context boot and client header setup, client-hint producers, existing Python test harness, and Rust unit-test placement. Read Ultra Code Phase 3 checklist and full Phase 4 question bank.
Output: compatibility entries for all changes are in `context-map.md`; Rust injects UA before mini-DOM but needs the client-hint string; Python injects UA after mini-DOM and before `__load`; later navigator APIs assign to the same object.
Challenge: all ten plan questions answered in critique round 3; malformed/absent header falls back, shared instance remains extensible, no cookie/token/event behavior changes.
Result: PASS — plan is approved before source/test edits. Remaining known risk: remote DDG scoring is private and may still challenge after the API consistency fix.

## lifecycle-correction
Commands: inspected `global.__load` at `webresearch/engine/minidom.js:14120` and the Navigator construction within that function; ran a QuickJS realm probe immediately after `MINIDOM_JS` and before `__load`.
Output: `after_minidom {"navigator":"undefined","Navigator":"undefined","load":"function"}` and `before_load {"navigator":"undefined","ua":null}`. A custom UA/UA-CH injected after mini-DOM but before `__load` is consumed when the Navigator object is created.
Result: PASS — corrected the earlier Phase 3 assumption. The Python assignment remains after mini-DOM and before document load; only `sec-ch-ua` is added there. Rust still injects both values before mini-DOM.

## webdriver-receiver-correction
Source: [Web IDL Standard, attribute getter algorithm](https://webidl.spec.whatwg.org/#es-attributes) says an interface attribute getter throws `TypeError` when its `this` value does not implement the target interface. The WebDriver interface exposes `webdriver` as a readonly Navigator attribute; `Navigator.prototype` itself is not a Navigator platform object. A secondary public report confirms the concrete `Navigator.webdriver` getter error is `The Navigator.webdriver getter can only be used on instances of Navigator`.
Result: PASS — correct contract is `navigator.webdriver === false` on a branded navigator and `TypeError("Illegal invocation")` when the getter receives the prototype object. The prior regression's expectation that prototype access returned false was inaccurate and is being replaced before verification.

## implementation-focused
Command: `./.venv/bin/python -m pytest -q tests/test_phase0_persona_slice0.py`
Output: `12 passed in 0.70s`.
Result: PASS — inherited Navigator shape, illegal construction, current/custom/malformed UA-CH, actual Python runtime header injection, and existing persona regressions pass.

Command: `cargo test -p dosh-browser-core test_runtime_navigator_webdriver_and_ua_data_match_persona -- --nocapture`
Output: `test runtime::tests::test_runtime_navigator_webdriver_and_ua_data_match_persona ... ok`; 1 passed, 0 failed, 380 filtered out. The target build emitted pre-existing warnings elsewhere in the crate.
Result: PASS — the primary Rust V8 runtime reports the standard Navigator shape and its configured UAData.

Command: `./.venv/bin/python -m pytest -q tests/test_phase0_persona_slice0.py -k 'run_scripts_bootstraps_navigator or user_agent_data_tracks_custom_persona_version'`
Output: `2 passed, 9 deselected in 0.26s` after restoring the Python header injection to its original pre-`__load` seam.
Result: PASS — the actual Python runtime consumes a custom Chrome/150.2.3.4 UA and its matching `sec-ch-ua` after mini-DOM source evaluation but before Navigator construction.

## regression-baseline
Command: `python3 -m pytest -q tests/test_phase0_persona_slice0.py -k 'navigator_webdriver_is_inherited_and_unconstructible or user_agent_data_matches_transport_header_and_full_versions'`
Output: collection stopped because system Python has no `quickjs` module.
Result: ENVIRONMENT MISMATCH — no test ran; repository `.venv` is the configured test environment.

Command: `./.venv/bin/python -m pytest -q tests/test_phase0_persona_slice0.py -k 'navigator_webdriver_is_inherited_and_unconstructible or user_agent_data_matches_transport_header_and_full_versions'`
Output: `FF`, `2 failed, 7 deselected`; first fails because `typeof Navigator` is `undefined`, second because JS brands are `Not;A=Brand` v99 while configured `sec-ch-ua` is `Not-A.Brand` v24.
Result: PASS — both new Python regressions reproduce their target bugs before the implementation.

Command: `cargo test -p dosh-browser-core test_runtime_navigator_webdriver_and_ua_data_match_persona -- --nocapture`
Output: built test binary, then failed at `assert_eq!(got["constructor"], "function")`; actual was `"undefined"` (0 passed, 1 failed, 380 filtered out).
Result: PASS — the primary Rust V8 regression also reproduces the missing Navigator interface before implementation. Existing unrelated compiler warnings were emitted.
