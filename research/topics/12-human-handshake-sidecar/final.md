# Final — 12-human-handshake-sidecar: The Human-Handshake Sidecar (ACCEPTED)

**Status:** ACCEPT at round 3 (10-scores-v3: E 9.5 / F 9.0 / I 9.0 / N 9.5 / R 9.0 — avg **9.2**).
**Provenance:** assembled from the verified chain 00-brief → 01…04 → 05-revision (v2) → 06…08 → 09-revision-final (v3); every load-bearing code fact re-verified by the final scorer (see 10-scores-v3.md §"Verifier's spot-verification"). This document is the implementable design; where it cites code, the cite was verified against the repo this pass.

**What this is.** The visible-UI half of the attestation protocol's deadlock-breaker (DOSH-ANTI-BOT-PREVENTION-AND-ATTESTATION-SPEC §6): when a hard challenge (interactive Turnstile, hCaptcha, WebAuthn) needs a human, the session freezes, the operator sees and solves the challenge in a loopback sidecar UI over the same attach WS, and the session resumes with verified clearance. The shell protocol half already exists (`attestation inspect/handshake/resume`); this design adds the human lane without breaking the project's honesty rules (real human clicks through the owned input surface — no event forgery, no Chromium/CDP anywhere).

---

## 1. Architecture

A loopback web UI (`GET /v1/sidecar`, `include_str!` single-file bundle, strict CSP) served by the Rust server, connecting over the existing `/v1/attach` WebSocket as `role:"mirror"` with an explicit `session_id`. All lanes are the repo's own: axum WS, minidom, doshgentv8 V8, rusqlite, ring/sha2, tokio-tungstenite, Unix-socket Loom. The Python lane does NOT gain the sidecar (its server allows `--host 0.0.0.0` auth-off — an exposed sidecar there would be a remote drive lane).

**Mirror-role server-side allowlist** (in the command loop, not the UI): `attestation.inspect`, `mirror.state`, `mirror.frame`, `handshake.solve`, `attestation.verify`, `attestation.await_clearance`, capability-presenting `attestation.resume`. Everything else refused with an honest error naming the role restriction.

**The default session is registered.** `AppState::new` (server.rs:27-48) today builds a default `Session` never placed in the `SessionRegistry`, while WS attach can only mint new sessions (registry.rs:98-127) — a REST-initiated handshake would hand the operator a mirror onto a different, empty session. Fix: a `SessionRegistry::register(id, Arc<Mutex<Session>>)` variant (~10-15 lines) and boot registers the default session as `"default"`; the capability + `mirror_uri` bind to the session actually frozen; REST and WS reach the SAME session object.

## 2. The five-mode capability matrix

| Mode | Creation path | Capability channel | Verdict |
|---|---|---|---|
| Serve / registry, REST-created | `POST /v1/sessions` → registry | stderr + 0600 file (§3) | TRUSTED, given a human started `dosh serve` |
| Serve / registry, WS-created | `AttachHandshake{session_id: None}` → registry.create | same | TRUSTED, same assumption |
| Serve / default session (registered) | `AppState::new` → registered as `"default"` | same; `mirror_uri` honest (attach by stable id) | TRUSTED and reachable (was: lying yield) |
| CLI | `dosh shell` / `-c` | operator's own terminal (trusted); no HTTP server, no sidecar | trusted-but-no-mirror; console `attestation.resume` is the stated flow |
| MCP | `dosh mcp` (stdio) | **none** — stderr is agent-host-captured, stdout is JSON-RPC | **NO honest path — initiate refuses (§4.3)** |

## 3. Consent & capability protocol

