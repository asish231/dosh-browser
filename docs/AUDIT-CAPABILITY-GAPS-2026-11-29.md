# Capability Gaps & Parity Audit — 2026-11-29

What other agent browsers (browser-use/Chromium, Obscura, Lightpanda, nodriver, WebKit) do easily that this engine cannot — plus the internal engine API inventory. Companion to `docs/AUDIT-FULL-2026-11-29.md` §5–6. All gaps verified against code (grep + reads), not inferred from docs.

## A. The front door (anti-bot survival)

| # | Gap | Evidence | Impact | Difficulty |
|---|---|---|---|---|
| A1 | **Rust lane TLS fingerprint is rustls, not Chrome** | `dosh-browser-core/Cargo.toml:12` (reqwest + rustls-tls); curl_cffi JA3/JA4 parity is Python-only (`webresearch/fetch.py:27,218-250`); honest disclosure `attestation.rs:196` | Primary product fails the ClientHello at Cloudflare/DataDome/Akamai before a byte of HTTP | Research-hard (invent natively) |
| A2 | **No proxy support in the Rust core** | grep: only advice text (`datadome.rs:414`) + header redaction (`telemetry.rs:980`) | IP-reputation walls unpassable; reqwest already supports proxies | Inventable (wiring, days) |
| A3 | **Navigation Sec-Fetch headers on every subresource** | `network.rs:444` starts all requests from `navigate_headers()`; `fetch.rs:55-62`; UA fallback `"dosh-browser"` `network.rs:447` | One-glance "not a browser" signal | Inventable (one-day fix; Python does it right at `runtime.py:759-783`) |
| A4 | **No Cloudflare/Turnstile solver** | `docs/SITE-SWEEP-LIMITATIONS.md` Tier 1 ("❌ No native solver"; StackOverflow 403); sweep: 6/16 sites blocked by bot walls | Whole site classes unreachable | Research-hard (reCAPTCHA-v2 playbook is the template) |
| A5 | No Akamai/edge-gate lane | Amazon 202 + 2KB stub | Top e-commerce unreachable | Research-hard |
| A6 | No HTTP/2 fingerprint shaping (SETTINGS/pseudo-header order); no HTTP/3 | `network.rs` | Akamai h2 fingerprinting distinguishes the client even with perfect TLS | Research-hard |
| A7 | UA frozen at Chrome 124 over V8 15.2; `device.py` reports real host facts ("Nothing is fabricated") | `fetch.rs:48`; `webresearch/device.py:1-8` | Version-coherence detectors flag the persona | Inventable (persona sync) |
| A8 | Transport impersonation is ~10% of detection (IP/ASN ~35%, warmed identity ~30%, env fidelity ~25%) | `docs/ANBC-RESEARCH-RFC.md` §5 | Caps what fingerprint work alone can deliver | By-design partial |
| A9 | reCAPTCHA v2 only (no v3 score maximization, no hCaptcha/Arkose); DataDome child-frame slider only | `engine/captcha.py`, `datadome.rs` | Partial coverage | Research-hard |

## B. Rendering & pixels

| # | Gap | Evidence | Impact | Difficulty |
|---|---|---|---|---|
| B1 | **No pixel-faithful screenshot in either lane** | `shell.rs:1743-1764` (SVG only); `shell.rs:1719` lists it unavailable | No vision verification, no human oversight, no recording | Inventable-hard (canvas raster + PNG encoder exist; needs a CSS paint stage) |
| B2 | **CSS cascade drops every selector containing `:`**; only single compound `tag#id.class[attr=v]` matches; zero `@media`/`@supports`/`@font-face`/`@import`/`@container`; `matchMedia` always `matches:false` | `minidom.js:2320`, `:2383-2384`, `:5354-5356`; `styles.py:35-38` | Every geometry/visibility/occlusion decision inherits the error | Inventable-hard (one real matcher + at-rule parser) |
| B3 | No CSS transforms anywhere | computed-style template `minidom.js:2440-2536` | Transformed modals/carousels report wrong rects; action targeting breaks | Inventable-hard |
| B4 | No text shaping/bidi/webfonts (`@font-face` grep 0; 5×7 canvas microfont; Devanagari garbled live) | `SITE-SWEEP-LIMITATIONS.md` Tier 3 | Non-Latin markets unusable for geometry | Research-hard (rustybuzz-class + UBA) |
| B5 | Iframe pixels permanently decomposed | disclosed | Payment widgets/maps/players invisible to vision checks | Inventable (post-B1) |
| B6 | No screencast/live session view | `/v1/attach` carries commands, not pictures | No operator supervision for long runs | Research-hard (post-B1) |
| B7 | Grid = `repeat(N)` only (no minmax/auto/placement); no aspect-ratio; no `content-visibility` | `minidom.js:2771` | Dashboard sites mis-measure | Inventable |
| B8 | No PDF export / print CSS | grep 0 | Invoice/report tasks unavailable | Inventable (post-B1) |

