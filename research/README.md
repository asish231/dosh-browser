# DOSH Research Program — Final Summary

**Program complete: 12/12 topics ACCEPTED, 0 graveyards.** Every topic cleared the 8.0 threshold within the 3-round cap (propose → prove → 3 critics → score → revise → re-prove → 3 critics → score → final revision → final verify).

## Verdict table (final)

| # | Topic | R1 | R2 | R3 (final) | Verdict |
|---|---|---|---|---|---|
| 01 | tls-fingerprint-parity | 6.80 | 7.43 | **9.00** | ACCEPT — final.md |
| 02 | css-cascade-engine | 7.27 | 7.43 | **9.20** | ACCEPT — final.md |
| 03 | pixel-raster-pipeline | 7.47 | 7.20 | **9.00** | ACCEPT — final.md |
| 04 | cookie-origin-isolation | 7.13 | 7.27 | **9.20** | ACCEPT — final.md |
| 05 | cloudflare-turnstile-lane | 7.13 | 7.73 | **8.40** | ACCEPT — final.md |
| 06 | persona-coherence | 7.20 | 7.20 | **9.04** | ACCEPT — final.md |
| 07 | navigation-wall-budget | 7.23 | 7.47 | **9.00** | ACCEPT — final.md |
| 08 | skillion-proc-hardening | 7.00 | 7.67 | **9.00** | ACCEPT — final.md |
| 09 | parallel-tab-execution | 7.13 | 7.10 | **9.10** | ACCEPT — final.md |
| 10 | agent-memory-semantic-query | 7.47 | 7.53 | **8.20** | ACCEPT — final.md |
| 11 | image-subresource-loading | 7.00 | 7.57 | **9.00** | ACCEPT — final.md |
| 12 | human-handshake-sidecar | 7.07 | 7.37 | **9.20** | ACCEPT — final.md |

**Average final score: 9.03.** ~90 agent runs; 194 markdown artifacts; 7.0 MB of research; every final.md is a self-contained, implementable design with verified file:line evidence, worked math, priced effort, test matrices, and cross-topic contracts.

## The 12 accepted designs (one line each)

1. **TLS parity (01):** wreq Chrome-146 lane (measured: two emulation stacks converge byte-for-byte) + the immediate SSRF closure (redirect-hop re-check + from-scratch resolver, no wreq dependency) + the cookie adapter with §5.4 ordering + the transport-aware attestation report with the identity label. ~30–52 wd.
2. **CSS cascade (02):** the tokenizer → selector core → closure-hidden two-cache architecture → corrected ladder (transitions > important-author > animation > author > user > UA) → media evaluator on the persona seam → pseudo-class tranches → at-rule quarantine; the `:3242` prototype-pollution vector deleted (65–70% cold-layout win); ~18–35 d.
3. **Pixel raster (03):** the structural closure (brand-checked WeakSet, engine-private child registry, closure-private layout state, snapshotted builtins — all three spoof vectors dead by construction) → the paint pipeline with one occlusion model → tier ladder with enforceable metadata → byte-honest screencast; ~21–32 d.
4. **Cookie isolation (04):** the origin-keyed store with three projections (wire/js/agent-evidence), HttpOnly abort-not-strip, §5.4 ordering imposed, the candidate-domain index, fork copy-then-diverge, the loom dead-code repair; ~8.5–12.5 d.
5. **Turnstile lane (05):** M0 kill-switch (both lanes replay archived artifacts with zero rewriting — no plumbing needed), the six-state verdict contract with stale_clearance, the clearance vault on the session-store substrate, the pre-registered θ calibration with the politeness envelope; M0 ≈ 1 wk, honest-detection lane ≈ 3 wks.
6. **Persona coherence (06):** the producer/store (0600+O_EXCL), the seed hierarchy with Rényi-2 fleet-safety bounds, the page-unreadable protocol, persona=146 with the claim-age clause and maintenance contract, the 48-row migration, the coordinate-keyed dither; ~75–155 d (Slice 0 quick-wins ≈ 1 wk).
7. **Navigation budget (07):** the spent-accumulator charge model with the pause rule, the two-tier mint, the provisional frame discipline (B_frame=30s), the trap guards, the futility cooldown with retry_after, verdict surfacing to view/trace/caps/acd_view; ~2,100–3,600 lines / 2–4 wks.
8. **Skillion hardening (08):** the gate lattice (latent-not-live confirmed under the strongest hunt), the mode matrix (serve=proc-disabled default), the normative custody/pin ceremonies with informed TOFU, argv-exec as the rules condition, the audit write contract with the unified verdict enum, the 31-row acceptance matrix; ~8–10 d.
9. **Parallel tabs (09):** the registry-based pool, reserve-at-admit two-writer ledger, P_nav=20 permits with the three-arm liveness contract (RAII + forced reclaim), the key-opaque GCRA fix, per-class lease renewal, the honest moat sentence with firing bounds; ~1,700–2,700 lines.
10. **Agent memory (10):** the scoped-store persistence wiring (the production `:memory:` hole closed), BM25 with the dual-arm Rule 5 + suffix-s stemmer, the text_hash migration with the count-terminated ladder, both bridge fixes, the diff-wake monitor with the 1,616× token saving; ~1,900–3,400 LOC.
11. **Image loading (11):** Phase 0 = the Python gating fix (10 ungated entry points; the cloud-metadata exhibit as the regression test), the batched drain-pass timing against 07's cap, the spill-resume design, the positive survivor acceptance, the tracker fetch-and-discard contract; ~2.0–2.8k + 1.2k test LOC.
12. **Human-handshake sidecar (12):** the five-mode capability matrix, the command-class rule (the N8 REST attack fenced today), the MCP fence with the mode verdict, the pump-fenced solve lane, the handshakes schema with the six-state machine, T12-D1 owned; ~3 PRs minimum slice.