- **Mint:** `initiate_handshake` mints a 128-bit capability (`ring::rand::SystemRandom`); only its SHA-256 is stored (`capability_sha256` in the `handshakes` row; `sha2`). The yield **drops the capability value entirely** — it goes to the command's caller (the agent driver, the principal consent must exclude).
- **Two-channel delivery:** (1) stderr print at mint (foreground/multiplexer); (2) a **0600 capability file** `~/.dosh/capabilities/<session_id>_<checkpoint_id>`, written at mint, mode 0600, **deleted on resume/abandon/re-initiate** (survives `--daemon` detach — the repo's own first-class deployment, cli.py:23-26, used by the project's benchmark). Tradeoff stated: the plaintext-at-rest file contradicts hash-at-rest, mitigated by 0600 owner-only custody + delete-on-consume; its readers are exactly the UID that already owns `~/.dosh/` (the directory `serve.db` will hold cookie jars in — no new principal class). Deployment assumption verbatim: "foreground or multiplexer: read the console; daemonized/containerized: `cat ~/.dosh/capabilities/<id>`." Both sinks lost → abandon + re-initiate (re-freeze, new capability).
- **Transport:** operator opens `http://127.0.0.1:<port>/v1/sidecar#<capability>` — the fragment never transits an HTTP wire (a WS URL fragment throws SyntaxError per WHATWG WebSockets). Sidecar JS presents the capability **as a field of every solve/resume frame** (per-frame, not per-connection — a hijacked connection must not inherit consent; not per-attach — watch-then-solve: the capability is minted at initiate, after the sidecar attached to watch).
- **Attribution:** `solved_by: "human_operator"` is a server-side property of the capability-presenting connection — never a caller-supplied label.
- **Yield (mode-aware):** serve → `mirror_uri` + console pointer; CLI → "no sidecar in CLI mode; resume at this console with `attestation.resume {checkpoint_id, capability}`"; MCP → refused (§4.3). The mode-blind `what_next` strings at datadome.rs:444 and attestation.rs:502-504 are mode-qualified at the source so no agent is directed into a dead lane.

## 4. Authorization

### 4.1 The unified WS attach predicate (ONE rule)

> A WS attach is admitted **iff** (Origin present **AND** exact-match `http://127.0.0.1:<port>` — the server's own origin, i.e. the sidecar) **OR** (Origin absent **AND** a valid per-session attach token is presented — 08's non-browser lane). Everything else is refused.

