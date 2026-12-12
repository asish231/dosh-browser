# AGENTS.md

Guidance for AI agents and humans working in this repository.

## Lane status (one source of truth: `webresearch/config.py`)

**Rust (`dosh-browser-core/`) is the PRIMARY product.** The standalone agent
browser binary (`dosh`) and engine core — pure Rust pipeline (fetch → parse → project →
session → shell → server/MCP) powered by our custom `doshgentv8`
V8 engine, ACD 2.0, SIMD INT8 neural model, unified network pipeline (SSRF IpFilter,
SingleFlight, RateLimiter, Robots, CORS, WebBotAuth, RFC 9111 SQLite cache),
87 shell commands (Rust; the Python companion ships 76 — both counts are
asserted by their own registries), Site-as-SDK API discovery, diff-first reading, and durable SQLite
session checkpoints. Zero Python runtime dependency for browser operations.

**Python (`webresearch/`) is an OPTIONAL companion package.** The Python SDK
and agent integration package — provides PyO3 native bindings via `doshgentv8_rust`,
QuickJS fallback, reCAPTCHA v2 protocol solver, login/OTP, frame messaging,
video lane, FastAPI REST server, and MCP tools for Python agentic frameworks.

Every surface answers "which version is primary?" from
`webresearch/config.py` (`shell product` / `project_status()`), never by
inference from commit messages.

## The rule that overrides everything else

**This project builds a browser from scratch. It must not use an existing one.**

No Chromium. No Playwright, no Puppeteer, no Selenium, no `rebrowser`,
`patchright`, or CDP of any kind. Not as a fallback, not as an escalation lane,
not "just for this hard page". `webresearch/engine/chromium.py` is a disabled
stub that exists only so imports and old call sites fail loudly.

Everything must work through:

- **HTTP fetch** (`webresearch/fetch.py`) — the transport
- **Our own DOM** (`webresearch/engine/minidom.js`) + **our JS engine**
- **Our own DOM event model** — `dispatchEvent`, listeners, bubbling

The JS execution layer is moving to our own forked V8 (`doshgentv8/`) as the
SOLE engine (target: no QuickJS or stock-binary fallback). NATIVE FORK
COMPILED (Branch B, 2026-12-06): `doshgentv8/build_native.sh build` compiles
OUR patched V8 15.2 vendored tree FROM SOURCE (host-clock injection, seeded
RNG, eval/wasm capability gates, isolate fuel — real C++ patches in the
binary) and links `libdoshgentv8_rust.dylib`. VERIFIED: the fork BOOTS
(DoshContext eval), bridge parity GREEN vs the QuickJS oracle,
doshgentv8-core 51/51 on the from-source engine, boot 15.5ms vs QuickJS
23.0ms. Working invocation:
`GN_ARGS="v8_enable_temporal_support=false" SDKROOT=.../MacOSX26.sdk
./build_native.sh build` (CLT-only machines work via three fork patches —
see the build_native.sh header; they un-blocked xcodebuild-free version
lookup, SDK 27.2 arm64e.x1 tbds that lld<24 cannot parse, and the macOS 27
ld64 mis-aligned LINKEDIT). The 15.9 tree in `doshgentv8/base/` remains the
next rebase target. ADOPTION IS WIRED (2026-12-06): the root workspace
carries the same `[patch.crates-io]`, so `V8_FROM_SOURCE=1` builds THE
PRODUCT (`dosh`) against the from-source fork — VERIFIED end-to-end: the
74 MB release binary browses (live example.com fetch, JS eval, ACD
projection) on the fork, dosh-browser-core 365/365 and doshgentv8-core 51/51
run against the from-source build, Python 1381/1381 on the fork .so.
Without `V8_FROM_SOURCE=1` the vendored build.rs fetches the stock prebuilt
(rusty_v8's documented contract — the default stays fast; the fork build
is the documented invocation). Both engines run the same `minidom.js`
unchanged. See `doshgentv8/README.md` for the fork plan.

If a page cannot be handled this way, the answer is to *implement more of the
engine*, not to reach for a browser binary. A capability gap is a bug report
against `minidom.js`.

`research_repos/` holds third-party projects (`browser-use`, `nodriver`,
`rebrowser-patches`) as **reading material only**. Their conventions do not
apply here. In particular `browser-use/AGENTS.md` describes a Chromium/CDP
architecture — the opposite of this one. Do not follow it.

## Why it matters

The engine exists to be small, inspectable, and free of a 150MB browser
dependency. A single `import playwright` undoes the point of the project.

## No shortcuts, no "too hard"

There is no token budget and no time budget. Build anything from scratch when
the task requires it — new subsystems, new algorithms, new files are expected
work, not a last resort. Never assume a task is too hard, never look for the
easy way around, and never substitute an approximation for the real
implementation. The hard path is the job: invent it, implement it natively, test
it hermetically from real captured markup. Stating a limitation honestly is
acceptable; faking around it is not.

## Research, reference code, and native compilation

This is research toward an LLM-native browser. External browser source may be
studied to understand loading, parsing, scripting, layout, events, security,
storage, and frame architecture, but it must never become part of this browser.

- External projects stay under `research_repos/` and are **reference material
  only**. Never import, execute, link, vendor, build, or depend on them from
  `webresearch/`, tests, scripts, or the server.
- Prefer architecture documentation, specifications, and narrowly relevant source
  excerpts over whole engine checkouts. Do not paste large foreign subsystems
  into this runtime.
- Attach agent compilation to the normal document lifecycle without changing it:
  owned fetch → owned parse → owned script execution → owned DOM/events → derived
  reading and action projections. The agent representation is an additional
  compiled output, not a replacement document.
- Complexity never justifies a bypass or shortcut. No spoofed trusted events,
  forged tokens, hidden unverifiable behavior, copied engine shortcuts, fake
  layout coordinates, or controls reported as actionable when they are not.
- If a capability is missing, name it explicitly, implement it natively, and add
  a hermetic regression test from real captured markup.
- `webresearch/engine/chromium.py` remains a permanently disabled stub. Do not
  revive it, reintroduce its behavior elsewhere, or create another external
  browser lane.

## Any-website conversion protocol

This is the central ongoing work: every loaded website must be transformed into
our own browser document and then compiled into an agent-native representation.
The browser is not finished when HTML arrives; it is finished when an agent can
read, locate, identify, and manipulate everything important.

Apply this protocol to every website, current and future:

1. **Load our own document first.**
   Fetch the source through our HTTP transport, preserve the final URL and
   response status, run its scripts through QuickJS, and keep the mutated
   document. The loaded page—not the raw byte stream—is the conversion source.

2. **Preserve the full control inventory.**
   Do not discard buttons, inputs, sliders, selects, links, frames, canvas
   challenges, or repeated controls before the agent plans. Noise reduction may
   shape a reading projection, but not the control inventory.

3. **Derive an agent-native action surface.**
   Every operable control must have:
   - a stable, content-addressed reference;
   - a human-readable label, preferring visible text;
   - an explicit action kind: `navigate`, `submit`, `activate`, `drag`,
     `dropzone`, or `embed`;
   - enough routing information to execute it deterministically;
   - a plain statement when only a richer engine capability is required.

