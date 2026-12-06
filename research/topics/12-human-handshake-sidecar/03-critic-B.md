# Critique B — human-handshake-sidecar (v1)

Critic B (feasibility/engineering). Every attack below was verified against the code this turn (file:line from my own greps and 50–120-line reads; `research_repos/` untouched; repo read-only except this file). The proposal's core lane compositions survived my re-verification — but the **change list is under-scoped in four places**, one **design decision is load-bearing and undecided**, and two of the proposal's own predicted v1 outcomes **do not hold as written**.

---

## Attacks

### Attack 1 — D2 confirmed in BOTH lanes; the route is small, but three sizing facts are missing from the change list

**Claim under attack.** Research D2: "`verify_clearance` … is unreachable from the shell/bridge surface" and "The sidecar needs `attestation.verify {url}` for state 5" (02-research.md, Discovery D2 / H3 table row 5). Proposal H1 feasibility: "~1 PR of moderate size (server route + 4 bridge commands + static bundle + tests; attestation.rs gains nonce minting ~10 lines)."

**Attack.** I confirm the absence — and I confirm the addition is genuinely small — but the proposal's PR-size estimate omits the route's own decision points, and the two lanes have *divergent verification semantics* that the sidecar's state 5 must reconcile.

**Evidence.**
- Rust: `COMMANDS` (shell.rs:25-180) lists `attestation.inspect`, `attestation.handshake`, `attestation.resume` (shell.rs:123-125 region) and the dispatch arms exist only for those three (shell.rs:2524-2542). No `attestation.verify` arm. `verify_clearance` exists only as `pub async fn verify_clearance(session: &mut Session, url: &str) -> Value` (attestation.rs:616).
- Python: `webresearch/shell.py` COMMANDS dict has only the same three (shell.py:103-105); dispatch arms at shell.py:1565-1590 — also no verify route.
- Sizing, verified: `execute_command` is `pub async fn execute_command(command, args, session: &mut Session, store: &ShellStore)` (shell.rs:537-542) — async with `&mut Session`, a direct fit for `verify_clearance`; ~10–25 lines per lane (match arm + COMMANDS entry + Python parity arm). No epoch/fence interaction: `verify_clearance` touches neither `document_epoch` nor `active_handshake` (attestation.rs:616-650); it is a pure transport probe.
- The vault read is coherent — I tried to break it and could not: `resume_handshake` ingests via `session.set_cookie` (attestation.rs:572-590) → `network.set_cookie` → `cookie_jar.add_cookie_str` (session.rs:570-571; network.rs:209-211), and the reqwest clients are built with `.cookie_provider(Arc::clone(&cookie_jar))` (network.rs:159-170), so the probe rides the same jar the ingestion wrote. The `verify_clearance` unit tests (attestation.rs:881-895: 403→`still_blocked`, 200→`clearance_effective`, ""→error) and the handshake-flow tests (:736-804, incl. "rejected resumes must not clear the handshake" :785) are untouched by an additive route.
- **Missing sizing fact 1 — URL sourcing.** `HandshakeCheckpoint` already carries the guarded `url` (attestation.rs:48). A bridge-reachable `attestation.verify` that accepts an *arbitrary* caller URL is a new status-oracle lane through the session's live cookie jar (returns `http_status` + `final_url` only — attestation.rs:639-642 — so it is a body-less oracle, but an oracle nonetheless). The route should source the URL from `active_handshake.url` when a handshake is live and require an explicit argument otherwise, with the oracle disclosed.
- **Missing sizing fact 2 — lane divergence.** The Python lane's only verification is `resume{probe:true}`: a full page `goto` + `detect_wall` on the HTML (shell.py:1580-1590). The Rust function is a direct transport fetch with status-derived verdicts (attestation.rs:622-650). Two different "verified" semantics across the two lanes is the audit's P-series docs-drift class reproduced inside the new feature; the sidecar must name one canonical semantics.
- **Missing sizing fact 3 — three drifted strings, not two.** Beyond the `what_next` strings at attestation.rs:378 and :608 ("attestation verify_clearance" — a command that does not exist in either lane), the handshake yield's own `what_next` instructs `attestation {"action":"resume",...}` (attestation.rs:502) — there is no action-dispatch; the real command is `attestation.resume` with args. An operator following the engine's own advice hits "unknown command" in three places, not two.

**Severity: MINOR** (route addition itself; the divergence and URL-sourcing decisions must be pinned before implementation but do not threaten the architecture).

---

### Attack 2 — H4's `handshakes` table cannot survive restart in the sidecar's own deployment mode: the server runs an IN-MEMORY store

**Claim under attack.** Proposal H4: "persist the `HandshakeCheckpoint` record … in a `handshakes` table keyed by `checkpoint_id`; on session load, a surviving handshake re-arms the frozen state … resume works across restarts" (01-proposal.md H4); "Effort: small-medium (one command + one table + a re-arm path)."

**Attack.** The attach WS — and therefore the sidecar — exists **only in `server`/`serve` mode**, and serve mode constructs `ShellStore::new(None)` = **in-memory SQLite**. There is no `--database` flag for serve. The table dies with the process. The restart-survival story is unimplementable in the target deployment without first adding persistent-store support to serve mode — scope neither the proposal nor the research counted.