## New bugs the research found (beyond the audit) — the implementation backlog

**Engine (minidom.js):** `!important` inverts decisions (display:none!important renders VISIBLE); `:3242` is a live prototype-pollution injection vector; 90.8% of fixture CSS is dead (604/665 rules); specificity is base-10 (11 classes beat 1 ID); `__screenshotSVG` is page-spoofable (empirically: fake "Payment Succeeded" SVG); the +8px `__box`/`__lines` split corrupts click targeting; `childNodes` is a writable own array (a spec deviation); CryptoKey clone fails today (`_raw` non-enumerable, for-in drops it → every crypto.subtle method throws on a clone); `document.cookie` returns HttpOnly values today; `toDataURL` returns a canned PNG while `getImageData` reads real pixels (a probe-able inconsistency); `matchMedia` always false contradicts the DPR claim; Permissions.query→granted-for-everything breaks the Permissions spec; the page can mint trusted events (`__nativeClick`/`__activateSelector`/`__click`/`__clickPath`/`dosh.call` — all public globals); `__isElementOccluded` resolved by name (page-replaceable occlusion gate); `el.hidden`/`cssText` are silent no-ops.

**Rust lane:** the screenshot lane resolves page-writable globals by name; strata JSON shape mismatch (`rect.x` vs flat keys — `occluded` always false); the redirect-hop SSRF bypass (302→private IP, page-drivable today); `verify_dns:false` (static-A→169.254.169.254 passes, no TTL-0 needed); the attestation JA4 reference constant has no preimage (2.45M+11.9M hashes, three independent runs); every Rust transport record defaults `initiator_type:"fetch"` (net.apis IS the ledger today); `state.diff`'s `unwrap_or_default` jar-wipe on corrupt checkpoint; the frame lane is unarmed (result discarded with `let _=`); `record_audit` swallows insert failures; the proc timeout drops its audit row; `kill_on_drop` leaves no terminal row; `ShellStore::new(None)` at five dispatch sites (per-command throwaway stores); the reserve-at-admit wave vacuity; the GCRA `acquire()` that never loops (a burst amplifier); the blocking `rx.recv()` global serializer (41 sites); 32-bit loom session ids; the `/health` quickjs engine claim (server.py:321); the `WR_NAV_TIMEOUT_MS=inf` panic.

**Python lane:** the NetworkEngine is dead code (10 ungated entry points; the cloud-metadata theft exhibit runs end-to-end); engine fetches egress without the session proxy (split-IP); the injected-script fetch path is env-gated/cookie-less/NetworkEngine-bypassing; the empty-domain cookie wildcard (replays to every host — reproduced 3×); profile.py restores host-only as subdomain-matching; `PartitionedCookieJar` has zero callers; the telemetry key-case bug (`initiatorType` camel read vs snake stored); `browser_slice` always reads page-head (no offset param); the DoshShell `:memory:` hole even under the loom daemon; the loom reattach dead-code match; `session.py`'s success-only script counter; the 22 test files on the banned QuickJS; the stale venv minidom husk (10,520 vs 14,691 lines).

**The two lands-NOW items (one-line fixes, tracked in TOPICS.md):** shell.py:1380's false "no canvas pixels" disclosure, and the venv minidom purge + drift-gate test.

## Cross-topic contracts (the implementation order's dependencies)

- **T12-D1 (host-lane closure)** — owned by 12, before its fixture's negative leg; 05 and 08 condition on it.
- **Topic 07's transport-timeout consolidation** — owned by 07; consumed by 01 (client swap), 09 (liveness), 11 (image straggler bound).
- **Topic 04's store** — the seam 01's cookie adapter implements; 10's monitors and 12's clearance-resume inherit the loom repair.
- **Persona = 146** — owned by 06; consumed by 01 (the TLS profile), 11 (DPR/W srcset), 05 (the halt-list).
- **The verdict enum** — 08 owns `run_id`/`timeout_killed`; 07's `budget_*` and 09's `nav_permit_*` members ride the same registry; one parent-level addendum (C ≥ 724.5s) lands on 07's side.
- **Topic 03's H0′ (the drift gate)** — the precondition for 06's JS-side rows and 11's M1.

## Suggested implementation order (from the dependency graph)

**Week 0 (lands-NOW + preconditions):** the two one-line fixes; the venv purge + drift gate (03-H0′); the T12-D1 host-lane closure PR (12); the SSRF redirect-hop + resolver fix (01 — ships independently, this week).
**Then the P0 spine:** 07 (budgets — everything depends on its ledger), 08 (the RCE close — 1 afternoon for the fail-closed gate, ~8–10d for the full contract), 04 (the cookie store — the seam for 01/10/12).
**Then the front door:** 01 (the wreq lane + persona-146 re-pin), 06 (the persona producer + Slice 0), 05 (M0 kill-switch first — 1 wk).
**Then the engine core:** 02 (the cascade — Cache A-lite first at stage 0.5), 03 (the structural closure + paint), 11 (Phase 0 gating + the lane).
**Then the differentiators:** 12 (the sidecar slice), 09 (the pool), 10 (persistence + BM25 + monitors).

*Full detail per topic: `research/topics/<topic>/final.md`. Program status: `research/STATUS.md` / `research/TOPICS.md`. Audit: `docs/AUDIT-*-2026-11-29.md`.*