## C. JS execution & platform APIs

| # | Gap | Evidence | Impact |
|---|---|---|---|
| C1 | `querySelector(All)`: no pseudo-classes, no `+`/`~` combinators, one attribute operator | `minidom.js:4220`, `:4246+` | Page scripts get wrong nulls (`input:checked`, `li:nth-child(2)`) |
| C2 | No WebRTC (emulation only; data-channel send() black-holes; getStats empty) | `minidom.js:7086-7149` | Detectable absence; fingerprint probe |
| C3 | WASM lane divergence: V8 native (Rust) vs i64-on-i32 interpreter (Python) | `engine/wasm.py` disclosed | Same page, different behavior across lanes |
| C4 | Images never fetched: no `Image`, no `naturalWidth`, no img `load` | grep 0; `minidom.js:370-401` (script onload only) | Lazy-load gates, `drawImage`, beacons break |
| C5 | No dblclick/contextmenu/auxclick; `detail` hardcoded 1; no hover action; drag prelude hovers at (0,0) | grep 0; `:1289-1294`, `:13925-13934` | Desktop interaction vocabulary incomplete; synthetic-input detection |
| C6 | ResizeObserver fires once per observe; IntersectionObserver ignores threshold/rootMargin (ratio 0|1) | `:5071-5079`, `:5031-5068` | Virtualized lists/lazy-load stall |
| C7 | Shadow DOM without style encapsulation; customElements without attributeChangedCallback/observedAttributes/auto-upgrade | `:10373-10396`, `:10339-10377` | Web-component pages misrender/misbehave |
| C8 | Incoherent permission trio: Permissions.query → granted for everything; geolocation PERMISSION_DENIED; Notification.permission "denied" | `:11617-11624`, `:11685-11700`, `:11950-11960` | Permission-gated flows mis-route |
| C9 | No window Cache API (SW stub always misses); no Writable/TransformStream; no CSS.supports; no WAAPI; no touch/IME; execCommand absent | greps 0 | PWA/offline, scheduler, editor, mobile lanes degrade |
| C10 | Click-path divergences: no hit-testing (elementFromPoint fake → document.body `:11555`); focus() despite preventDefault-ed mousedown (`:1311-1313`); input/change fire pre-pointerdown, no revert-on-preventDefault (`:1229-1262`); pageX===clientX; screenX/Y = clientX+50/+100; one identical point per click, movementX/Y=0 | verified reads | Event-order-sensitive apps observe impossible orderings; trivially synthetic input |

## D. Task-surface gaps (what agents actually do)

| # | Gap | Evidence | Impact |
|---|---|---|---|
| D1 | **No file upload in the Rust lane** | grep `upload` in `shell.rs` = 0 | "Submit this PDF/ID" impossible on the primary lane |
| D2 | **No default per-navigation wall budget** — `wall_limit: 0.0` disarms the watchdog; cnn.com 221 s | `docs/DOSH-HEAP-PRESSURE-PIPELINE-PLAN.md:195`; benchmark | One pathological page hangs an autonomous loop for minutes |
| D3 | Passkey/WebAuthn: honest reject only | `minidom.js:8724-8730` | Passkey-gated logins fail by design |
| D4 | No external automation protocol/SDK (CDP banned by design; nothing replaces the ecosystem entry) | — | Every integration hand-written |
| D5 | Search waterfall has no relevance gate | README §scope | Junk hits win sometimes |
| D6 | Reading-projection duplication (HN list emitted 3x in the Rust lane) + lane filter divergence (example.com translations) | live smoke test 2026-11-29 | Token waste for every LLM consumer |
| D7 | No media playback/MSE/EME (DRM refused by policy); malware verdict heuristic-only | disclosed | No watch-and-transcribe tasks |
| D8 | Packaging: no Linux aarch64, no Docker, broken `cargo install --git` (unregistered submodules), not on PyPI, research-only license; `.venv/bin/dosh` resolves to the Python CLI | README; live check | Server/cloud deployment second-class |

## Verified STRONG (do not regress)
MutationObserver real and firing (`:574-728`); Trusted Types enforced on sinks (`:1681-1740`); custom WASM engine (`:7484+`, installed only if host lacks it); pointer capture (`:1186-1209`); popover with light-dismiss (`:3644-3740`); sticky (`:3200-3206`); 10-step W3C trusted pointer cascade in spec order (`:1296-1320`); Selection/Range/caret REAL (`:12681`, tests at `tests/test_engine_apis.py:625`); real rAF frame clock (`__rafQueue` `:4463`); keyframes/transitions on the frame clock (`:5085+`); SSE/XHR/sendBeacon (honest false); FormData/Blob/FileReader; TextEncoder/Decoder spec UTF-8; SSRF/robots/CORS/partitioning network stack; causal trace; 1,244 Python + 320 Rust tests mostly green; SPA hydration genuinely works (0/16 blocked by SPA arch).
