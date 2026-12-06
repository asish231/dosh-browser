# Scores — 12-human-handshake-sidecar (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A | B | C | Avg |
|---|---|---|---|---|
| Evidence | 7 | 9 | 9 | 8.33 |
| Feasibility | 6 | 6 | 7 | 6.33 |
| Impact | 8 | 8 | 9 | 8.33 |
| Novelty/Honesty | 6 | 7 | 7 | 6.67 |
| Risk-fit | 5 | 6 | 6 | 5.67 |
| **Critic total** | **6.4** | **7.2** | **7.6** | — |

**Overall: 7.07 → REVISE** (threshold 8.0; round-1 of 3).

## What survives
- The isTrusted constructor gate (critic A hunted the event-object token leak — the init-copy loop skips `__trusted`; the gate itself is sound).
- The restart-orphan finding (active_handshake memory-only), D2 (`attestation.verify` has no command route — confirmed absent in BOTH lanes, additive arm is a direct fit), the read-path pump purity, the zero-auth attach WS, and every H5 number to the cent.
- The spec-boundary adjudication: the sidecar IS the §6 Mirrored Sidecar (mirror_uri matches byte-for-byte); a human clicking our UA's real UI dispatched by the host lane is honestly `isTrusted:true` per the DOM Standard's wording (argued from source+process, NOT token-exclusivity — which critic A falsified).

## Revision directives (v2 MUST address all — BLOCKERs first)

