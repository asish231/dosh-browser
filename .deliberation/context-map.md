## Structure
- `webresearch/engine/minidom.js` is the shared owned DOM/runtime bootstrap. It is read from disk by the Python companion and compiled into the primary Rust runtime with `include_str!`.
- `dosh-browser-core/src/runtime.rs` starts the primary V8 realm and owns the Rust runtime tests.
- `dosh-browser-core/src/fetch.rs` and `dosh-browser-core/src/persona.rs` define the Rust request UA and `sec-ch-ua` persona.
- `webresearch/engine/runtime.py` starts optional Python realms; `webresearch/fetch.py` defines Python request UA and client hints.
- `tests/test_phase0_persona_slice0.py` exercises the shared mini-DOM in a hermetic QuickJS context. Rust runtime unit tests live in `dosh-browser-core/src/runtime.rs`.
- No DDG challenge fixture currently exists; existing local HTML fixtures include `tests/fixtures/quotes_toscrape.html` and `testhtml/test1.html`.

## Entry Points & Runtime
- Primary product: `Runtime::new` in `dosh-browser-core/src/runtime.rs` sets `__WR_UA` from `PERSONA_UA` and evaluates the shared `MINIDOM_JS`; `Runtime::load_document` and `Runtime::eval` then load markup and run page-realm code.
- Python companion: `webresearch/engine/runtime.py` creates a Dosh V8 context and evaluates `MINIDOM_JS`; it injects `__WR_UA` from `client.headers` later, but still before `__load` creates the document and `navigator`. Keep that established seam and add `__WR_SEC_CH_UA` next to it.
- On the Rust request path, `fetch::navigate_headers` sets `sec-ch-ua` from `PERSONA_SEC_CH_UA`; on the Python path, `client_kwargs` sets it using `browser_client_hints`.

## Data Flow
Configured request persona (`User-Agent`, `sec-ch-ua`) → host bootstrap variables (`__WR_UA`, planned `__WR_SEC_CH_UA`) → shared `minidom.js` → `navigator` / `navigator.userAgentData` → page scripts and DDG's challenge probes.

The live baseline found Dosh's `navigator` was a plain object with own `webdriver: false`; DDG's captured anomaly bundle reads both `navigator.webdriver` and `navigator.__proto__.webdriver`. The prototype read therefore returned `undefined`. The same page reported UAData grease `Not;A=Brand` v99 while both transports configure `Not-A.Brand` v24. A separate live eval also found `document.scripts` is undefined; a string search of the captured DDG bodies found no use of that property, so it is a distinct DOM compatibility gap.

## Dependency Graph
- `dosh-browser-core/src/runtime.rs` → `crate::persona::{PERSONA_UA, PERSONA_SEC_CH_UA}` → `MINIDOM_JS` → page runtime. Rust must inject both persona values before evaluating mini-DOM.
- `dosh-browser-core/src/fetch.rs` → `crate::persona::PERSONA_SEC_CH_UA` → actual request header. Keep the JS brand list derived from this same string.
- `webresearch/engine/runtime.py` → `webresearch.fetch` client headers → `MINIDOM_JS`'s `__load` lifecycle. Inject UA/client hints in the existing fresh-context seam before document loading, then retain the existing device/module/frame initialization order.
- `webresearch/fetch.py::browser_client_hints` → `client_kwargs` → `client.headers['sec-ch-ua']`. No second brand/version constant should be invented in mini-DOM.
- `tests/test_phase0_persona_slice0.py::_ctx` → `MINIDOM_JS` → current UAData assertions. Update its persona expectation and add the Navigator/WebDriver regression.
- Rust `#[cfg(test)] mod tests` in `dosh-browser-core/src/runtime.rs` → `Runtime::new` + `load_document` + `eval`. Add the primary V8 regression and use a sanitized captured challenge fixture.

## Impacted Files
| File | Why it matters | Change type |
|---|---|---|
| `webresearch/engine/minidom.js` | Current plain-object navigator, own webdriver, stale UAData brand, and missing `document.scripts`; shared by both products | Native Navigator prototype + header-derived UAData + live same-object `HTMLCollection` |
| `dosh-browser-core/src/runtime.rs` | Primary V8 preboot and Rust regression harness | Inject `PERSONA_SEC_CH_UA` before mini-DOM; add Rust test |
| `webresearch/engine/runtime.py` | Python V8 injects UA after mini-DOM but before `__load`, where Navigator is constructed | Keep UA placement and pass client hints beside it |
| `webresearch/fetch.py` | Source of Python's actual `sec-ch-ua` request header | Read existing helper; no protocol change intended |
| `dosh-browser-core/src/persona.rs` / `src/fetch.rs` | Source of Rust UA and `sec-ch-ua` | Read-only contract; expected header is `Not-A.Brand` v24 |
| `tests/test_phase0_persona_slice0.py` | Existing mini-DOM persona test harness | Add Python-side regression and update brand expectation |
| `tests/fixtures/ddg_anomaly_challenge.html` | Sanitized, token-free structural extract from captured challenge markup | New hermetic fixture |