Verified consequences: (i) the sidecar works (its origin IS the server's own); (ii) 08's `dosh attach` keeps working — it is a **Unix-socket Loom client** (daemon_client.rs:13/:70-75, `~/.dosh/loom.sock`), never a Rust-bridge WS client, so it never transits this predicate; (iii) the page class stays fenced — the engine's page-realm WS client sends a fixed no-Origin header list and cannot add one (ws.py:126-135), and the page cannot obtain 08's server-minted token (page HTTP is SSRF-fenced, `block_private_ips: true` default, network.rs:57); (iv) pre-08 the rule breaks nothing (no legitimate no-Origin Rust WS client exists — MCP is stdio, the benchmark daemon is the Python Unix-socket lane). Sequencing: 12 ships the predicate own-origin-or-refuse (the token disjunct vacuous pre-08); 08's PR adds the token disjunct without a predicate change. `attach_ws` today takes no HeaderMap — the check is added with it.

### 4.2 The command-class rule (the must-NOT-show enforcement)

`gate` (any arguments) and `cookies {values:"raw"}` — the only secret-releasing lanes (`cookies` defaults names-only; `values:len` redacts) — are **refused on ALL remote surfaces**: WS regardless of role or capability, REST always, MCP per §4.3. They become operator-console-only acts, which is what the N8 audit trail already treats the reveal as (gate off by default; the raw lane writes an audit row, shell.rs:1005-1036/:2209-2217). One rule closes the N8 two-frame attack (gate flip → raw cookies) on every surface — **including REST, which has no connection at all** (server.rs:112-131: no identity, no role, no capability, no handshake check) and which no role-minting scheme can cover.

The role allowlist (`AttachHandshake` gains `role:"driver"|"mirror"`) is retained as **defense-in-depth** with the honest claim: a compromised sidecar re-attaching as `role:"driver"` passes Origin (its origin IS the server's) and any name-based role check by self-assertion; its residual powers are the local-process threat class **minus secrets** (closed by the command-class rule); the masquerade itself closes with 08's per-session token layer. Server-minted role secrets are NOT minted: a mirror-role token adds nothing (spoofing the restricted role gains nothing), driver-role minting pre-08 breaks the real driver, and no scheme covers REST. The decision is recorded so no future round re-opens it without new facts.

**REST fence:** while a handshake is active on the target session, mutating-class, payload-class, and protected-state REST commands are refused with the `handshake_active` verdict (§6); reads and `attestation.await_clearance` stay.

### 4.3 The MCP fence (mode check on the command, not the process)

MCP mode has no honest human lane: the process is stdio with stdout-as-JSON-RPC and stderr captured by the MCP host — the excluded principal — and no HTTP server exists to serve a sidecar (dosh.rs:414-433). `browser_shell` executes arbitrary inner commands (mcp.rs:368-375) and the `_ =>` fallthrough executes any tool name (:414-431) — both mint arms are reachable today (grep `attestation` in mcp.rs → 0: unadvertised but dispatchable).

**Fence:** `handle_mcp_message`'s routing resolves the **effective command name** before any execution — inner `arguments["command"]` for the `browser_shell` arm, the tool name for the fallthrough, the stripped name for prefix arms — and checks it against MCP's protected-verb table: the consent class (`attestation.handshake`, `attestation.resume`, `handshake.solve`, `attestation.abandon`), the secret class (`gate`, `cookies {values:"raw"}`), and `clock`. The resolver runs BEFORE `execute_command`/`dispatch::invoke`, so the payload route cannot bypass it. CLI mode stays legal (the operator's console IS the trusted channel; the fence is MCP-specific because only there does the capability's channel transit the excluded principal). Composition with 08's H3v2 (unknown names → `-32602`, `--allow-shell` gating): the verb-class fence is the attestation-specific leg neither artifact booked; it holds independently and composes when 08 lands.

**The honest refusal verdict** (a domain verdict in the tool-call result, not a JSON-RPC error — `-32602` is for unknown names; these are known commands refused by policy):
```json
{ "status": "mode_refused", "mode": "mcp", "command": "attestation.handshake",
  "reason": "no human lane exists in MCP stdio mode: the consent capability's delivery channel (this process's stderr) is captured by the MCP host — the principal consent must exclude — and this process runs no HTTP server, so no sidecar can render",
  "what_next": "run `dosh serve --port <p>`, re-create the session there, and retry the handshake from an attached WS session; the wall verdict you followed is mode-blind and applies to serve mode only" }
```
Sizing: resolver + verb table + verdict ≈ 25-35 lines in mcp.rs + both arms' refusal fixtures.

## 5. The pump-fenced solve lane

`handshake.solve {ref, kind: click|type|drag, text?, dx?, dy?, pump_ms?, expected_epoch?, capability}` — a new verb, not a wrapper over `act`'s path. It runs the same trusted dispatch (selector resolution → `__activateSelector` → occlusion gate → `__nativeClick` → token-signed cascade) plus post-mutation `__serialize()`/parena sync, through a **pump-fenced action lane**: `Runtime::apply_action` grows a `PumpPolicy` parameter; `PumpPolicy::Frozen` skips `drain_timers` entirely (today every `apply_action` call pumps +400 ms of realm timer time and runs due timers/injected scripts — runtime.rs:1315-1319). Serialize stays: it is the mirror's data source.

- **`pump_ms` (default 0):** the realm's timer clock is paused and the UI says so ("realm clock: frozen (+0 ms)"); any advance is explicit, bounded, applied via one guarded `__advanceTimerClock(min(pump_ms, cap))` in the solve arm, logged in the handshake record, displayed in the mirror.
- **Two-sided budget contract with topic 07 (named rule):** the `pump_ms` charge books 07's **`timers` bucket** through the charge adapter (an explicit classification entry); disclosed alongside the pump in the record and mirror; **refuse the pump, never the click** — at R≤0 the human's click always lands, only the declared progression is refused ("realm-clock progression refused: navigation budget exhausted; the click was applied"). The charge lands via 07's post-return/open-postage lane (ledger-lifecycle collision resolved; 07's round-3 directive 8 books the same three items from its side). Mirror.frame's serialize/SVG/extract_actions evals are **tagged as sidecar reads** — 07's "never charge: sidecar reads" rule applies and its Σ-identity holds; the ride-along is 07's charge-site classification (H1′), not its directive-16 `skillion_audit` fix. 07's pump-site inventory is flagged: the solve-lane pump is a third site, during a parked handshake.
- **Epoch protocol (bump-with-inherit, the only protocol):** `handshake.solve` sends `expected_epoch` = the `new_document_epoch` of the previous solve result (fields already exist in the act result), starting from `locked_epoch` for click 1. Stale-write protection stays fully on; freeze protection comes from the input fence (§6). `nav_epoch` is graveyarded everywhere (0 in code, 0 in 07's artifacts; 07's ledger is deliberately not session-observable): `fence_key_kind` has the single value `'document_epoch'`, the column reserved for forward-compat.
- **The page-realm action gate, closed:** initiate → `engine.set_action_allowed(false)`; resume/abandon → restore (the shipped primitive, lib.rs:2066-2073 — today the gate defaults open at lib.rs:1215 and attestation.rs never touches it). A prompt-injected page calling `dosh.click` during a handshake gets an authority error, epoch unchanged.
- **Drag:** `kind:"drag"` is a ~20-line route over the existing tested `__dragSelector(sel, dx, dy, …)` lane; ACD already detects slider handles. Coordinate clicks and frame-qualified solves are out of v1 scope (§9).

## 6. The input fence (a mechanical rule, no hand lists)

While a handshake is active, agent-initiated mutation of the frozen session is refused on every surface. **Three command classes:** (i) **mutating-realm commands** — enumerated **mechanically** from `execute_command`'s match arms by a CI test (a hand-enumeration that already missed two lanes in round 2 cannot be the mechanism); (ii) **freeze-protected-state mutators that touch no DOM** (`clock`, `gate`) — per-command intent labels, a const table command→class checked by the same CI test (`clock` moves the frozen clock itself, shell.rs:2052-2063); (iii) **arbitrary-payload tools** (`browser_shell` + the prefix-stripped dispatch arms) — **inner-command resolution**: resolve the effective command name first, then apply (i)+(ii).

**Placement:** `run_bridge_command` (WS — has the slot + the per-frame capability; server.rs:327-346, no role parameter today) and `invoke_command` (REST) — the two pre-dispatch choke points covering both the `browser_*`→dispatch and shell branches (dispatch's `browser_click`/`browser_type` route internally to `execute_command("act")`, dispatch.rs:50-63). `execute_command` cannot host the fence (no caller identity, shell.rs:537). One choke point covers both action lanes.

**Verdict shape** (free — both choke points return `serde_json::Value`): `{"error_kind":"handshake_active","checkpoint_id":…,"allowed":[…],"hint":"await attestation.await_clearance or complete the human solve"}`.

**No internal-caller exemption — the rule:** `Session::execute_shell_command` (session.rs:1735-1747) is dead code (zero callers; mints its own throwaway store) — **deleted** in 08's dispatch-store PR, not exempted; `assist`'s `run_step` is reached only via the fenceable `assist` command (its `cookies {values:true}` read is value-redacted); the mirror's internal work never routes through `execute_command`; recovery restore runs pre-re-arm (`active_handshake` still `None`) and is unfenced by construction. **No internal bypass exists or shall be added** — internal maintenance calls engine functions directly, never `execute_command`. Honest sizing: ~40-60 lines (fence + labels + resolver + error-kind enum + CI test).

## 7. Persistence: schema + the state machine

**Store:** serve gains `--database <path>` (stable default `~/.dosh/serve.db`, `ShellStore::new(Some(path))` — today serve is in-memory, dosh.rs:407), consolidated with topic 08; sequenced after topic 04's H6-v2 migration. 08's dispatch-store PR threads the caller's `store` into `dispatch::invoke` — the five throwaway-store sites (dispatch.rs:52/:59/:113/:151/:160, incl. `browser_frames` at :113) receive it; a mechanical regression test greps dispatch.rs for `ShellStore::new` and asserts zero non-test hits.

**Schema:** `handshakes` table keyed `(session_id, checkpoint_id)`: `session_id, tab_id, checkpoint_id, parena_checkpoint_id, origin, url, wall_kind, locked_epoch, fence_key_kind ('document_epoch'), fence_key_value, frozen_clock_ms, created_at, state ('active'|'solved'|'resumed'|'abandoned'), capability_sha256, wall_budget_ms`. The `checkpoints` table inherits the session-scoped key (today `cp_hs_<epoch>_<parena>` collides across sessions and `save_checkpoint` is INSERT OR REPLACE — silent checkpoint destruction).

**State machine: `active` → `solved` → `resumed`; `abandoned` terminal.**
- **Initiate:** the two store writes (checkpoint + row) in **one transaction**; refuses when `active_handshake.is_some()` **OR** a row with `state IN ('active','solved')` exists (the durable guard — the memory-only guard double-mints after a crash); freezes clock + epoch, saves `cp_hs_*`, sets the page-realm gate closed.
- **The solved window:** on detecting the clearance cookie (the cookie-presence signal; `attestation.verify` optional probe), the solve arm (or the `await_clearance` poll) mints `cp_hs_solved_*` (solved document + jar) and writes `state='solved'` in one transaction. **Recovery detects solved-but-not-resumed and refuses to re-arm past it** — the human's solve is never silently undone by a pre-solve restore.
- **Resume:** **write-ahead ordering** — row `state='resumed'` first in one store transaction; the memory mutations (epoch++, thaw, `active_handshake=None` — attestation.rs:596-598) are idempotently replayable from the row. Crash-after-row-write: the row is truth. Crash-before: window above catches it.
- **Abandon (decided):** `attestation.abandon` writes `state='abandoned'` (audit; checkpoint retained), **thaws the clock, clears `active_handshake`** — honest return to agent control; a late capability-presenting solve against an abandoned row is refused ("handshake abandoned at `<ts>`; initiate a new handshake if a human is available").
- **`wait_budget_exhausted` (renamed from `human_abandoned`):** park semantics — the *agent's* budget expired, no human act occurred; bounded caller wait, unbounded handshake validity, checkpoint retained; solving stays legal while parked.
- **Crash recovery:** attach → `restore(cp_hs_*)` → epoch reconcile (the stored `locked_epoch` is truth — restore bumps unconditionally, shell.rs:1201) → re-freeze (after restore's pump) → re-arm from the row. The recovery mini-budget is an **explicit `mint_nav_budget()` whitelist entry** ("handshake-recovery restore") — 07's mechanical CI test otherwise rejects the build by design. Restore's own torn-state fix is composed with 07, not duplicated.
- **Loom:** on sidecar-driven resume the clearance cookie persists to Loom via `DaemonClient` with honest degradation (`loom_persisted: true|false` — never fakes success when the daemon is absent).

## 8. The mirror contract (with rate limits)

- **`mirror.state`** (the free poll): status + `__layoutVersion` + epoch — a number read. The client polls state and requests a frame when the version moves or after its own action.
- **`mirror.frame`** = **always the full fresh render** (serialize → update `tab.html` → `extract_actions` + `__screenshotSVG`, per frame, fresh; never `wait`-pumped — the pump violates the freeze and stales the action list). One semantics, once stated. (The v2's "steady-state serialization-hash compare" is dead — the compare's serialize alone measured 23 ms/tick on the adversarial page.)
- **Rate limits (server-enforced, not client-polite):** token bucket, min `mirror.frame` interval **≥250 ms per session**; single-render coalescing keyed on `__layoutVersion` (one render, N sends — shared second attaches are allowed); frame cap **2 MB default** with honest truncation (`truncated: true, dom_bytes: …, canvases_omitted: …` — never a silent crop); canvas embeds capped (k ≤ 2 default, placeholders + disclosure).
- **Measured grounds (critic B, prebuilt Nov-5 binary — lower bounds, R3 canvas-PNG confirmation open):** corpus page 77 KB SVG / 16-43 ms cold — benign at 1 fps; adversarial 10× DOM = **10.4 MB frame, 331 ms** — a full core at 3 fps; k planted canvases ⇒ unbounded cost before the freeze. The bucket refills at wall-clock rate (a slow frame auto-widens the interval); the cap bounds the payload class a page can plant.
- **XSS:** the SVG is untrusted page-derived payload — rendered as an image (`<img src="data:image/svg+xml;base64,…">`) or a strict tag/attribute allowlist; **never `innerHTML`**.
- **The canvas-wipe honesty sentence (in the contract):** "After crash-recovery restore, the mirror re-renders from the pre-solve serialized HTML; canvas rasters are not in the serialization, so canvas-backed surfaces render as blank canvases in the recovered mirror until the page redraws them."
- **Must-NOT-show:** server-enforced (§4.2) — the sidecar needs zero secret values; the challenge is solved in-session, `resume` ingests server-side and echoes names only; no paste box, ever.

## 9. Per-challenge-class capability (honest v1 statement)

| Challenge class | v1? | Lane | Honest statement |
|---|---|---|---|
| Same-document checkbox/button/select/text | **YES** | `act` (tested, occlusion-gated) | Supported. |
| Same-document slider (ddv1-class) | Route (~20 lines) | existing `__dragSelector` lane | "Supported **pending fixture proof** that the mirror reflects slider state — until then, solving may be blind iteration, disclosed as such." |
| Cross-origin frame checkbox (interactive Turnstile) | **NO** | needs frame-aware mirror + frame-qualified solve (per-frame `extract_actions`, frame-scoped solve, frame SVG projection; first-touch pump disclosed) | "Not yet addressable in the Rust lane — the checkbox lives in a cross-origin frame (`iframe` is an embed target; no descent). Frame support is sized new work, not 'zero engine changes.'" |
| Image-grid hCaptcha-class | **NO** | coordinate lane (point-within-element in the trusted cascade) | "Coordinate input lane not built — the canvas is *visible* in the mirror but not clickable. Deferred." (The blocker is the input lane, NOT topic-03 pixels — the SVG already embeds canvas PNGs.) |

## 10. The UX state machine

`challenge_detected → freeze_confirmed → mirror_rendered → human_solves → clearance_verifying → resumed` (+ `wait_budget_exhausted` park; `abandoned` terminal). Every state honest: what the agent was doing, what the challenge wants, the time budget, the epoch chain and every refusal verbatim (occlusion, stale, fence), the realm-clock display ("frozen (+0 ms)" or the declared pump, charged and disclosed), and what resume restores. `await_clearance` polls **local state only** (cookie presence, resume signal) — never a per-poll probe against the challenge-gated origin; one real probe at the end via `attestation.verify` (URL sourced from `active_handshake`; a body-less status oracle through the live jar, disclosed; canonical Rust semantics — the Python parity arm adopts it; the three drifted `what_next` strings fixed). Golden-state tests per display state.

## 11. T12-D1 implementation contract (owned by topic 12 — TOPICS.md:21)

The page realm can forge trusted events today (`__nativeClick`/`__activateSelector`/`__click`/`__clickPath`/frame-click/`dosh.click` page-reachable; the constructor gate alone is insufficient). **Mechanism (preference order):** (1) embedder-private dispatch — action functions as engine-side natives reachable only via the Rust/V8 embedder API; (2) closure-held lanes + one-time self-destructing `__registerHostInvoker` at context boot; (3) last resort, disclosed partial: stack-marker. Whatever host-reachable surface remains: slots **locked non-writable/non-configurable** (wrapper interception otherwise harvests the host key). Scope: both lanes' call sites (runtime.py:1521-1652, datadome.py:410; runtime.rs:1218-1295, step.rs:198-206, attestation.rs:140/:155), the minidom-internal global-slot callers, ~10 test files, and the stale packaged venv copy (448 KB vs 648 KB — single-sourced or fixed in both). **11-item test matrix:** (1) page `__nativeClick` → undefined/throws; (2) page `__activateSelector` → undefined/throws; (3) page `new Event(isTrusted:true)` → false; (4) `el.click()` → false; (5) `postMessage` MessageEvent isTrusted **unchanged** (spec-correct); (6) agent `act` → cascade isTrusted:true, both lanes; (7) sidecar `handshake.solve` → isTrusted:true; (8) **negative leg**: page-realm mint of a trusted click via ANY public surface fails (own-property surface fuzz); (9) anti-fingerprint: no `__nativeClick` on Element.prototype, `__`-global count below threshold; (10) occlusion gate stays green; (11) drag lane stays trusted. Ships as **its own PR, before the acceptance fixture's negative leg** (the `isTrusted:true` assertion is unfalsifiable while D1 lives). Topics 05 and 08 condition on it.

**isTrusted justification (source + process, never token-exclusivity):** the DOM Standard — isTrusted "indicates whether the event is dispatched by the user agent (as opposed to dispatchEvent())"; a human clicking the sidecar (a real UI widget of our UA) translated into the UA's own host-lane dispatch is dispatched *by the user agent*. Process: a genuine human physical decision + the out-of-band capability + the same fenced lane the agent uses (no privileged cheat lane).

## 12. Economics (honest model table; arithmetic verified)

Shared setup: V=$20, W≈$0.02, C₀=$20.02, O=$60/h=$0.0167/s, T_r~LN(μ=ln 120, σ=1), p_h=0.03.

| Model (what is metered) | Optimum | g at optimum | g(1200 s) | Saving |
|---|---|---|---|---|
| Hybrid (attention on success branch only) | B\*=C₀/O ≈ 20 min | $3.20 | $3.20 | 84.1% |
| Fully-metered (attention throughout) | hazard h(B\*)=O/C₀ ⇒ ≈78 min | $3.30 | $3.41 | ~84% |
| Fully-metered + solve-time | h(B\*)=O/(C₀−O·t_solve) ⇒ **75.7 min** @ t_solve=30 s | — | $3.90 | ~81% |
| Notification (notify-then-arrive; ~30 s metered) | B\*=∞ | $0.50 (at ∞) | $0.71 | 96.5–97.5% |

Robust across every model: **no tiny budgets** (small budgets strictly worse than no sidecar under full metering); **anything ≥ ~20 min is within ~11 cents of optimal** in every metered variant; under notify-then-arrive the budget's only job is slot reclamation. Default: **20-min floor**, config-visible V/O/budget. Corrected line items: the model-3 optimum is 75.7 min (the v2's "≈70 min" back-solves to t_solve≈97 s); the round-1 120 KB/frame PNG figure is dead (30× off topic 03's verified 4,916,624 B / 1,018,024 B base64 — any future PNG-frame decision cites 03's figures). Honest range: **$0.50–$3.30 per challenged task, 84–97.5% saving** — no false consensus claim.

## 13. PR decomposition (the "one PR" slice decomposes under its own directives)

- **PR-1 store + schema** — serve `--database` (consolidated with 08), the `handshakes` table, the checkpoints collision fix; **after topic 04's H6-v2 migration**; twin precondition: **08's dispatch-store threading PR** (the class, not the verbs; the mechanical `ShellStore::new` test; dead `execute_shell_command` deleted).
- **PR-2 WS authorization** — the unified attach predicate + per-frame capability + role allowlist + command-class rule + the input fence (intent labels, inner-command resolution, verdict shapes) + the default-session registration.
- **PR-3 mirror + solve verbs + bundle** — the rate-limited serialize-first mirror, `PumpPolicy`, the drag route, the golden-state-tested bundle, the 0600 capability file.
- **PR-4 T12-D1 closure** — topic-12-owned, before the acceptance fixture's negative leg.
- **Then the acceptance fixture** (§14). Same-PR rule: the first sidecar-capable PR ships with the attach predicate.

## 14. Test matrix (the acceptance fixture and its legs)

1. **Default-session leg:** REST initiate → sidecar attach `session_id:"default"` → mirror shows the challenge → solve → resume (the yield never lies).
2. **browser_shell-initiated kill-and-restart:** initiate via `{"command":"browser_shell","arguments":{"command":"attestation.handshake"}}` → kill serve → restart → the `cp_hs_*` row IS in the persistent store → recovery resume succeeds (the falsifier leg — without it the test goes green while the throwaway store lives).
3. **MCP refusal leg:** both arms (`browser_shell` payload + tool-name fallthrough) → `mode_refused` verdicts.
4. **REST N8 refusal leg:** `gate`/`cookies values=raw` refused on REST, WS (any role), MCP.
5. **Fence negative legs:** agent `act`/`browser_click`/`clock`/`gate` during handshake → `handshake_active`; **page `dosh.click` during handshake → authority error, epoch unchanged** (the page-gate revoke).
6. **The second click:** `__timerNow` unchanged across click 1 AND click 2 under default policy; the fixture's `setInterval` fired 0 times; with `pump_ms: 500`, advance ≤ 500 ms, charged to 07's `timers` bucket, displayed.
7. **Solved-window crash:** solve → kill before resume → restart → recovery detects `state='solved'` and resumes past it (the solve is preserved).
8. **Abandoned-solve refusal:** abandon → late capability-presenting solve refused; clock thawed.
9. **Double-initiate (durable):** initiate → restart → initiate again → refused (row-state guard).
10. **Two-session collision:** both `cp_hs_*` rows survive concurrent freezes.
11. **WS predicate:** foreign Origin refused; absent-Origin refused pre-08; own-origin sidecar admitted; `dosh attach` (Unix-socket Loom) unaffected.
12. **Capability refusals:** capability-less solve/resume refused; per-frame verification; `solved_by` bound to the presenting connection.
13. **Mirror:** rate-limit assertions (bucket ≥250 ms; coalescing; 2 MB cap truncation payload); `__timerNow` unchanged across mirror polls; XSS fixture (page-planted `"><script>` inert); golden-state display tests; `await_clearance` never emits per-poll probes.
14. **T12-D1 matrix:** the 11 items of §11, incl. the negative leg + surface fuzz.
15. **Loom degradation:** `loom_persisted:false` when the daemon is absent — honest, never faked.

## 15. Cross-topic contracts (bidirectionally booked)

- **07 (navigation budget):** `mint_nav_budget()` whitelist entry "handshake-recovery restore"; `pump_ms` → the `timers` bucket, refuse-the-pump-never-the-click; sidecar-reads tagging via 07's charge-site classification; the solve-lane pump flagged as a third pump site in 07's inventory; the recovery exception is 07's round-3 directive 8 from its side.
- **08 (proc hardening):** owns the dispatch-store threading PR (precondition twin of PR-1); the token disjunct of the attach predicate; the per-session token layer closes the driver-masquerade; H3v2 composes (`-32602` unknown names ≠ `mode_refused` policy verdicts).
- **03 (pixel raster):** any PNG-frame decision cites 03's verified figures; the mirror is SVG-push with §8's measured numbers.
- **05 (persona/passive-clear):** T12-D1 conditions its passive-clear rate; vault keying upgrade path ((origin, IP, JA4)).
- **04 (cookies):** H6-v2 migration lands before PR-1.
- **09 (parallel tabs):** parked-handshake sessions + the budget's slot-reclamation role.

## 16. Residual risks (verbatim, pre-08) and genuinely open items

**Residuals:** (1) any local process can attach and drive everything — unchanged today, accepted threat model; the capability is not a fence against local automation. (2) Mirror reads are loopback+Origin-gated but unauthenticated pre-08. (3) The consent capability is operator consent UX + one more layer against pages, not a local fence. (4) The sidecar is Rust-lane-only; the Python lane must not gain it. (5) The capability binds to the creating terminal — a driver that spawned the server reads the same stderr. (6) **MCP mode:** no sidecar by construction; initiate refuses; stdout is JSON-RPC (a capability print there would corrupt the protocol); stderr is agent-host-captured. (7) **CLI mode:** no sidecar; the console resume flow is the principal-acting-directly path (legal, stated). (8) **Daemonized serve:** stderr is a log plane; the 0600 file is the durable channel, plaintext-at-rest tradeoff disclosed.

**Open items (carried, not hidden):** (1) the R3 canvas-PNG mirror cost on a fresh build — the only outstanding measurement (10.4 MB/331 ms are pre-R3 lower bounds; ~4.9 MB/canvas base64 derived, needs build confirmation). (2) The frame lane for the flagship class — sized new work, out of v1 scope. (3) Slider mirror fidelity — pending fixture proof. (4) `handshake.solve` pump-fence behavior on a live Turnstile-class fixture (does the widget's state machine deadlock under `pump_ms=0` — measure). (5) Topic 04's H6-v2 migration before PR-1 (sequencing, not design).

## 17. Graveyard reference

43 entries with causes of death live in 05-revision.md (#1–28) and 09-revision-final.md (#29–43). Highlights: nonce-in-the-yield (delivered to the excluded principal); "nobody pumps" (falsified by the solve path's own +400 ms/click); the fixed epoch binding (refuses click 2 of its own 5-click math); the paste-box flow (wrong egress + cookie injection); the self-asserted role allowlist as enforcement; the hand-enumerated fence list; `nav_epoch`; stderr-only delivery; the three-value state machine; the unrate-limited mirror; the 120 KB PNG figure; the false economics consensus. Nothing rejected is silently dropped; nothing accepted rests on a graveyarded mechanism.