4. **Separate reading from driving.**
   Text extraction may omit navigation chrome. The action surface must not.
   Never reuse an article-reading filter for controls.

5. **Report coverage honestly.**
   A complete page can still exceed a response budget. In that case, report the
   total, what was returned, what was omitted, and how to retrieve the rest.
   Silent truncation is a conversion failure.

6. **Represent—not pretend—unsupported controls.**
   If mini-DOM cannot move a control, expose its structure, label, action
   requirements, and the missing capability. Never let an unavailable action
   appear successful.

7. **Keep extending the compiler.**
   New websites will expose unsupported controls. Treat each newly discovered
   control as a requirement against the conversion protocol, implement the
   missing mini-DOM/parser/event behavior natively, and add a regression test
   from real captured markup.

A website is successfully converted only when its agent projection can answer:

- What can I read?
- What can I do?
- Where does each action go?
- What is still unavailable, and why?

## DevTools parity layer (2026-12-11: 127 commands, all live-verified)

The Rust lane (`dosh-browser-core`) now carries a full DevTools-parity
command surface on top of the engine:

### Console
| Command | What it does |
|---|---|
| `page.eval {expr}` | The REAL page-realm console: evaluates in the live V8 context, deep JSON-safe result inspection (objects to depth 4, DOM nodes as element summaries, Maps/Sets/typed arrays). **Async support**: promise-returning expressions auto-resolve via timer pumping — the DevTools await behavior. |