## Patterns Observed
- The same mini-DOM is loaded by `Path.read_text` in Python and `include_str!` in Rust; changes to its globals affect both lanes.
- Lifecycle check: `MINIDOM_JS` defines `global.__load`; `Navigator` and `navigator` are created when `__load` executes. Python sets UA after evaluating mini-DOM but before `__load`, so that ordering is valid. Both values must be present before `__load`, not necessarily before loading the mini-DOM source.
- Later mini-DOM sections extend the same `global.navigator` with `connection`, `scheduling`, `serviceWorker`, `storage`, `credentials`, and media APIs. Build the Navigator instance so it remains extensible and those existing writes keep working.
- Existing tests use direct page-realm assertions. Python test file has a helper that boots mini-DOM with a blank parsed document; Rust tests use `Runtime::new`, `load_document`, and `eval`.
- The repository requires native implementation and hermetic regression coverage; do not synthesize cookies or solve the DDG challenge.

## Phase 3 — Impact & Wiring
| Planned change | Callers / shared state | Compatibility contract | Build/config impact |
|---|---|---|---|
| Add `Navigator` constructor/prototype and create the existing navigator object from it in `minidom.js` | Every page realm in Rust and Python; later mini-DOM code writes connection, service worker, storage, credentials, and media APIs onto the same object | Keep the object extensible and keep all current instance properties/methods. Only `webdriver` moves to the prototype as a readonly getter; a closure-private WeakSet brands the live navigator so a wrong receiver throws `TypeError("Illegal invocation")`. `Navigator()` and `new Navigator()` throw `TypeError("Illegal constructor")`. `global.navigator` remains the same public binding. | Shared source only; no separate bundle. |
| Parse `__WR_SEC_CH_UA` for `userAgentData.brands`; derive the high-entropy full-version list from the same parsed brands and `__WR_UA` | Both runtime lanes and page scripts; current `userAgentData.getHighEntropyValues()` consumers | Brand order/name/significant version must match the exact configured request header. Chrome full versions come from the matching UA token; the configured arbitrary brand is retained and its numeric version is expanded consistently. Preserve existing mobile/platform and unknown-hint omission behavior. Standalone realms use a fallback aligned with Chrome/146. | No new persona setting; existing string is the source of truth. |
| Inject UA and `sec-ch-ua` before page load | Rust `Runtime::new` sets both before mini-DOM; Python `run_scripts` sets both after mini-DOM but before `__load` | Fresh realms see the actual client persona when `__load` creates `navigator`. A caller-supplied/reused context is already booted and retains its original persona, as it does today. Python context creation keeps its established UA seam, storage/device/module ordering, and the host-lane is still taken immediately after mini-DOM boot. | No build-system changes. Rust source embeds mini-DOM with `include_str!`; Python reads it at runtime. |
| Add captured-markup regressions | Rust V8 runtime test and Python QuickJS shared-mini-DOM harness | Fixture is a sanitized structural extract: remove scripts, URLs, input values, challenge identifiers, image hashes, and action data. Tests only load the static challenge shape and inspect browser APIs; they do not submit or solve it. | Rust test target and existing Python test file; no runtime dependency changes. |

Shared state is per JavaScript realm, so there is no cross-tab or thread mutation. Persona values are read when `__load` initializes a page; a reused context retains its original persona. The Python lane uses its existing pre-document UA seam and adds the UA-CH input there; the Rust lane seeds both values during runtime creation. The solution follows the existing native interface pattern (`Object.create` for prototypes, `Object.defineProperty` for readonly WebIDL-like members) and does not add any site-specific behavior.

## Ranked Hypotheses
1. **Navigator prototype mismatch (strongest browser-level evidence):** DDG's captured challenge code reads `navigator.__proto__.webdriver`; Dosh returns `undefined` because no `Navigator` interface exists. WebIDL's getter receiver check means the corresponding native browser access throws `TypeError` because the prototype object is not a Navigator instance. This is directly observable to the site, although the initial HTTP 202 is returned before challenge submission and the server's exact scoring is unknown.
2. **UAData/wire inconsistency:** live page JavaScript reports grease `Not;A=Brand` v99 while both configured transport headers use `Not-A.Brand` v24. DDG code reads `userAgentData` for platform detection; direct use in the challenge score was not established.
3. **Empty DDG cookie state / transport classification:** security overview showed zero cookies and `wreq-parity`; repository notes cookie/fingerprint challenges on `/i.js`. The observed challenge was on `/html/`, and the HAR omitted outbound headers, so this remains supporting evidence rather than a proven trigger.

## Related Findings Ruled Out for This Slice
- `document.scripts` was undefined, but no occurrence was found in the captured DDG bundles; it is implemented here as a separate engine gap, not as a cause of the challenge.
- `navigator.webdriver` itself is `false`, and DDG homepage telemetry sets its simple `automated` flag only when that value is true. The prototype field is the concrete mismatch being corrected.