1. **[BLOCKER — A2] The consent nonce fences no one.** The yield carrying the nonce is delivered over the WS to the AGENT DRIVER — the principal the consent must exclude; and the excluded page doesn't need the nonce: the engine's page realm has a real WebSocket client that sends NO Origin (ws.py:126-135, ws.rs), so a scraped page can connect to the attach WS and mint handshakes itself. v2 redesigns consent as: server-side handshake-scoped capability bound to an OUT-OF-BAND channel (the creating terminal — the only principal with a trust path), the page-realm WS client gets an Origin (or is denied attach), and the solve path requires the capability per-frame.
2. **[BLOCKER — A3] "Nobody pumps" is falsified by the sidecar's own solve path.** `apply_action` unconditionally calls `drain_timers` (runtime.rs:1316) — +400ms virtual timer time, fires due timers, runs injected scripts PER HUMAN CLICK on the "frozen" session. Timer-dependent challenges (all Turnstile-class) deadlock or run incoherently. v2: the solve path must be a freeze-aware action lane (a `handshake.solve` verb that skips the timer pump, or an explicit pump-fence protocol with the freeze), and the H4 test must cover the second click.
3. **[BLOCKER — B2] The server mode — the only mode with a sidecar — runs an in-memory store** (`ShellStore::new(None)`, dosh.rs:407): restart-survival unimplementable as scoped. AND the `cp_hs_<epoch>_<parena>` key collides across sessions (epoch starts at 1 per session; parena counters are per-engine; `save_checkpoint` is INSERT OR REPLACE) with no session identity in `HandshakeCheckpoint`. v2: session-id-keyed schema + the persistent-store wiring (cross-ref topic 08's same finding — consolidate) + the crash-recovery state machine critic B derived.
4. **[MAJOR — A1] D1's fix blast radius is ~60 call sites.** The exposed surface extends beyond `__nativeClick`/`__activateSelector`: `__click`, `__clickPath`, the frame-click lane, `dosh.click/type` — and the raw lanes bypass the read-only capability gate; attestation.rs's own cascade probe (:140/:155) uses the seam. Wrapper-interception hazard: slots must be locked non-writable or page JS harvests the host key. v2 ships the consolidated T12-D1 fix contract (host-only invocation via embedder-private dispatch; both lanes' sites: runtime.py:1495-1545, runtime.rs:1218-1295, step.rs:198-206, the diverged venv copy; 11-item test matrix) as a PRECONDITION — the sidecar's acceptance fixture is unfalsifiable while D1 lives.
5. **[MAJOR — B3] The staleness trap.** The ACD action list parses `tab.html` which only the `wait` pump refreshes — and the pump violates the freeze; as specified the second human click targets a phantom list. v2: mirror.frame is serialize-first (fresh `__serialize()` per frame); `screenshot` returns a disk path the browser page can't read (serve it inline); `__screenshotSVG` pays a full layout pass with canvas data-URLs (inflating exactly the challenge pages) — budget it; the XSS claim must treat page text surviving into the SVG.
6. **[MAJOR — B5] Nonce placement and the input fence.** Only per-solve placement works for watch-then-solve; the full failure-mode detection matrix (mismatch, expired, double-solve, double-resume, double-initiate, solve-after-abandon, wrong-session); AND the freeze fences nothing — `act`/`browser_click` are handshake-blind, so the agent's loop can race and desync the human's solve. v2: an input fence (handshake-active sessions reject agent-initiated act commands with an honest verdict) — without it the nonce is decorative.
7. **[MAJOR — A5/C4] The epoch-bind breaks on click 2.** The fixed `expected_epoch=locked_epoch` binding refuses the second solve click (every click bumps `document_epoch`) — self-inconsistent with the 5-click solve math. v2: the handshake carries a solve-scoped epoch protocol (bump-with-inherit or fence-exempt actions). Also `human_abandoned` misnames the actor (the AGENT's budget expired, not a human act) → `wait_budget_exhausted`; and the spec's "persists the resulting clearance cookie in Loom" is unimplemented (attestation.rs has zero loom references).
8. **[MAJOR — A4/B4] The Rust act lane can't address Turnstile's iframe checkbox at all** — the flagship v1 claim is unsupported. Drag-with-dx/dy is cheap (~20-line route, zero engine change — ACD already detects slider handles) but slider FEEDBACK is unverified; coordinate clicks are absent (`elementFromPoint` returns body). v2: the caps entry mis-attribution corrected (the blocker is the INPUT lane, not topic-03 pixels — the SVG already shows canvas PNGs); the honest v1 capability statement per challenge class; the coordinate-click route specified.
9. **[MAJOR — C3] The must-NOT-show invariant must be server-enforced.** The attach WS executes ANY command (server.rs:318-346) — the sidecar can flip the N8 `secret_reveal` gate (shell.rs:2209-2217) and read raw cookies. v2: a server-enforced sidecar allowlist (solve/inspect/frame only); the gate policy derived (no elevation needed for usefulness; elevation stays an out-of-band operator act).
10. **[MAJOR — C5/B6] The minimum-viable slice ships ONLY with the Origin+Host check in the same PR** (pages can drive the naked WS today); the residual risks stated verbatim (local processes unfenced; mirror reads unauthenticated pre-08; nonce = consent UX not a local fence; sidecar Rust-lane-only while Python allows 0.0.0.0).
11. **[MAJOR — A6] H5's economics honesty.** The models do NOT all agree (notification: $0.50-0.71, 96.5-97.5% saving; attention-priced: $3.2-3.3); the hazard-optimum correction (78 vs 20 min) is worth ~11 cents per task (flat curve — practically inert where it claims bite). v2 carries the model table with each model's assumption stated and drops the false consensus claim.
12. **[MINOR — C2/B1] isTrusted justification re-based** (source+process, not token-exclusivity); D2's three sizing facts (URL-sourcing as a cookie-jar oracle, the Rust/Python verification-semantics divergence, the third drifted `what_next` string); restore composition (atomic with topic-07's nav_epoch rework; the re-arm hook — no session-load path exists today).

## Verdict
**REVISE — round 1 of 3.** The architecture and honesty verdicts are largely sound (Evidence avg 8.33) and the spec-boundary adjudication clears the design; the failures are the consent model (the nonce fences no one — a BLOCKER), freeze-awareness (the solve path pumps the frozen realm — a BLOCKER), and persistence reality (in-memory serve mode + key collisions — a BLOCKER).

*Scores reconciled by the parent from 03-critic-{A,B,C}.md. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