### Elements panel
| Command | What it does |
|---|---|
| `dom.tree {selector?}` | Depth-bounded DOM outline from the live realm (tag#id.class + text; 400-node bound). |
| `dom.styles {selector\|ref}` | Computed styles for an element (display, flex, color, font, spacing, z-index). |
| `dom.set {selector\|ref, attr?/value?, text?, html?}` | Live DOM editing with honest untrusted input+change events on form elements. |

### Sources panel
| Command | What it does |
|---|---|
| `sources.list` | Every script/stylesheet the page loaded, from the sealed network ledger. |
| `sources.get {id, beautify?, max_bytes?}` | Read a source's body; beautify=true runs the native formatter. |
| `js.beautify {source=\|id=}` | Native Rust structural pretty-printer (tokenizer: strings, template literals with `${}`, regex-vs-division heuristic; else/finally/while chaining; tokens never renamed/reordered). |

### Network panel
| Command | What it does |
|---|---|
| `net.export {path, include_bodies?}` | Export the ledger as standard HAR 1.2 (absolute path required; bodies opt-in with secret redaction). |
| `net.search {pattern, in?}` | The Network tab's filter box: full-text across URLs/headers/captured bodies with excerpts. |
| `net.throttle {enabled, delay_ms}` | DevTools network throttling: per-request delay injected into every dispatch. |

### Application panel
| Command | What it does |
|---|---|
| `idb {max_entries?}` | IndexedDB databases/stores/keys/values from the live realm's in-memory subsystem. |
| `storage.clear {origin?}` | Clear localStorage + sessionStorage for the origin. |

### Debugger + Profiler
| Command | What it does |
|---|---|
| `debug.watch {function}` | Instrument a page function to record every call: args, returns, exceptions, wall-clock timing. |
| `debug.calls {function?, limit?}` | Retrieve recorded calls for watched functions. |
| `debug.unwatch {function}` | Remove instrumentation and restore the original. |
| `profile.start {functions?}` | Start profiling: measure per-call CPU time on specified functions (or auto-detect globals). |
| `profile.report` | Show current profiling results: calls, total/avg ms per function. |
| `profile.stop` | Stop profiling and return the full report (calls, total/avg/min/max ms). |

### Security panel
| Command | What it does |
|---|---|
| `security.overview` | Transport fingerprint, HSTS, mixed-content count, cookie security flags (Secure/HttpOnly/SameSite). |

### Task-session framework (tmux for browser work)
| Command | What it does |
|---|---|
| `task.create {goal, name?, url?}` | Durable task binding a goal to a live session (tmux new-session). |
| `task.attach {id, holder?}` | tmux attach: restores the latest lineage checkpoint into this session (works from ANY process), acquires lease + fresh fencing token. |
| `task.checkpoint {id, note?}` | Save a lineage checkpoint (tmux-resurrect). |
| `task.pause {id, note?}` | Checkpoint + pause (tmux detach). |
| `task.resume {id}` | Alias of task.attach. |
| `task.note {id, text}` | Append to the progress timeline. |
| `task.log {id}` | The task timeline (notes + lineage + result). |
| `task.list {status?}` | List tasks. |
| `task.status {id}` | Full detail + live resources (V8 heap, DOM bytes, timers, net records, wasm fuel). |
| `task.complete {id, result?}` | Mark completed with result. |
| `task.fail {id, reason?}` | Mark failed. |
| `task.lease {id, action, holder?}` | Lease management for model stability (acquire/renew/release with fencing). |
| `task.gc {status?, older_than_hours?}` | Retention cleanup. |
| `task.edit {id, goal?, name?}` | Edit mutable fields. |
| `task.revert {id, to?}` | Restore an EARLIER lineage checkpoint (tmux-resurrect to a chosen point). |
| `task.merge {id, from}` | Absorb a subtask: result+notes attributed, checkpoint adopted, source closed. |
| `task.record {id, action}` | Flow recorder: capture shell commands, save as replayable skill. |

Auto-checkpointing: running tasks get a safety-net checkpoint every 8
navigations (open/act commands check the epoch delta).

### CLI: `dosh task <sub>`
`dosh task ls | new <goal> | attach <id> | pause <id> | checkpoint <id> |
note <id> <text> | status <id> | log <id> | complete <id> | fail <id> | gc`
Default store: `$DOSH_DB` or `~/.dosh/shell.db` — tasks persist across
invocations.

### Server bridge (dosh serve)
`/v1/attach` WebSocket: every shell command (all 117) works over the
bridge. Live-tested: task.*, page.eval, open, net.rule all verified
end-to-end over WS. The session registry + lease/fencing provide the
tmux-server model for concurrent model workers.

## Current capabilities and known gaps

Be honest about these rather than working around them silently.

| Area | State |
| --- | --- |
| JS engine | **QuickJS** = default (`webresearch/engine/runtime.py`, `from quickjs import Context`). **doshgentv8** = our own lightly-forked V8 at `doshgentv8/`: `core/` (pure-Rust engine crate, `HostSeam` trait, NO Python — consumed unchanged by the future pure-Rust product) + `py/` (thin PyO3 facade, cdylib `doshgentv8_rust`, quickjs.Context-compatible: eval/add_callable/execute_pending_job/limits) + `base/` (vendored V8 15.9.0 source). Rust bridge ACCEPTED vs QuickJS oracle: all probes identical (boot/document/TypedArray/console/event-loop/DOM/storage) with REAL synchronous Python host callables (9µs/call round-trip, product parser + hashlib), wall-clock kill 0.51s, host errors catchable in JS; two documented expected divergences (native WebAssembly; Proxy-wrapped TypedArray throws honestly instead of faking). Boot 10.4ms vs quickjs 13.9ms. Evidence: `doshgentv8/test_rust_bridge.py`. Fork patches WIRED (Phase 7 J5): fuel metering, host-clock injection, seeded RNG, capability gate, checkpoint callback are public seam APIs on DoshEngine (set_fuel/set_virtual_time/set_random_seed/checkpoint_parena) with 6 dedicated tests in the 29-test core crate. Select via `WR_JS_ENGINE` (Phase 2 wiring); plan: `docs/DOSHGENTV8-MASTER-PLAN.md`. |
| Layout / geometry | Real block-flow engine in minidom.js: CSS cascade (tag<class<id<inline), vertical stacking with additive margins, flex (row/column + gap + flex-wrap + justify-content space-*/center/flex-end + align-items center/flex-end/stretch), grid (repeat(N) columns, wrap), position absolute/fixed/relative/sticky (top/bottom/left/right), CSS floats (left/right regions, clear), text wrap by proportional per-character advance + Helvetica-class kern pairs (shaping-lite), CSS-spec 300x150 replaced defaults; units px/%/em/rem/pt. Per-element overflow scrolling: `overflow:auto\|scroll\|hidden` boxes have real scrollTop/scrollLeft/scrollTo/scrollBy/scrollIntoView (clamped, non-bubbling scroll events), smooth scroll via `behavior:"smooth"` (ease-out, rAF frame clock), scrollWidth/scrollHeight from subtree extents, and `scrollIntoView` walks every scrolling ancestor before the document; IntersectionObserver clips to each scrolling box's visible window; hidden subtrees lose their stale boxes. Bidi: `direction:rtl` reorders inline elements and anchors lines right (inherited through the DOM); disclosed: no Unicode bidi algorithm, no glyph shaping. CSS timing engine: `@keyframes` animations (iteration-count, direction, fill-mode, easing) and `transition` shorthand both run on the frame clock with numeric/color interpolation, exposed via `getComputedStyle` mid-flight; disclosed: no animation events dispatched. Reported via `document.__layoutInfo`. |
| File upload | Native end to end: `browser_upload`/`browser_act(files=)` sets `el.files` and fires trusted input/change; multipart submits carry the exact bytes. Binary/video/any files travel as base64 (`content_b64`) so payloads are byte-exact; payload cap ~12 MB raw. |
| Dialogs (alert/confirm/prompt) | Recorded per script pass, reported in the view and via `browser_respond_dialog`. QuickJS is synchronous, so a dialog cannot block: an agent stages an answer, then re-runs the triggering action. Unanswered dialogs honestly report `answered: default`. |
| Named keys | `browser_press_key` (enter/tab/escape/backspace/delete/space/arrows/home/end/pageup/pagedown) with real key/code/keyCode. Enter performs implicit form submission, Tab moves focus, arrows change selects, Backspace deletes. |
| History API | pushState/replaceState create real session entries (same document, new URL); load-time `history.back()` in a `setTimeout` is consumed by goto/submit; back/forward between pushState entries is a LIVE same-document traversal (ctx/JS heap/DOM persist, popstate into the live ctx, no script re-run, per-entry scroll restore honoring `scrollRestoration`); state round-trips through a structured-clone codec (undefined keys, Date, NaN/±Infinity, Map/Set/RegExp, class instances WITH preserved prototypes (W5), cycles preserved; functions/symbols/DOM nodes throw DataCloneError). Cross-document restore now restores the PARKED live ctx when one exists (S8 bfcache: heap/DOM/timers survive, no re-run); entries with no parked ctx rebuild + re-run (disclosed fallback). Traversals chain-bounded at depth 4. |
| window.open / popups | Recorded and loaded as new session tabs (recursion depth-limited); page scripts receive an inert stub window so they do not crash. The agent stays on the opening page and can `browser_tabs` switch. |
| File downloads | `browser_download` streams to disk with sha256 and optional hash verification (hex or base64); a navigation that lands on an attachment/binary is saved and reported (path/bytes/hash) instead of parsed as a page. No malware verdict engine — that absence is reported, not hidden. |
| Video downloads | Two real lanes (`video.py`): direct media files stream through the session transport (cookies, sha256, byte cap); pages/HLS/DASH/platform URLs extract via yt-dlp run as `python -m yt_dlp` pinned to this interpreter (`webresearch[video]` extra), with metadata captured via `--print after_move:%(field)j` and the produced file hashed + size-checked post-hoc. Session cookies reach the extractor (Netscape export) for login-gated content. Policy enforced before any network work: DRM subscription services and known piracy mirrors are refused; the denylists are known-entries gates, not guarantees, and the tool contract says so. Absent yt-dlp is reported as a missing capability, never faked; no malware verdict — sha256 provided. Wired: `browser_get_video` (MCP/dispatch/HTTP) and the shell `video` command. |
| contenteditable | Detected as `editable` in both inspect and action surfaces; typing lands in textContent with input events carrying `data`/`inputType` so MutationObserver-based editors (Quill/ProseMirror) observe it. Caret/selection IS real (L7: typing inserts at the caret and replaces the active selection; `tests/test_engine_apis.py::test_typing_lands_at_caret`). Honest approximation: plain text only, no caret geometry (selection rects null), no rich-editor model. |
| Login / OTP | `browser_login` detects the wall (password role in both surfaces), fills+submits via the normal lanes, and returns an honest verdict: verified / otp_required / failed / account_locked / human_only. OTP pages (single input or split digit boxes) become checkpoints: `browser_submit_otp` fills, submits, verifies; max 3 attempts, ~10 min expiry, never guesses codes. `browser_login_state` probes without credentials. Secrets are memory-only: never persisted, never echoed in views/results. Engine never ticks "trust this device". |
| WebSocket | Hand-rolled RFC 6455 client (`engine/ws.py`, no third-party lib): sync handshake, masked client frames, text frames both ways, ping/pong and close handled; frames deliver on runtime pump passes. Binary frames are counted and skipped (disclosed gap). |
| Web Storage events | localStorage mutations broadcast `storage` StorageEvents to other same-origin tabs in the session: receiving area syncs first, then the event (key/oldValue/newValue/url/storageArea, isTrusted true). Originating tab gets no event; sessionStorage (per-tab) and cross-origin tabs never broadcast; quiet applies never echo. |
| Drag & Drop negotiation | `effectAllowed` (dragstart-only, case-insensitive, canonicalized) and `dropEffect` (negotiation-phase-only, validated against effectAllowed) drive the spec processing model: dragenter/dragover initialize dropEffect to the effectAllowed default, listeners override within the allowed set, drop+dragend carry the negotiated operation, and no drop fires when the operation is "none". Only `draggable="true"` initiates native DnD (non-draggable elements get the mouse lane). Disclosed: no text-selection drag lane; getData stays readable during dragover (no protected mode). |
| Trusted events | `Event` carries `isTrusted`; agent-driven dispatches (click/type/activate/drag/submit/press) are trusted, programmatic `el.dispatchEvent` is not. The trust mint is closure-private (`__HOST_TOKEN`, IIFE module scope — page JS sees only the global exports, so `isTrusted` is UNFORGEABLE: page `isTrusted:true`/`__trusted:true` inits are ignored; the property is non-configurable). Real propagation: capture root→target, at-target (both kinds), bubble target→root; `stopPropagation`/`stopImmediatePropagation` halt the walk; `once`/`passive`/dedupe listener options; `preventDefault` respects `cancelable` (passive listeners' preventDefault is reverted). The native click cascade is the 15-type W3C order (enter/leave non-bubbling, focus after mousedown, pointermove/mousemove, out/leave tails) with unconditional physiological dwell on event timestamps; programmatic `el.click()` fires ONLY a click event (spec). |
| DOM trust boundary | Topic 03 §1 B1/B2: every engine-made node is branded into a closure-private WeakSet at construction; the insertion seams (`appendChild`/`insertBefore`) admit only branded nodes — a Proxy wrapping a real node (different object identity) cannot enter the tree, a fake object is rejected with the spec's WebIDL TypeError. The child list lives in a closure-private WeakMap behind the spec's [SameObject] readonly `childNodes` accessor — a plain `el.childNodes = [...]` write is a silent no-op (sloppy)/TypeError (strict), exactly Chrome. The occlusion action gates call a closure-private verdict function — replacing the page-visible `global.__isElementOccluded` name cannot neuter the gates. |
| Inline `onclick=` attributes | Wired: constructor compiles `on*` attributes into listeners (minidom.js Element). |
| Canvas / iframe pixels | Canvas 2D has a REAL software raster (R1): true pixel buffer with fill/stroke/clear/Bresenham lines/midpoint circles/drawImage/put+getImageData and source-over compositing; `getImageData` returns what was actually drawn (the old seeded pseudo-noise is gone). `screenshot` (R3) embeds drawn canvases as spec-complete PNG data URLs (crc/adler verified). WebGL (R2) has a real software framebuffer: clearColor/clear fill it, drawArrays rasterizes TRIANGLES/TRIANGLE_STRIP (barycentric, clip-space, u_color uniform), readPixels returns true bottom-up bytes (RGBA/UNSIGNED_BYTE only; other combos throw). Disclosed: no GLSL compiler (flat-color rasterization), fillText uses a 5x7 glyph microfont, iframe pixels remain decomposed (never rastered). |
| SVG layout diagram | `screenshot` shell command paints the engine's computed boxes/colors/text as an SVG file (`__screenshotSVG()` in `minidom.js`; triggers its own layout pass). R3 upgrade: drawn canvases embed their TRUE pixels as spec-complete PNG data URLs (stored-block deflate, crc32/adler32); blank canvases get an honest placeholder. Top layer (R4): promoted dialogs/popovers render with their ::backdrop. Honest limits: non-canvas paint stays an approximate diagram — Latin-only text metrics, images referenced by URL not inlined. Secret hygiene: `type=hidden` inputs paint nothing; passwords paint dots only. |
| Trusted CDP input | Does not exist and must not be added. |
| Cross-origin frame messaging | Frames are fetched as separate documents; `postMessage` traffic is routed between live frame contexts and the parent (`engine/frames.py`): window messages and split MessagePort channels both directions, with a per-frame delivery cursor, port proxy materialization, and sender-identity resolution (`event.source` matches the parent's own iframe `contentWindow`). A posted STRING over a port/window lane arrives as that exact string (structured-clone contract; only the `\u0001wrsc` prefix decodes). A loaded frame fires `load` on its iframe element in the owning realm. Disclosed: obfuscated widget channel keys derived inside their own VM (e.g. reCAPTCHA's botguard-keyed anchor channel) can still decline in-VM; the reCAPTCHA v2 challenge is solved through the documented HTTP protocol lane instead. |
| reCAPTCHA v2 challenge solving | Native protocol solver (`engine/captcha.py`, `session.solve_recaptcha_v2`, MCP `browser_solve_recaptcha`): anchor → `api2/reload` (protobuf body, reason=fi) → `payload` (grid image) → per-tile crop classification by an ensemble majority of vision models → `replaceimage` for dynamic tiles → `userverify`; an embedded rresp means rejected and the loop replays with the next challenge until a passing token is issued. Verified end-to-end against a live widget: token accepted by the site's server (the AKTU ERP login redirected to the student portal). Token is never echoed, only its presence and length; site-side acceptance is the site's decision, reported honestly. |
| Fingerprint parity | **Persona-146** (Topic 01): TLS impersonation defaults to `curl_cffi` chrome146 — JA4 `t13d1516h2_8daaf6152771_d8a2da3f94cd` and H2 fp `1:65536;2:0;4:6291456;6:262144|15663105|0|m,a,s,p` MEASURED (2026-11-30, tls.peet.ws, two independent firings, byte-equal to the design's pins). UA/JS persona/client hints claim the same major (the triple-coherence contract; the measured 146 gremlin `"Not-A.Brand";v="24"`). The identity label is honest: two-emulation-stack convergence, NOT a first-party capture — **measured on BOTH stacks** (curl_cffi Python leg + wreq/BoringSSL Rust leg, both equal the pinned JA4/H2 against tls.peet.ws). The Rust lane bakes the persona as a compile-fail invariant (`persona.rs`: `TLS_CEILING=146`, `V8_DERIVED_CHROME_MAJOR=152` → `PERSONA_MAJOR` const-asserted) and stages the wreq parity client behind the `tls-parity` feature (a non-parity build REFUSES a parity selection loudly). `curl_cffi` is a REQUIRED dependency; the mid-session silent fallback to plain httpx is CLOSED — one retry on transient failures, then a typed `TransportImpersonationError` (a class-flip's cookies die clearance verification while the ledger recorded a healthy fetch). Every `FetchResult` carries `transport: impersonated|plain_httpx`. |
| Image subresources | Native lane (Python): `<img>`/`new Image()` transport through the gated fetch lane (SSRF → mixed-content → trackers; a record on every arm), true decoded dims (Pillow + hand-parse PNG/GIF/JPEG/BMP), `naturalWidth`/`naturalHeight`/`complete`/`currentSrc`, real `load`/`error` events, `loading="lazy"` defers to the intersection pass, per-URL attempt cap 2 and per-navigation cap 120 with observable `attempts-exceeded`/`image-budget` skips, same-origin images carry the jar / cross-origin images go cookieless. Rust lane: pending. |
| Page Visibility API | `document.visibilityState` ("visible" for a background-less engine), `document.hidden`, `document.hasFocus()`, `__setVisibility` host toggle dispatching a real (deduped) `visibilitychange`. Found by the Topic 05 M0 replay: a VM-probed zero-support axis before the fix. |
| Turnstile/challenge replay (M0) | Kill-switch harness (`engine/turnstile.py`): the archived Cloudflare precursor shell + orchestrate replay through the OWNED transport (`httpx.MockTransport`, sha256-pinned artifacts, default-deny egress to the mock origin, mock-sanity gate, no-progress detector, five-way abort taxonomy). First halt-list owner-classified in `research/topics/05-cloudflare-turnstile-lane/artifacts/m0-halt-list.md`: the orchestrate prelude fully executes in-engine (36 config keys, full interstitial render, glass-pane iframe), parks pre-continuation at the live-issuance boundary. Harness self-tests: `tests/test_m0_turnstile_replay.py`. |
| Injected script execution | Scripts added to the DOM at runtime via `appendChild`/`prepend` (SPA chunk injection) are detected and executed: `src` scripts are fetched and evaled, inline scripts evaled directly, ESM auto-detected for both; `DocumentFragment` children flatten per spec. (Was dead until the 2026-10-27 re-audit: the detector compared `nodeName === "SCRIPT"` against lowercase engine names.) Failures are surfaced as JS console errors. |
| ESM module translator | Real production bundles parse: regex-after-keyword detection (`return/^\d:/` no longer swallows 681 chars), line-comment cap bounds URL-string desyncs, default-only imports (`import X from "..."`) rewrite, `import.meta` replaced in real code and template interpolations via a template-aware string mask, and QuickJS Annex-B regex compatibility (`\-` → `\x2d`, `\;` `\,` dropped — `\\` preserved) for u-flagged classes. Verified against LinkedIn's 66-module graph: 0 parse failures (was 5). |
| Login submit fallback | When a page's submit control is inert in the engine (form-less React SPAs), `browser_login(submit_url=..., username_field=..., password_field=...)` POSTs credentials directly with page cookies + CSRF. Honest verdicts either way. |

Say "this needs a real browser" plainly when it is true. Do not paper over it.

## Current implementation status

### Completed & wired (uncommitted as of this audit)

| Component | Location | Tests | Status |
|---|---|---|---|
| DoshShell (terminal command surface) | `webresearch/shell.py` | `tests/test_shell.py` (738 lines, 111 dedicated passes) | ✅ Implemented, HTTP/MCP/CLI entry points connected |
| NetworkLedger + causal attachment | `telemetry.py`, session hooks | `tests/test_telemetry.py` (472 lines) | ✅ Implemented, observes every `resource_request` from pass |
| 5-stratum occlusion inspector (`__inspectLayers`) | `minidom.js:8936` | See `test_engine_apis.py` | ✅ Implemented, wired to `browser_layers` |
| Console log capture (per-realm) | `runtime.py:292,327` | In shell tests | ✅ Implemented, available via `browser_console` |
| Frame/postMessage data pipeline | `engine/frames.py`, `runtime.py` | In frame tests | ✅ Live traffic recorded & filtered by to/sender |
| Bounded control-realm `eval` | `shell.py:run_script` | In shell tests | ✅ Run JS with action/reading projection, strict limits |
| Skills registry | `shell.py:ShellStore` + SQLite | In shell tests | ✅ Save/run/delete skills with SHA-256 pinning |
| Snapshot & diff | `shell.py:snapshot/diff` | In shell tests | ✅ Evidence snapshot of controls, not VM checkpoint |
| `open`, `actions`, `act`, `net.*`, `console`, `eval`, `skill.*`, `db`, `storage`, `snapshot`/`diff`, `layers`, `frames`, `tabs`, `video`, `read`, `history`, `cookies`, `wait`, `caps`, `screenshot`, `frame.eval`, `ref`, `trace`, `watch` | `shell.py` | All commands tested | ✅ Shell commands fully connected — 117 in the Rust registry (`shell.rs` asserts `COMMANDS.len() == 117`), the Python companion (task.* and DevTools-parity commands are Rust-only — the documented asymmetry) (`webresearch/shell.py` `COMMANDS`; completeness asserted by `tests/test_phase5_commands.py::test_every_advertised_command_is_dispatchable`). The historical "55/45" counts and their cited count-assertion test were stale/phantom (the doc-drift gate now pins this). |
| Binary WebSockets (count & skip) | `engine/ws.py` | Disclosed | ❌ Implementation exists, flagged as unimplemented |
| Scoped WASM Interpreter & In-DOM Engine | `minidom.js` (in-JS interpreter, both engines) | `tests/test_wasm_minidom.py` (13 tests), `tests/test_w3_wasm_float.py` | ✅ Implemented, fuel-metered anti-tarpit, linear memory, stack/table ops, causal export telemetry. The parallel `webresearch/engine/wasm.py` interpreter was RETIRED (2026-12-05): it was imported by nothing (only its own test) and its drift against the live in-JS lane was unowned risk. |
| Native Function Cloaking | `minidom.js` (`__makeNative`, `Function.prototype.toString`) | `tests/test_stealth_cloaking.py` (6 tests) | ✅ Implemented, `[native code]` cloaking, spec-compliant name/length, CreepJS/Turnstile defense |
| **Unified SQL state DB** (history+cookies+storage+ledger) | `state_snapshots` in `shell.py` (`state_snapshots` in Rust `shell.rs`) | `tests/test_shell.py::test_state_*` + Rust shell tests | ✅ Implemented, both lanes, with `state.snapshot`/`state.diff`/`state.rollback`; diff is value-free, rollback rehydrates live jar + DOM, ledger stays append-only (disclosed). |
| **Element identity tracker** (stable refs across re-renders) | Rust `identity.rs`; Python content-identity inventory | Rust shell test, `tests/test_shell.py::test_ref_stable_survives_rerender_shift` | ✅ Implemented, both lanes. Refs are content-addressed; `ref {stable}` re-resolves across re-rendering. |
| **Causal trace stream** (action→Δ→net→console) | Rust `shell.rs` + `runtime.rs` + `network.rs`; Python `trace` | Rust `shell::test_trace_causal_network_and_console_link`; Python shell tests | ✅ Complete in both lanes: identity-keyed DOM delta + `caused_by`-linked network records + `caused_by`-linked console entries + dialogs. |
| **ActionGateway epoch-fencing & idempotency** | `shell.rs` (`act` / `action.start`), `session.rs` (`document_epoch`, `action_idempotency_cache`) | `shell::test_act_epoch_fencing_and_idempotency_key` | ✅ Implemented (`State Weave §8` / `Audit P1-04`): `expected_epoch` fences stale callers in 0.24 µs; `idempotency_key` returns cached outcome in 1.35 µs without re-executing side effects. |
| **NativeCrypto (`crypto.subtle`) & Shadow DOM `>>>` piercing** | `minidom.js`, `runtime.rs` (`ring`), `runtime.py` (`hashlib`/`hmac`) | `runtime::test_runtime_webcrypto_subtle_and_shadow_dom_piercing`, `tests/test_webcrypto_completion.py` (8 oracle tests), `runtime::test_webcrypto_ecdsa_p256_x25519_pure_js_lane_on_v8` | ✅ Implemented (`AGENTIC-VERIFY-CLASSIFY §1`): HMAC-SHA256/384/512, Ed25519, AES-128/256-GCM, PBKDF2 (capped at the OWASP 600k ceiling — honest `OperationError` above), SHA-1/256/384/512; HKDF + ChaCha20-Poly1305 (Rust host, `ring`); ECDSA P-256 (RFC 6979 deterministic nonce, IEEE P1363 output) + X25519 (RFC 7748) + `wrapKey`/`unwrapKey` (AES-GCM) + `deriveKey` + JWK/SPKI/PKCS8 import/export as a shared pure-JS BigInt lane in `minidom.js` — oracle-verified against the `cryptography` reference library on both engines. The per-origin Key Vault for `extractable: false` keys is implemented as a closure-private, per-origin store in `minidom.js`: the object carries only an opaque keyId (no `_raw` property to leak via JSON/for-in), ops resolve material at use time, and a key minted under origin A refuses to sign after the realm navigates to origin B (`tests/test_key_vault.py`); W5 structured clone carries the keyId slot; every `__load` now updates `location` truth (a real engine bug the vault's cross-origin test surfaced: realms used to keep reporting their first origin forever). Unsupported algos reject honestly with `NotSupportedError`; `#host >>> #inner` pierces open shadow roots. |
| **ACD v2 (reference toggle, frame blocks, JSON-LD expansion)** | `acd.rs`/`content.rs`, `acd.py`/`content.py` | `acd::test_acd_v2_references_frames_and_json_ld_schemas`, `tests/test_acd_coverage.py` | ✅ Implemented (`SITE-SWEEP-LIMITATIONS Tier 2`): `references=true` recovers Wikipedia/MDN reference lists; child `iframe` content projects into blocks; `Recipe`, `Article`, `Event`, `JobPosting`, `LocalBusiness`, `BreadcrumbList` project into blocks. |
| **Mutation subscription stream** (deltas, not re-reads) | host-side MutationObserver in `minidom.js` (`__wrWatch*`) + `watch` drain | Rust `test_watch_real_mutation_stream`; Python `test_watch_*` | ✅ Implemented, both lanes: after/limit/next_after, disabled retains. |
| **Capability manifest per page** ("unavailable — and why") | `caps` (Rust + Python) | Rust caps test + Python caps tests | ✅ Implemented, both lanes: live-realm counts with labeled static fallback, tabs/frames/dialogs, unavailable+why, absolute-path export. |
| rAF frame clock | `minidom.js` | tests/test_minidom_layout_upgrades.py::test_raf_* | ✅ Done (Phase 3: L8) |
| CSS transitions & keyframes | ✅ | tests/test_minidom_layout_upgrades.py | ✅ Done (Phase 4) |
| Sticky/flex-wrap/floats | ✅ | tests/test_minidom_layout_upgrades.py | ✅ Done (Phase 4) |
| **In-session DevTools agent (`assist`)** + **SSH-like attach bridge** | `dosh-browser-core/src/assist.rs`, `registry.rs`, `server.rs` (`/v1/attach` WS, `/v1/sessions`); Python `webresearch/shell.py:_assist` | Rust: `assist::*`, `registry::*`, `server::test_bridge_*`, `shell::test_assist_*`; Python: `tests/test_shell.py::test_assist_*` | ✅ Implemented & wired. `assist` runs a walkthrough over the live session (cookies/storage/`net.apis`) and synthesizes a unified cURL referencing secrets by name only. The bridge adds a session registry + a persistent WebSocket that attaches a client to one isolated live session so context persists across turns and connections do not clobber each other. Exposed via shell `assist`, MCP `browser_assist`, CLI `dosh assist`. |
| **Resident-runtime eval + live cookie jar** | `shell.rs` `eval`/`skill.run` now use `session.get_or_create_runtime`; `session.rs:current_cookies` | `shell::test_eval_state_persists_across_turns`, `shell::test_cookies_reads_live_jar` | ✅ Fixed. `eval`/`skill.run` previously rebuilt a throwaway runtime per call (empty cookie jar, no persisted JS state); they now evaluate against the tab's resident runtime so console state and `document.cookie` writes survive across turns. The `cookies` command reads the live jar (was reading stale HTTP response headers). `storage` now also reports localStorage. |
| **Phase 1 network depth (N1–N9)** | `telemetry.rs` (SSE/timing/sealed/protobuf/WS), `ws.rs` (RFC 6455), `cors.rs` (`cors_verdict`), `network.rs` (chunked stream), `shell.rs` (`net.stream/ws/cors/timing/replay/decode`, `cookies values=raw`, `gate secret_reveal`); Python mirror in `webresearch/{telemetry,shell}.py`, `engine/{runtime,ws}.py`, `minidom.js` (stack hint) | Rust: `telemetry::*`, `shell::test_watch*`-adjacent net tests; Python: `tests/test_telemetry.py`, `tests/test_shell.py` | ✅ Implemented, both lanes. Live streams (SSE with arrival stamps), WS frames (text+b64 binary, direction+opcode), CORS verdicts, measured ttfb/duration (DNS/connect disclosed unmeasured), audited replay + secret reveal (sealed in-memory evidence, 256 KiB cap, `RevealAudit` log), structural protobuf decode, parameterized body caps with honest truncation, sanitized initiator stacks. |
| **Phase 2 state manipulation (S1–S3, S9)** | `shell.rs`/`webresearch/shell.py` (`state_snapshots` table + `state.snapshot/diff/rollback`), `identity.rs` + `Target.selector` + `actions.rs::_css_path`, `minidom.js` (`__wrWatch*`, `__lastActionError` honesty), `session.rs` (`click`/`type_text` selector resolution, `fork` document materialization) | `shell::test_state_snapshot_diff_rollback_roundtrip`, `shell::test_watch_real_mutation_stream`, `shell::test_stable_identity_survives_rerender_shift`, `shell::test_act_resolves_css_selector_not_content_hash`, `shell::test_caps_manifest_live_counts_and_honest_unavailable`; Python: `test_state_*`, `test_ref_stable_survives_rerender_shift` | ✅ Implemented, both lanes. Unified state DB (DOM + live cookie jar + storage + history + ledger view); value-free structural diff; rollback rehydrates the live runtime and jar (ledger append-only, disclosed). Stable content-addressed refs survive re-renders in both lanes. `watch` is a real host-side MutationObserver drain (after/limit/next_after). `caps` is a live per-page available/unavailable+why manifest. |
| **Skillion Kernel & WAASM Host ABI** | `dosh-browser-core/src/skillion.rs`, `doshgentv8/core/src/lib.rs` (`__toWasmBufferSource`, `globalThis.waasm`) | `skillion::tests::*`, `doshgentv8-core::tests::test_waasm_arraybuffer_marshalling_and_linear_memory_syscalls` | ✅ Implemented as Rust/JS host-layer integration over stock `v8` 152.2.0 (`DOSH-SKILLION-ARCHITECTURE.md`): manifest/loader/registry (`skillions`, `skillion_kv`, `skillion_audit` SQLite tables), `js`/`wasm`/`proc` runners, capability broker, Ed25519 signature check, `image.decode` (`image` crate), `design.harvest` example. (C++ V8 Liftoff patches in `doshgentv8/base/` remain uncompiled Branch B source patches.) |
| **Live DOM ↔ Parena Mutation Mirror** | `doshgentv8/core/src/parena.rs` (`sync_from_nodes`), `lib.rs` (`dosh.parenaSync`) | `parena::tests::test_parena_live_mutation_mirror_and_rewind`, `lib::tests::test_parena_live_dom_sync_and_checkpoint_rewind_in_engine` | ✅ Implemented: post-mutation DOM syncs into Parena SoA columns in-place while logging dirty-diff ranges so pre-mutation checkpoints remain rewindable. |
| **Anti-Bot Conformance, Native DataDome & Attestation** | `minidom.js` (10-step W3C pointer+mouse cascade), `dosh-browser-core/src/{datadome,attestation}.rs`, `webresearch/attestation.py` | `datadome::tests::*`, `attestation::tests::*`, `tests/test_datadome.py`, `tests/test_phase5_integration.py` | ✅ Implemented: 10-step W3C PointerEvents + MouseEvents cascade with physiological dwell, native DataDome child-frame Bézier slider solver, W3C Private State Tokens (RFC 9577), Active Human-Handshake Checkpoint Protocol. |
| **Site-as-SDK & Agent-Native Modes** | `dosh-browser-core/src/{sdk,step,cost,contract,research}.rs`, `webresearch/{sdk,step,cost,contract,research}.py` | `sdk::*`, `step::*`, `cost::*`, `contract::*`, `research::*`, `tests/test_phase5_integration.py` | ✅ Implemented: `sdk.compile/list/call`, `step` (RL/eval step API), `read diff=true` (diff-first block hash reading), `cost` / `cost.record`, `contract.assert`, and `research.{plan,checkpoint,resume,track}`. |

### Not yet invented / explicitly out of scope
- **OS shell** — never build one; this is a browser terminal, not a POSIX shell.
- **Full WASM engine** — only for opcodes required by real challenge modules.
- **Workers as threads** — single-threaded emulation is the intended substrate.
- **bfcache** — LANDED (S8): parked live ctx restores on back/forward (heap/DOM/timers survive, no re-run); the no-parked-ctx rebuild fallback is disclosed. Kept here only to note the earlier stale row said "rebuild, not live heap".

---

## Required Inventions Roadmap

### Legend
- **Status**: `UNAVENGED` (not implemented), `WIRE` (built but not connected), `BUILD` (partial but needs hard work)
- **Priority**: `P0` (foundational), `P1` (major capability), `P2` (important), `P3` (polish)

### Layer 0 — Transport & Network
| Invention | Current State | Status |
|---|---|---|
| Fingerprint parity (JA3/JA4, Sec-Fetch, CH-UA, navigator block) | `fetch.py` implementation | ✅ HAVE |
| Causally-linked network ledger (action→pass→request) | `telemetry.rs` / `network.rs` + `telemetry.py` (`caused_by` propagated) | ✅ DONE — `shell::test_trace_causal_network_and_console_link` |
| Request rule engine (mock/block/redirect) | Consumed at `network.rs:215`, `runtime.rs:530`, `runtime.py:611` | ✅ DONE — both lanes enforce `net.rule` mock/block/redirect |
| Cookie/site-data partitioning model (third-party isolation) | ✅ Double-keyed (top_site, frame_origin) partitioned jars + storage keys (S6) | ✅ DONE (Phase 8) — `tests/test_s6_partitioning.py` |

### Layer 1 — Document & Runtime
| Invention | Current State | Status |
|---|---|---|
| HTML→DOM with script ordering, mutated-document truth | `minidom.js` | ✅ HAVE |
| ESM module graph translator (66-module LinkedIn graph verified) | `engine/modules.py` | ✅ HAVE |
| Runtime-injected script execution | `runtime.py` | ✅ HAVE |
| **Scoped WASM interpreter** (opcode subset real challenge modules use + hermetic tests) | `minidom.js` (in-JS; the Python-side parallel interpreter was retired 2026-12-05) | ✅ HAVE |
| **WASM float + extended opcodes (W3)** — f32/f64 consts/arith/compare/memory/conversions at spec opcodes; i64 ops on the i32-approximated lane (disclosed); fuel metering unchanged | `minidom.js` WASM engine | ✅ DONE (Phase 5) — `tests/test_w3_wasm_float.py` |
| WebSocket binary frames | Counted & skipped in the page realm | `INVENT` — text frames deliver to JS; binary frames are recorded/counted with base64 evidence but not delivered to page scripts (disclosed in `caps`). The agent-side Rust WS client (`ws.rs`) DOES exchange binary frames (tested). |
| Worker substrate decision: real threads vs honest single-thread emulation with real message queues | ✅ DECIDED + IMPLEMENTED: single-threaded child realms (Worker/SharedWorker) with real message queues pumped by `__drainTimers` (W1) | ✅ DONE (Phase 5) — `tests/test_minidom_layout_upgrades.py` -k worker |
| Service worker real execution (SW JS runs, navigation intercepted) | ✅ SW script runs in a ServiceWorkerGlobalScope realm; in-scope `fetch()` routes through `event.respondWith` (W2) | ✅ DONE (Phase 5) — `tests/test_w2_service_worker.py` |
| **Element identity tracker** — stable refs surviving re-renders | `identity.rs` (Rust) / content-identity inventory (Python) | ✅ HAVE |

### Layer 2 — Layout, Geometry, Text
| Invention | Current State | Status |
|---|---|---|
| Block-flow + flex + grid + per-element overflow scrolling | `minidom.js` | ✅ HAVE |
| Sticky → flex-wrap distribution → floats → bidi | Layout engine | ✅ DONE (Phase 4) |
| Text metrics upgrade (real advance tables, shaping-lite) | Proportional advance + kern pairs | ✅ DONE (Phase 4: L5) |
| Caret + selection model (editors, selection DnD) | Plain text only | `INVENT` |
| Real rAF frame clock | `minidom.js` `__rafQueue` (L8) | ✅ HAVE — real frame clock; transitions/keyframes run on it (`tests/test_minidom_layout_upgrades.py::test_raf_*`) |
| CSS transitions/keyframes timing engine | Frame-clock timing engine | ✅ DONE (Phase 4: L9) |
| **Occlusion-gated clicks** — inspector exists, clicks bypass collision | `__inspectLayers` built, clicks unapproved | `WIRE + INVENT gate` |
| Canvas 2D software raster (R1) + pixel screenshot (R3) | ✅ True-pixel raster (fill/stroke/clear/lines/arcs/drawImage/put+get ImageData, source-over) + spec-complete PNG embed in `screenshot` | ✅ DONE (Phase 6) — `tests/test_r1_canvas_raster.py`, `tests/test_r3_pixel_screenshot.py` |
| WebGL software path (R2) | ✅ Real framebuffer: clearColor/clear fill, drawArrays triangle rasterization (clip-space, u_color), true bottom-up readPixels; no GLSL (flat-color, disclosed) | ✅ DONE (Phase 6) — `tests/test_r2_webgl_software.py` |
| Paint stack / top layer / ::backdrop (R4) | ✅ Document top layer for showModal/popovers with real backdrop boxes + inspector TOP_LAYER/BACKDROPS strata | ✅ DONE (Phase 6) — `tests/test_r4_top_layer.py` |
| Web Audio graph rendering (M1) | ✅ OfflineAudioContext renders the real graph (true samples, gain, summing, sine oscillators); decode honest-silent | ✅ DONE (Phase 6) — `tests/test_m1_web_audio.py` |
| MediaStream/capture + MediaRecorder (M2) | ✅ Real track lifecycle, getUserMedia, canvas captureStream binding, structured webm recorder (content honest-silent) | ✅ DONE (Phase 6) — `tests/test_m2_media_capture.py` |
| Download malware verdict (M6) | ✅ Pluggable scanner hook: builtin EICAR/exe-magic heuristics + external registry, honest per-download verdicts | ✅ DONE (Phase 6) — `tests/test_m6_malware_verdict.py` |

### Layer 3 — Session & State
| Invention | Current State | Status |
|---|---|---|
| Multi-tab history, live same-doc traversal, stored documents | `session.py` | ✅ HAVE |
| Dialogs, uploads, downloads, named keys, WS text | `shell.py` commands | ✅ HAVE |
| IndexedDB store + per-pass drain | ✅ Full semantics: real indexes, key-ordered cursors, add() ConstraintError, abort() rollback, onupgradeneeded (S10) | ✅ DONE (Phase 8) — `tests/test_s10_indexeddb.py` |
| localStorage/sessionStorage + cross-tab storage events | `runtime.py` | ✅ HAVE |
| **Unified SQL state DB** (history+cookies+storage+ledger) with snapshots/diffs/rollbacks | `state_snapshots` + `state.snapshot/diff/rollback` (both lanes) | ✅ HAVE |
| **Deterministic replay engine** (ledger + snapshots + seeds) | ✅ Ordered step log + seeded transports + per-step DOM comparison (S7) | ✅ DONE (Phase 8) — `tests/test_s7_deterministic_replay.py` |
| bfcache parity | ✅ Parked live ctx restores on back/forward (heap/DOM/timers survive, no re-run); rebuild fallback disclosed (S8) | ✅ DONE (Phase 8) — `tests/test_s8_bfcache.py` |

### Layer 4 — Adversarial Robustness
| Invention | Current State | Status |
|---|---|---|
| Tracker graph + surrogates + hash-pinned remote lists | `engine/trackers.py` | ✅ HAVE |
| Challenge solvers (captcha family, DataDome, CT, OTP) | `engine/captcha.py`, `session.solve_*` | ✅ HAVE, keep upgrading |
| Bot-guard handshake (postMessage port lane) | Verified in tests | ✅ HAVE |
| Honeypot/decoy detection | `__inspectLayers` | `BUILT, WIRE` |
| Human timing model, generalized beyond login | `runtime.py` mimics delays | `HAVE → EXTEND` |

### Layer 5 — Agent-Native Projections *(the differentiator — nobody else can build these)*
| Invention | Current State | Status |
|---|---|---|
| Reading projection (layout-aware) | `content.py` | ✅ HAVE, upgrade |
| Action surface: complete inventory, labels, honest coverage | `shell.py` inventory | ✅ HAVE, upgrade w/ identity refs |
| Per-realm console tool (parent + every frame) | `runtime.py:console`, `session.rs:drain_runtime_telemetry`, `shell.console` | ✅ DONE — both lanes drain live realm console w/ `caused_by` |
| **Multi-realm eval** (run JS in a chosen frame's context) | `frame.eval` (`session.rs:get_or_create_frame_runtime`, `shell.py`) | ✅ DONE — `shell::test_heap_live_measured_and_frame_eval_child_realm` |
| Frame/postMessage debugger projection (lanes, addressing, bodies) | `frames.rs`, `frames.py`, `runtime.py` | ✅ DONE — live child frame realms + postMessage routing |
| **Causal trace**: action → DOM delta → network → console | `trace` command (both lanes) | ✅ DONE — `shell::test_trace_causal_network_and_console_link` |
| **Mutation subscription stream** (deltas instead of re-reads) | `watch` over host-side `__wrWatch*` MutationObserver (both lanes) | ✅ HAVE |
| Capability manifest per page ("unavailable — and why", formalized) | `caps` (both lanes) | ✅ HAVE |
| **Skills registry** (persistent site procedures across sessions) | `shell.py:ShellStore` + SQLite (Python) / `shell.rs` skills + `skillion.rs` (Rust) | ✅ HAVE — save/run/delete with SHA-256 pinning, origin scoping, `allow_actions` arming (both lanes) |
| DoshShell terminal as thin projection over all of the above | `shell.py` | `INVENT` (last, thinnest) |

### Layer 6 — Interfaces
MCP server, CLI, HTTP API: `tools.py`, `dispatch.py`, `mcp.py`, `cli.py` - **HAVE**. Keep tool contract stable across upgrades.

---

## Engineering rules learned the hard way

These cost real debugging time. Please don't rediscover them.

**Never assert on a substring of a whole page.** `assert "clicked" in html`
passes when the string occurs in a script or an attribute, whether or not the
code ran. Read the specific element's content. This produced a genuinely false
passing test here.

**Match CSS class tokens exactly, never by substring.** `slider` is a prefix of
`sliderContainer`, `sliderMask`, `sliderbg` and `sliderIcon`. Substring matching
turns one slider handle into six phantom controls.

**Prefer visible text over machine identifiers when labelling a control.**
`<button id="go">Go</button>` is labelled `Go`, not `go`. Check `aria-label`,
`title`, `alt`, `placeholder`, then text; only then `name`/`value`/`id`.

**Never drop controls silently.** If a budget hides part of the action surface,
say how many. The agent cannot plan against a surface whose shape it cannot see.
`actions.py` reports `ACTIONS: 244 of 245 (complete)` for this reason.

**Reading a page and driving a page need different filters.**
`content.py`'s `inside_chrome()` correctly drops nav/footer when you want an
article, and would be wrong for driving a page — "Open menu" and breadcrumbs are
exactly what an agent needs. Do not reuse the reading filter for the action
surface.

**Escape CSS identifiers.** Tailwind emits `lg:tw-flex` and `tw-flex[2]`; unescaped
they produce selectors the engine rejects.

**Copy every field from an event's `init` object.** `Event` dropping `clientX`
made every drag arrive as a click at `(0,0)`.

**Don't toggle twice.** `Element.click()` already flips checkbox state. Setting
`checked` in addition lands you back where you started.

**Make tests hermetic.** `settings.load_dotenv()` uses `setdefault`, so a test
that clears an env var gets it repopulated from `.env` on the next call. Patch
`load_dotenv` in tests that assert on configuration.

## Commit policy (binding for every agent working in this repository)

This is a public project. Commit messages must contain ONLY the change
description — **never** any AI-tool attribution: no `Co-Authored-By:`
trailers naming any AI tool or agent, no "Generated by ..." lines, no
bot signatures in author, committer, or message fields. The contributor
list on GitHub must show human identities only. Any agent that adds such
a trailer is violating the repo owner's explicit instruction.

## Secrets

Secrets live in `.env` only, which is gitignored. Never write a key into source,
a test, a doc, or a commit. `.env.example` documents the variable names with
empty values.

## Secrets and providers

`settings.py` holds the model registry. `FAMILIES` maps a family to an
`api_key_env` and `base_url_env`; `MODELS` maps a registry `id` to a wire
`model`. These differ whenever an endpoint names its own deployments — `--model
pool-auto` sends `auto`. Keep them separate.

For an OpenAI-compatible pool, both `OPENAI_COMPAT_BASE_URL` and
`OPENAI_COMPAT_API_KEY` are required. The registry deliberately refuses to guess
a host from a key, because a wrong guess surfaces as a 401 that looks like a bad
key.

## Verifying a change

```bash
.venv/bin/python -m pytest tests/ -q     # full suite
.venv/bin/python -m webresearch models   # what is configured
```

Some tests self-skip when an optional dependency is absent; read the skip
reason before assuming coverage.

Test against **real captured markup**, not only hand-written HTML. Hand-written
fixtures only prove the assumptions you already had. `testhtml/test1.html` is a
captured page (205 links, 14 buttons, Nuxt/Vue) and found several real bugs that
invented HTML never would have.

## Reporting results

State what was verified and how. If something did not work, say so plainly and
show the evidence. Distinguish "the drag executed" from "the captcha passed" —
they are very different claims, and conflating them is how a false success gets
reported.