**Evidence.**
- `dosh.rs` serve arm: `let store = dosh_browser_core::shell::ShellStore::new(None)` (dosh.rs:407), then `AppState::new(store)` (dosh.rs:408) and axum serve (dosh.rs:413). `ShellStore::new(None)` opens `Connection::open_in_memory` (shell.rs:152-155 region, `new(path: Option<PathBuf>)`: `None => Connection::open_in_memory()`).
- Only the `shell` CLI arm accepts `--database` (dosh.rs:287-289). `mcp` and `assist` also use `new(None)` (dosh.rs:273-274, :418).
- Consequence chain: in serve mode every `cp_hs_*` "durable" checkpoint is already in-memory only; the proposal's H4 premise ("the `cp_hs_*` checkpoint row survives" restart) is false in the only mode that has a sidecar. The fix needs: a serve-mode DB path flag, store lifetime beyond the process, and a re-arm ceremony — since sessions are also ephemeral (see Attack 3), there is no "session load" event to hook.

**Severity: BLOCKER** (for H4's restart-survival claim as scoped; the fix — serve-mode persistent store — is buildable, but it is new scope that must be in the change list or H4 must honestly cut restart-survival from v1).

---

### Attack 3 — the table's keying inherits a live cross-session collision: `cp_hs_<epoch>_<parena>` + `INSERT OR REPLACE`

**Claim under attack.** Proposal H4: "a `handshakes` table keyed by `checkpoint_id`"; research H4: "the fix … is correctly sized — keyed by `checkpoint_id`."

**Attack.** `checkpoint_id` is not unique across sessions: every session starts at `document_epoch: 1` and the parena counter is per-engine (per-session). Two sessions in one serve process can mint the **same** `cp_hs_1_1`, and `save_checkpoint` is `INSERT OR REPLACE` — the second freeze silently destroys the first session's durable checkpoint. A handshakes table keyed by `checkpoint_id` alone inherits the collision. Worse: the "plain serializable struct" the proposal wants to persist **carries no session identity at all**, so even a correct table cannot re-associate a freeze with its session after restart.

**Evidence.**
- `cp_id = format!("cp_hs_{}_{}", session.document_epoch, parena_cp_id.max(1))` (attestation.rs:465). `document_epoch: 1` at init (session.rs:269); parena ids come from the per-runtime engine counter `checkpoint_parena()` (runtime.rs:1406-1408).
- One store per process shared by all registry sessions: serve builds one `ShellStore` + `AppState` (dosh.rs:407-408); the registry holds `HashMap<String, Arc<SessionSlot>>` of many concurrent sessions (registry.rs:49-59).
- `save_checkpoint` executes `INSERT OR REPLACE INTO checkpoints (id, …)` keyed on `id TEXT PRIMARY KEY` (shell.rs:377-382; schema at shell.rs:160-165). Second writer wins silently.
- `HandshakeCheckpoint` fields (attestation.rs:44-54): `checkpoint_id, parena_checkpoint_id, origin, url, wall_kind, locked_epoch, frozen_clock_ms, created_at, mirror_uri` — **no session_id, no tab_id.** The checkpoints table itself stores `tab_id` (shell.rs:163) — the new table should too, or key on `(session_id, checkpoint_id)`.
- Topic-08 cross-reference: "per-session capability tokens minted at session creation" (08-brief, line 15) presumes persisted session records; none exist (no sessions table in the schema, shell.rs:146-181). Topic-04 cross-reference: the checkpoints/handshakes rows store cookies as a **flat name→value map** (`current_cookies() -> HashMap<String,String>`, session.rs:552; save_checkpoint shell.rs:361-385) while topic 04's model is double-keyed `(top_site, frame_origin)` jars (04-brief line 9) — the new table needs a format version or it becomes topic 04's migration hazard.

**Severity: MAJOR** (pre-existing latent bug in `checkpoints`; becomes a correctness bug the moment concurrent frozen sessions exist — exactly the topic-09 future the proposal cites).

---

### Attack 4 — re-arm is under-specified: the epoch fence breaks and `restore` pumps

**Claim under attack.** Proposal H4: "a surviving handshake re-arms the frozen state (`virtual_clock_ms`, epoch) so `resume` works across restarts."

**Attack.** After restart, the re-arm path necessarily goes through `restore(cp_hs_*)`, which **bumps** `document_epoch` (+1) and calls `load_document`, which **pumps the runtime's timer queue** — both contradict the stored `locked_epoch` and the freeze contract unless explicitly reconciled. Neither document specifies the reconciliation.

**Evidence.**
- `restore` arm: rehydrates html/url/cookies/history, re-loads the resident runtime, then `session.document_epoch = session.document_epoch.saturating_add(1)` (shell.rs:1201). Post-restore epoch = `locked_epoch + 1`.
- `resume_handshake` checks only the checkpoint-id (attestation.rs:553-561) — so resume itself still works — but the **act lane's** `expected_epoch` fence (shell.rs:643-652) will refuse every sidecar solve that passes the re-armed record's stale `locked_epoch` ("stale_epoch: expected document_epoch N, but current is N+1", shell.rs:645-649).
- `load_document` (runtime.rs:846) runs `MAX_TIMER_PASSES` of `__drainTimers()` plus `__advanceTimerClock(100)` ×4 + `__notifyIntersections()` (runtime.rs:890-910) — i.e., the re-arm path itself advances the very timer clock the freeze was supposed to pin (D3: engine clock ≠ `__timerNow`, minidom.js:4433, :4555-4558). Acceptable *if* it happens before re-freezing — but that ordering must be specified, and only attestation.rs:448 and the `clock` command ever set the freeze (research's own grep).

**Severity: MAJOR** (the "one table + re-arm path" effort estimate hides at least three specified-order state transitions: restore → epoch reconcile → re-freeze → re-arm record).

---

### Attack 5 — crash-mid-handshake recovery states: the design has no zombie-handshake transition, and double-initiate is unguarded

**Claim under attack.** Proposal H4: "`human_abandoned` does NOT destroy the handshake … A human arriving later can still `attestation resume`"; research H4 verdict "PROVEN (persistence gap real)."

**Attack.** Deriving the crash-state machine exposes two transitions with **no detection site**: (i) crash *after* `resume_handshake` but before any durable marker → the persisted handshake row still says "active" → a later re-arm resurrects a **zombie freeze** over a session that already resumed; (ii) a second `attestation.handshake` while one is active **silently replaces** the record mid-solve — the operator's pasted nonce and the sidecar's `checkpoint_id` go stale with no refusal at initiate time.

**Evidence.**
- `resume_handshake` writes to **no store at all** (attestation.rs:542-610: memory-only mutation; the only SQLite touch in the handshake family is `store.save_checkpoint` at initiate, attestation.rs:467-477). There is no delete/mark-resumed site to crash between — there is *no site at all*, which is the bug: the table needs a `state` column (`active|resumed|abandoned`) or a same-transaction delete-on-resume.
- `initiate_handshake` has **no `active_handshake` guard**: it reads the url/title, freezes (keeping an already-frozen clock via `unwrap_or_else`, attestation.rs:441-445), checkpoints, and overwrites `session.active_handshake = Some(record)` (attestation.rs:490) unconditionally. Detection of the replaced handshake happens only at resume mismatch (attestation.rs:553-561) — after the human already burned attention.
- Recovery states (derived, for the record): (a) crash after initiate, before solve → cp row + handshakes row survive (if Attack 2 is fixed); recovery = attach session → `restore(cp_hs_*)` → reconcile epoch → re-freeze → re-arm (nonce re-read from the row); (b) crash mid-solve → act frames are one-at-a-time per connection (server.rs:291-315) but shared multi-attach means a solve may have landed while the record says `locked_epoch` — resume still works (id-only check), the mirror must re-serialize before showing state; (c) crash after resume → zombie (above); (d) double-initiate → silent replacement (above).
- The nonce is a secret at rest: if the handshakes row stores it in plaintext, any local DB reader can consent-proxy. `sha2` is already a dependency (Cargo.toml) — store a hash.

**Severity: MAJOR** (state-machine holes; each fix is small, but none is in the change list).

---

### Attack 6 — the v1 mirror has a staleness trap: `tab.html` only refreshes via the pump, and the pump violates the freeze

**Claim under attack.** Proposal H1: "`mirror.frame` (returns the current projection — pre-raster: the `__screenshotSVG()` diagram … plus the ACD action surface … Poll at ~1 fps gated on the mutation stream"; predicted outcome: "works TODAY … for the dominant interactive-challenge class (checkbox/button challenges)."

**Attack.** As specified, `mirror.frame` composes two data sources with **different freshness**: the SVG eval reads the *live* runtime, but the ACD action list is parsed from `tab.html`, and `tab.html` is only refreshed by the `wait` pump's `rt.serialize()` (or a navigation). During a pump-freeze, after the human's first click mutates the live DOM, the ACD list is **stale** — newly-rendered controls (Turnstile's second-stage "verify" button, a follow-on image grid) do not exist in the action list, so the human cannot click what appeared. The multi-step solve — the core UX — silently targets a phantom list. The research's counterexample 3 names "serialize/extract_actions" as the pump-free read but misses that the *ordering* (serialize → extract) is load-bearing and absent from the proposal.

**Evidence.**
- `extract_actions(html, …)` parses a static HTML string (actions.rs:217-219); `session.click` resolves refs against `tab.html` (session.rs:978-980: `let html = tab.html.clone()`).
- The only `tab.html` refresh sites are the `wait` pump (`rt.serialize()` → `session.current_tab_mut().html = serialized`, shell.rs:1563-1567, guarded by `__advanceTimerClock(50); __drainTimers()` at :1560-1562) and navigation. The pump advances `__timerNow` **unconditionally** (minidom.js:4555-4558) — the research's D3 — so mirror polling via `wait` would fire "frozen" timers and inflate virtual time ~2× wall-clock (their counterexample 3, confirmed).
- Therefore `mirror.frame` MUST be specified as: `rt.serialize()` → update `tab.html` → `extract_actions` + `__screenshotSVG()` eval — a serialize-first read path. None of the proposal, the research's H1, or the change list states it. Cost consequence: per-poll CPU = serialize + layout + SVG generation (below), not "serialize + parse ≈ ms-class."

**Severity: BLOCKER** (the stated v1 predicted outcome — interactive challenges solved today — does not hold as designed; the fix is small but must be in the design).

---

### Attack 7 — the sidecar cannot "just call `screenshot`": the command writes to disk, and the SVG carries page-controlled text

**Claim under attack.** Proposal H1 data sources: "`screenshot` → `__screenshotSVG()` against the live resident runtime (shell.rs:1743-1766)" presented as an existing, sidecar-usable surface.

**Attack.** Three engineering facts contradict "existing surface": (a) the `screenshot` arm **writes the SVG to a file** and returns `{path, bytes}` — a browser page at `http://127.0.0.1` cannot read `/tmp/dosh-screenshot-*.svg`; (b) `__screenshotSVG` runs a **full layout pass** per call, which the bandwidth math never priced; (c) the SVG embeds **attacker-influenced page text and canvas PNG data URLs**, so "engine-generated markup" is not an XSS-safe claim — the proposal's mitigation ("sanitized to engine-generated markup only") conflates engine-*structured* with escaped.

**Evidence.**
- Return path: `std::fs::write(&path, &svg)` then `{"path": …, "bytes": …}` (shell.rs:1766-1771). The result carries a filesystem path, not the SVG.
- Layout cost: `__screenshotSVG` opens with `try { __ensureLayout(doc); }` (minidom.js:13315-13317) "so the diagram never depends on some other API having laid the page out first" — every mirror.frame pays a layout pass + `__collectStyleRules` + full-box serialization. The proposal's H1 math assumed "100 KB SVG … serialize + parse ≈ ms-class" without the layout term.
- Size inflation on exactly the target pages: the arm's own note says "drawn canvases embedded as PNG data URLs" (shell.rs:1770) — Turnstile-class challenges are canvas-rendered, so the SVG for the *challenge page class this topic exists for* can be dominated by base64 PNG blobs, far past the assumed 100 KB. Must-measure, not assume.
- XSS surface: the SVG is engine-*generated* but its text nodes and attribute values derive from page content; a hostile page can plant `"><script>` or `onload=` in text that survives into the SVG string. If the bundle injects it via `innerHTML`, that is script execution in the sidecar origin — which, pre-topic-08, is the origin that can drive the WS. The design must specify rendering as an image (`<img src="data:image/svg+xml;…">`) or a strict tag/attr allowlist sanitizer — "strict CSP" alone does not neutralize `innerHTML` injection of event-handler attributes under many CSP configurations.
- Also new code, not existing: the router has no static/HTML route today (server.rs:81-92: health, tools, invoke, read, search, ask, sessions, attach) — `GET /v1/sidecar` plus the inline-SVG `mirror.frame` command are both additions (embeddable via `include_str!`, no new deps — verified Cargo.toml has axum with the needed features and no serving gap).

**Severity: MAJOR** (transport + cost honesty + a concrete XSS vector in the one web surface the design adds).

---

### Attack 8 — the spec's own challenge classes need the cross-origin frame lane, which the v1 ACD story does not cover — and first-touch of a frame realm pumps during the freeze

**Claim under attack.** Proposal H1 predicted outcome (checkbox challenges work via ACD refs); research counterexample 9: cross-origin child frames "not yet a verified blocker."

**Attack.** For the spec's named classes this is not an edge — it is the primary path. Turnstile renders its checkbox inside a cross-origin `challenges.cloudflare.com` iframe. `extract_actions` parses the **main document's** HTML: the iframe is listed as a target element (actions.rs:223 selector includes `iframe`), but clicking the iframe *element* dispatches a click in the **parent realm** — the checkbox inside the frame is unreachable by any main-document ref. Additionally, the first `mirror.frame` that touches a child frame calls `get_or_create_frame_runtime`, whose creation path runs the frame's scripts (`run_scripts`, session.rs:1549-1551) and — through the load/run path — advances the frame realm's timer queue, during the "freeze."

**Evidence.**
- Frame runtime creation: `get_or_create_frame_runtime` (session.rs:1497) → new `Runtime` (session.rs:1535-1537) → `configure_runtime` re-pins the frozen engine clock (session.rs:317-319 — good, verified) → `rt.run_scripts(&matched.html, &matched.url)` (session.rs:1549-1551) for a fresh frame realm; `load_document`'s pump profile (runtime.rs:890-910) applies to document-loading paths.
- Main-document ref addressing: `session.click` resolves via `extract_actions(&tab.html, …, 1000)` (session.rs:979-980) and dispatches `__activateSelector` in the main runtime (runtime.rs:1218-1227). The frame lane exists only through `frame.eval` (shell.rs:1773-1790) / `click_frame` in the Python companion (runtime.py:1553+, per research) — no ACD-equivalent per-frame action surface, no frame-aware `act`.
- Sizing the frame lane: per-frame action extraction (reuse `extract_actions` against frame html), a frame-scoped solve route, and mirror projection of frame SVGs — each is small, but none is in the proposal's "~1 PR" frame; and the freeze-violation on first touch needs an honest disclosure or a pump-free frame load.
- I could not verify how faithfully `__screenshotSVG` renders a challenge iframe's internals; if the iframe renders as an empty box in the diagram, the *human cannot see the checkbox at all* pre-topic-03. Must-measure on a fixture before any coverage claim for the spec's §6 classes (docs §6:377 "ddv1 Slider / Turnstile Checkbox"; :382 "User Solves Challenge Directly in Visible UI").

**Severity: MAJOR** (upgraded from the research's "design consideration": for the spec's own named classes, frame support is the mainline, and its feasibility is unproven).

---

### Attack 9 — the input lanes: drag is genuinely cheap (verified), coordinate clicks need an engine touch, but slider *feedback* is unverified and the honest caps mis-attribute the blocker

**Claim under attack.** Proposal H2 honest gap + research D5: sliders coverable via the existing drag lane; "absolute-coordinate canvas clicks ⇒ NO lane anywhere … that is a topic-03 (pixels) precondition"; proposal rejection candidate: "pixel interaction not yet available — waiting on topic 03."

**Attack.** Three refinements: (a) the drag lane is real and even smaller than claimed — the ACD surface already detects slider handles and carries element paths; (b) the *blocker* for image-grid challenges is the missing coordinate dispatch, not missing pixels — the SVG already embeds canvas PNGs, so the human can *see* the canvas pre-topic-03; "waiting on topic 03" is the wrong honest disclosure; (c) slider solving is claimed coverable, but nothing verified that the human can *see* the slider move — the drag lane returns only found/not-found, so ddv1 solving may be blind iteration.

**Evidence.**
- Drag lane verified: `Runtime::apply_action` drag arm evaluates `__dragSelector(sel, dx, dy, steps, trajectory, stealth, nth)` (runtime.rs:1247-1273); `__dragSelector` resolves the element and calls `__executeDrag` (minidom.js:14159-14174); tests at runtime.rs:1868-1884 (per research, consistent with my read). The ACD surface has slider-handle tokens (`HANDLE_TOKENS`: "slider, handle, knob, grip…", actions.rs:26-28) and per-target element `path: Vec<i64>` (types.rs:72) — so `handshake.solve {kind:"drag", ref, dx, dy}` is a ~20-line route with zero engine change. Research D5 confirmed.
- Coordinate clicks verified absent: every click path resolves an element first — `__clickPath` → `__byPath` → `el` (minidom.js:13430-13437), `__activateSelector` → `el` (minidom.js:13596-13646); the occlusion gate is element-based (`__isElementOccluded(el)`, minidom.js:13437-13441, :13615-13623); `document.elementFromPoint` is a **stub returning `doc.body`** (minidom.js:11555) — so a point hit-test does not exist even as a building block. A coordinate lane = new engine code in the trusted cascade: point-within-element addressing (the proposal's `act {selector:"canvas", xy}` shape is right — the canvas *is* the element, the gate applies to it, and the point overrides the box-derived `clientX/Y` in `_dispatchClickSequence`, minidom.js:1289-1295). Medium effort, crown-jewel file — deferring is sound, but the caps copy should say "coordinate input lane not built," not "pixels not available."
- Slider feedback: `Target` exposes `checked: Option<bool>` but no range *value* (types.rs:56-78); `__dragSelector` returns only true/false. Whether `__screenshotSVG` renders a range input's thumb position after a drag is **unverified** — if it does not, the operator iterates blind (drag → re-render → no visible delta). The honest v1 caps must not claim slider coverage until a fixture proves the mirror reflects slider state.
- Challenge-class mapping (spec docs §6:377): Turnstile checkbox = element-ref act ✓ (but see Attack 8 — it lives in a frame); ddv1 slider = drag lane ✓ (modulo feedback); image-grid = coordinate lane ✗ (deferred, honestly). Two of three classes need work the proposal did not size (frame act; slider feedback verification).

**Severity: MAJOR** (coverage claims for the spec's own classes rest on unverified mirror fidelity and an unsized frame-act route).

---

### Attack 10 — the freeze fences nothing: `act`, `browser_click`, and every other lane are handshake-blind, so the agent can race the human's solve

**Claim under attack.** Proposal H2: "`handshake.solve` only accepts refs from the latest `mirror.frame` snapshot and binds `expected_epoch`, so a stale/forged ref cannot drive an unfrozen session"; H4: "the registry's exclusive/shared attach model … already prevents two drivers on one session."

**Attack.** The freeze pins the clock and the epoch — **not the input**. No command arm consults `active_handshake` except resume: the act arm is idempotency + epoch-fence + click/type (shell.rs:629-676, read in full), with no handshake check; `browser_click` routes to the same act machinery with **no nonce path** (dispatch.rs:50-55 → execute_command("act")); shared attach allows unlimited concurrent drivers (registry.rs:116-121 refuses only a second *exclusive*). During a handshake the creating client's loop can keep acting — each act **bumps the epoch** (session.rs:1057), so the sidecar's `expected_epoch = locked_epoch` solves get refused as stale — and can `eval`/navigate the frozen document away. The nonce gates only the *new* command; every existing drive lane bypasses it. Neither the proposal nor the research found this.

**Evidence.**
- `active_handshake` grep: session.rs:225 (field), :274 (init None); attestation.rs:404 (inspect display), :490 (set), :548-551 (resume check), :598 (clear), :785 (test). **No other lane consults it.**
- Act arm full read (shell.rs:629-676): `idempotency_key` replay cache (:631-642), `expected_epoch` stale check (:643-652), then `session.click/type_text` (:653-658) → epoch increment at session.rs:1060. No freeze awareness.
- Bridge: every frame on any attach (shared included) runs `run_bridge_command` → `execute_command` (server.rs:291-315, :333-340) or `dispatch::invoke` for `browser_*` (server.rs:324-331) — two simultaneous command streams on one session are a registry-supported state (shared multi-attach, registry.rs:179-183 test per research).
- Fix shape (small but must be designed): during `active_handshake.is_some()`, the act/goto/eval mutation arms refuse or warn unless the command is `handshake.solve` with a matching nonce — turning the freeze into an actual input fence for the first time. This also makes the nonce non-decorative: without the fence, `browser_click` achieves the identical trusted click with no consent check.

**Severity: MAJOR** (the human-vs-agent race breaks the sidecar contract in any real deployment where the agent loop keeps retrying; the fix is ~10 lines in the act arm plus a decision).

---

### Attack 11 — consent/nonce plumbing: the placement decision is load-bearing and undecided, and the "three processes" contract is really two

**Claim under attack.** Proposal H1 layer 4: nonce "returned in the yield plus printed to the creating process's stderr/stdout"; research H1 corrected channel: "natural slots: a `consent_nonce` field of the first `AttachHandshake` frame, **or** of each `handshake.solve` frame."

**Attack.** The two slots are not equivalent, and the wrong choice breaks the primary flow. If the nonce rides the first `AttachHandshake`, a sidecar attached *before* the freeze (to watch the session — the natural operator behavior) holds no nonce, because the nonce is minted at `initiate` — *after* attach. Watch-then-solve then requires a mid-flow reconnect. Only the per-solve-frame placement (nonce as a field of each `handshake.solve`'s `arguments`) keeps the flow continuous and requires zero WS-protocol change (`arguments` is a freeform JSON value, server.rs:210-216). The research listed both; the design must pick, and the pick is forced. Second: the message-type inventory must state that the **engine never sees the nonce** — it crosses sidecar-page JS → WS frame → Rust server only; minidom receives only the act payload. The failure-mode matrix then collapses to a two-process contract with one choke point (the `handshake.solve` arm in `execute_command`), which is good — but only if Attack 10's fence exists, otherwise the choke point is decorative.

**Evidence.** Message types today: `AttachHandshake {session_id?, exclusive}` (server.rs:196-208), `BridgeCommand {command, arguments}` (server.rs:210-216), replies `{attached|result|error}` (server.rs:281-287, :291-315). The nonce must also be **minted** (no `rand`/`getrandom` dep — Cargo.toml — but `ring` is present, so `ring::rand::SystemRandom` covers the 128-bit mint in the claimed ~10 lines), **stored** (a new `HandshakeCheckpoint` field → struct change → handshakes-table column → at-rest hashing per Attack 5), and **surfaced** (the yield JSON, attestation.rs:492-503 — note the yield is returned to the *creating client*, and whether a human ever sees it depends on that client printing it; the CLI does (dosh.rs:306 println path), an MCP client may not — the ceremony spec must say who shows the operator the nonce, and the operator needs **three** out-of-band items: port, session_id, nonce).

Failure-mode detection matrix (who detects what):

| Failure | Detector | Site |
|---|---|---|
| nonce mismatch | Rust server | `handshake.solve` arm vs `active_handshake.nonce` (new) |
| handshake already resumed ("expired") | Rust server | `resume_handshake` active check, attestation.rs:548-551 |
| stale ref / post-solve epoch | Rust server | act epoch fence, shell.rs:643-652 |
| solve on wrong session | Rust server | nonce is per-handshake; mismatch or no-handshake refusal |
| double-solve (two clicks) | nobody — legitimate | two human clicks are legal input |
| double-resume | Rust server | attestation.rs:548-551 (active cleared) |
| double-initiate mid-solve | **nobody today** | record replaced silently, attestation.rs:420-490 (Attack 5) |
| solve-after-abandon | intended feature | mirror.state must display parked-but-alive |
| clearance actually expired | Rust server | `verify_clearance` verdict `still_blocked`, attestation.rs:633-637 — the handshake never expires, the *clearance* does; the UI must present exactly this split |
| page-realm forgery attempts | engine | constructor gate, minidom.js:12281-12290 (research D1: host helpers still page-reachable — out of this topic's blast radius, in topic-05/08's) |

**Severity: MAJOR** (undecided load-bearing placement + ceremony under-specified; the matrix itself is a required design artifact).

---

### Attack 12 — dependency ordering: the minimum slice is real and shippable, but its honest risk statement must be sharper — including what the slice *fixes*

**Claim under attack.** Proposal H1 layer 3 makes the session token a precondition; brief: "the sidecar MUST NOT inherit that naked surface; the security model must be derived *with* topic 08's token model, not before it."

**Attack.** The dependency story is actually *better* than the proposal fears, and must be stated precisely: today any webpage the engine visits can already open `ws://127.0.0.1:4747/v1/attach` and issue any command — browsers force `Origin` on WS handshakes and the server never checks it (server.rs:227-238; zero Origin/auth greps, confirmed). The sidecar is not the first attacker-capable WS client; pages already are. Therefore the minimum slice should *include* the Origin+Host exact-match check (~20 lines in `attach_ws`), which hardens the lane for every existing client — the slice ships as a net security improvement, not as a new naked surface. What remains honestly disclosed pre-topic-08: (i) any **local process** can attach and drive everything (unchanged today; accepted threat model — the nonce does not stop it, since `browser_click` and `act` exist); (ii) mirror **reads** are loopback+Origin-gated but unauthenticated (the token was the read gate); (iii) the nonce's real pre-08 role is operator consent UX + one more layer against pages, not a fence against local automation. "Loopback-only + manual nonce + SVG mirror" is safe enough to be useful **iff** the Origin check lands in the same PR and the caps state (i)-(iii) verbatim. The Python lane must NOT gain the sidecar: its server allows `--host 0.0.0.0` and runs auth-off by default (topic-08 brief lines 10-11) — an exposed sidecar there is a remote drive lane; the sidecar is Rust-lane-only, which the proposal implies but should pin.

**Evidence.** attach_ws has no header access today (server.rs:227-238 signature takes only `WebSocketUpgrade, State` — axum can add `HeaderMap`); serve binds `127.0.0.1:<port>` already (dosh.rs:405, default 4747); research H1 confirms zero-auth/zero-Origin and the loopback bind; topic-08 brief:15 defines the token model the slice defers.

**Severity: MINOR** (the slice is sound; the risk statement just needs the "what this fixes vs what remains" precision above).

---

### Attack 13 — mutation-gating as described is not implementable with today's watch stream, and during a parked freeze it is also unnecessary

**Claim under attack.** Proposal H1: "Poll at ~1 fps gated on the mutation stream (only re-render when dirty), deferring server-push frames to topic 03."

**Attack.** The only mutation stream is the `watch` lane: host-side records, **drained** by cursor (`after/limit`), **reset on navigation**, and shared across all attach connections — the arm's own note says "Records are host-side only and reset on navigation" (shell.rs:1947 output). Two consumers (agent + sidecar) race for the same record stream; there is no per-connection cursor. But the deeper point: **during a parked freeze nothing mutates at all** — timers do not fire unless pumped (D3), and the only pump sites are `wait` (shell.rs:1560-1562) and post-load (runtime.rs:905) — so the sidecar's steady-state dirty signal is "nothing changed unless *I* acted." The correct v1 design is: re-render after each sidecar action + on attach, and poll a cheap version/hash (e.g., re-serialize and compare, or a tab.html hash) rather than gate on the shared stream. The proposal's gating mechanism as written is either racy (shared watch) or solving a non-problem (static frozen DOM).

**Evidence.** watch arm installs `__wrWatchInstall()` on the document (shell.rs:1933) with reset-on-navigation note (:1947); pump sites enumerated by research (shell.rs:1560; runtime.rs:898-910 — verified in my reads); the freeze's quiescence follows from D3 (verified: `__timerNow` advances only via `__advanceTimerClock`, minidom.js:4555-4558).

**Severity: MINOR** (design simplification, not a hole — but the "1 fps × 100 KB" bandwidth model in H1's math should be restated: steady-state cost is ~0 if versioned, full layout+serialize per poll if naive — the honest number is the CPU one, Attack 7).

---

## What survives

I tried to break the following and could not:

1. **The trusted-input chain end-to-end.** Every link re-verified this turn: `handshake.solve→act` → `session.click(ref_id)` (session.rs:967) → `extract_actions`-resolved selector/occurrence (session.rs:979-1005) → `rt.apply_action` → `__activateSelector` (runtime.rs:1218-1227) → occlusion gate (minidom.js:13615-13623, default ON runtime.rs:1215-1216) → `el.__nativeClick()` (minidom.js:13646) → `_dispatchClickSequence(true)` with `__trusted: __HOST_TOKEN` (minidom.js:1289-1356) → constructor gate locked non-configurable (minidom.js:12281-12290). The same-lane-identity claim (agent and human converge on `__activateSelector`) is literally true.
2. **The redaction composition.** Cookie values never echoed (attestation.rs:607 + test :801-804); the probe returns status only (attestation.rs:639-642); no raw dump lane is required by any UX state — the "server-side invariant" framing holds.
3. **The vault coherence for verify.** Ingestion and probe share one reqwest cookie jar via `cookie_provider` (session.rs:570-571 → network.rs:159-170, :209-211) — `verify_clearance` will see the operator's cookie.
4. **D2's smallness.** The route is genuinely ~10-25 lines/lane, additive, and breaks no existing test (attestation.rs:736-804, :881-895 untouched).
5. **The drag lane's cheapness (D5).** `__dragSelector` with dx/dy + Bézier trajectory is real, tested, and the ACD surface already finds slider handles (actions.rs:26-28) — `handshake.solve {kind:"drag"}` is a small route with zero engine change.
6. **The fragment-transport correction (research H1).** WS-URL fragments throw (WHATWG); the page-URL-fragment + `location.hash` + WS-frame-field channel is the only implementable shape; the nonce stays off the HTTP wire.
7. **The freeze's ~zero-cost parking (H4's economics premise).** Confirmed for the honest reason (nothing pumps unless someone calls `wait`; pump sites are exactly shell.rs:1560 and runtime.rs:898-910) — provided the sidecar's read path is pump-free (Attack 6 makes that mandatory, not optional).
8. **Abandon-park semantics.** Bounded caller-wait + unbounded handshake + `human_abandoned {wall_ms, phase}` mirroring topic-07's verdict shape is sound; `await_clearance` is new code correctly sized as one command.
9. **The nonce entropy math** (2⁻¹²⁸, ≤9.2×10⁻²⁴ over 100 years at 10⁶/s) — arithmetic verified by the research; no re-derivation disputed.
10. **Loopback bind as existing behavior** (dosh.rs:405) — true, and worth keeping as route-level enforcement rather than bind-level trust.

---

## Scoring inputs

| Dimension | Score | One-line justification |
|---|---|---|
| Evidence | 9 | Every proposal/research file:line I re-checked matched the code exactly (D1-D5 all reproduce); their evidence base is the strongest I have audited — my attacks are *additions* (serve-mode in-memory store, INSERT-OR-REPLACE collision, staleness trap, unfenced act, nonce placement), not refutations of their citations. |
| Feasibility | 6 | The lane compositions are real and small, but the change list is under-scoped: serve-mode persistence (Attack 2, BLOCKER), serialize-first mirror reads (Attack 6, BLOCKER), epoch reconciliation on re-arm (Attack 4), input fencing during freeze (Attack 10), and the frame lane for the spec's own challenge classes (Attack 8) are all unsized or unspecified. |
| Impact | 8 | Unblocks the spec's §6 human loop (the only path to "zero scraping deadlocks") and audit gap B6; the honest-caps discipline keeps the unlock real rather than inflated. |
| Novelty/Honesty | 7 | The ingest≠verify state machine and consent-nonce design are genuinely better than the obvious approach; but two honesty slips: "waiting on topic 03" mis-attributes the image-grid blocker (input lane, not pixels — Attack 9), and slider coverage is claimed without feedback-fidelity evidence; the research's own D1 re-basing of the isTrusted claim was honest and correct. |
| Risk-fit | 6 | Freeze machinery untouched (good), but the agent-vs-human race (Attack 10), zombie-handshake states (Attack 5), cp-id collisions (Attack 3), and the sidecar's XSS surface (Attack 7) are unaddressed regressions-in-waiting; the minimum-slice risk statement is fixable with precision (Attack 12). |

Verdict input for the scorer: **REVISE** — the architecture is right, two attacks are blockers for the *as-written* v1 scope (serve-mode persistence for H4; serialize-first mirror reads for H1), and five are majors that must enter the change list before any implementation pass.

---

## Verification trail

All reads were grep + 50–120-line targeted reads; no file >100KB was read linearly (minidom.js: 14,691 lines — greps at `__screenshotSVG` :13313-13340, `__clickPath` :13430-13460, `__activateSelector` :13596-13656, click cascade :1289-1330, `__dragSelector` :14159-14174, `elementFromPoint` stub :11555, timer clock :4433/:4555-4558 cited by research, confirmed).

1. `dosh-browser-core/src/shell.rs`: COMMANDS :25-180 (attestation trio at :123-125 region; no verify); schema :146-181 (no handshakes table; checkpoints :160-165); `save_checkpoint` INSERT OR REPLACE :361-385; execute_command :537-542 (async, `&mut Session`); act arm full :629-676; net.replay/watch arms :1917-1947 (reset-on-navigation note :1947); checkpoint/restore :1146-1215 (epoch bump :1201; no handshake re-arm); wait pump :1555-1575 (`__advanceTimerClock(50); __drainTimers()` :1560-1562; `rt.serialize()` → tab.html :1563-1567); caps/screenshot :1719-1771 (disk write + `{path, bytes}` return :1766-1771; canvas-PNG note :1770); frame.eval :1773-1790; attestation arms :2524-2542.
2. `dosh-browser-core/src/attestation.rs`: `HandshakeCheckpoint` :44-54 (no session/tab id; no nonce); inspect :365-402; initiate :420-503 (no active-handshake guard; clock kept if already frozen :441-445; cp_id format :465; save_checkpoint :467-477; record set :490; yield + what_next action-syntax drift :502); resume :542-610 (active required :548-551; id match :553-561; epoch++/thaw/clear :595-598; no store writes); verify_clearance :616-650 (status-only verdicts :633-642); tests :736-804 (:785 handshake preserved on rejected resume) and :881-895.
3. `dosh-browser-core/src/session.rs`: document_epoch init 1 :269; virtual_clock_ms :187; active_handshake :225/:274; configure_runtime :315-330 (re-pins frozen clock :317-319); current_cookies flat map :552; set_cookie → network jar :562-600 (esp. :570-571); click :967-1060 (extract_actions on tab.html :979-1005; epoch :1060); apply_action dispatch :1236-1300; get_or_create_frame_runtime :1497-1556 (run_scripts on creation :1549-1551; configure_runtime :1536).
4. `dosh-browser-core/src/runtime.rs`: apply_action :1203-1300 (gate default ON :1209-1216; click eval :1218-1227; drag arm :1247-1273; press_key :1275-1295); load_document :846 + pump profile :880-910 (`__drainTimers` MAX_TIMER_PASSES; `__advanceTimerClock(100)` ×4); checkpoint_parena :1406-1408.
5. `dosh-browser-core/src/server.rs`: router :81-92 (no static route); AttachHandshake :196-208; BridgeCommand :210-216; attach_ws :227-238 (no headers, no Origin/auth); command loop :291-315; run_bridge_command :318-346 (`browser_*` → dispatch :324-331; else execute_command :333-340).
6. `dosh-browser-core/src/registry.rs`: attach :98-127 (exclusive refusal :116-121; unknown-id creates :106-109); `HashMap<String, Arc<SessionSlot>>` :49-59.
7. `dosh-browser-core/src/bin/dosh.rs`: shell `--database` :287-289; serve in-memory store + loopback bind :405-413 (`ShellStore::new(None)` :407); mcp/assist in-memory :273-274, :418.
8. `dosh-browser-core/src/actions.rs` / `types.rs`: extract_actions :217-241 (parses static HTML; iframe in selector :223); HANDLE_TOKENS :26-28; `Target` :56-78 (ref_id, role, text, tag, checked, challenge, path Vec&lt;i64&gt;, selector).
9. `dosh-browser-core/src/network.rs`: cookie_jar field :135; cookie_provider clients :159-170; set_cookie :209-211; fetch :214+ (rule engine first; no cookie logic needed — the reqwest provider carries the jar).
10. `webresearch/shell.py`: COMMANDS :103-105 (no verify); dispatch :1565-1590 (resume probe=true = goto+detect_wall :1580-1590).
11. `webresearch/engine/minidom.js`: cited above (all line numbers re-checked this turn).
12. `docs/DOSH-ANTI-BOT-PREVENTION-AND-ATTESTATION-SPEC.md` §6 :375-386 ("ddv1 Slider / Turnstile Checkbox" :377; sidecar projection :381; "User Solves Challenge Directly in Visible UI" :382; clearance to real egress IP :383).
13. Cross-topic briefs: 04 (partition model line 9), 08 (auth-off/0.0.0.0 lines 10-11; token model line 15), 07 (budget_exhausted shape), 05 (human-required class) — read for composition constraints only.
14. `dosh-browser-core/Cargo.toml`: no `rand`/`getrandom`; `ring = "0.17"` present (nonce mint viable); axum 0.8 with `ws` feature; tower-http available.
15. Repo untouched except this file; no Chromium/CDP/Playwright/Selenium/QuickJS anywhere in the attacked design (all lanes are the repo's own: axum WS, minidom, doshgentv8 V8, rusqlite).

**Must-measure items I could not verify from code** (stated honestly): real SVG size/layout cost on a Turnstile fixture; whether `__screenshotSVG` renders iframe interiors and slider-thumb position; challenge-frame document availability via `ensure_frame_docs` on live challenge pages.
