# Scores — 03-pixel-raster-pipeline (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A (adversarial) | B (feasibility) | C (spec) | Avg |
|---|---|---|---|---|
| Evidence | 8 | 8 | 9 | 8.33 |
| Feasibility | 7 | 6 | 7 | 6.67 |
| Impact | 8 | 8 | 9 | 8.33 |
| Novelty/Honesty | 7 | 8 | 7 | 7.33 |
| Risk-fit | 6 | 7 | 7 | 6.67 |
| **Critic total** | **7.2** | **7.4** | **7.8** | — |

**Overall: 7.47 → REVISE** (threshold 8.0; round-1 of 3).

## What survives (carries to v2 unchanged)
- The JS-paint-pass architecture direction (both lanes embed the same minidom.js via `include_str!`/boot seam; the Rust rasterizer H3 is correctly expected to lose on drift evidence).
- The degenerate-butterfly-rects bug (D1: Rust reads `rect.x`, JS emits flat — `occluded` always false today) — attacked from both sides, holds, plus it's empirically live in the `layers` command.
- The z-index:0 nested-counterexample correction (spec-verified by A).
- The dirty-rect bandwidth arithmetic (763,518 B/frame — A re-derived exactly).
- The encoder-rewrite-is-mandatory conclusion, the group-opacity counterexample, and the H6 infeasibility of full-frame streaming.

## Revision directives (v2 MUST address all — BLOCKERs first)

1. **[BLOCKER — A1] The painter must be unspoofable.** Empirically demonstrated: a page replaces `__screenshotSVG` → the host returns a fake "Payment Succeeded" SVG; zeroing `__box`/`__lines` hides an overlay; the override persists across navigation (contexts reused). The paint pass inherits this: `__paintPage` resolved by name at capture time on page-writable globals = page-controlled "evidence." v2 must: route capture through the `__HOST_TOKEN` closure-private gate (the mechanism the file itself already has), freeze/clone the painter at boot (evaluated from an untampered copy), and add spoof-regression tests (page mutates globals → capture still truthful). Cross-references topic 12's D1 (same disease class, different surface).
2. **[BLOCKER — B5] Cross-lane sync is a precondition, sequenced FIRST.** The stale venv minidom.js copy (448KB vs 648KB, 5,698 diff lines) is missing the `__HOST_TOKEN` isTrusted gate as its first hunk; zero tests assert import resolution. v2's stage 0: purge the copy + add a drift-gate test (embedded-JS hash / `__file__` resolution) + a Rust-lane embedded-JS check (~1 hour) — before any golden cross-lane test means anything.
3. **[MAJOR — A2] Stacking-context closure is incomplete.** `position:fixed` ALWAYS creates a stacking context (z:auto included — the engine's own motivating class), flex/grid items with z-index≠auto create contexts even when static, opacity<1 is spec-mandatory. v2 enumerates the full closure over the engine's SUPPORTED subset with counterexample fixtures for each rule.
4. **[MAJOR — A3] Fix the +8px shift by removing it — and enumerate the blast radius.** Critic A reproduced the D2 bug (box = lines + 8, all axes, all margin cases) and confirmed nothing compensates (elementFromPoint is a stub, clicks are selector-based). But do NOT shift `__lines` to match (that paints CSS-*wrong* boxes as truth, contradicting H5). Removing the shift corrects CSS with a mapped blast radius: gBCR, offsetLeft/Top, synthetic event clientX/Y, layers JSON — v2 lists each consumer with its test.
5. **[MAJOR — B2] Painter op-source completeness.** Five needed states don't exist: border shorthands never expand (T1 borders only work for longhands), gradients stay raw strings, **WebGL framebuffer is closure-private** (T2's "already true pixels" is half-false — the painter can't read it), no clip/scroll stack, no rounded-rect primitive. v2 adds these to the layout contract or demotes the affected tier content honestly.
6. **[MAJOR — B3] T1 text honesty: resample policy mandatory.** Narrow glyphs (i/l/j fold to I's 5-column bitmap) lose 6.48px/65% ink at fs=16 on the most frequent English letters; per-glyph position helper required (run records store only run-start x); no new glyph assets needed (hand-authored bitmaps are the sanctioned pattern) — but the disclosure must carry the counters and the policy decision.
7. **[MAJOR — B4] Collector sizing + identity.** 3–5 days realistic (not 1.5); `identity.rs` is the wrong tool (Rust-lane only, content-addressed over action targets, maps cleared per snapshot) — the collector holds engine-private node refs via `queueMutation`, not minted ids.
8. **[MAJOR — B1] Encoder prerequisite bundle costed.** Port (~0.5–1d) + block-boundary fixture + byte-identity golden + 12-test migration off the banned quickjs engine (~2–3 days total). The current R3 suite passes on quickjs and never crosses the 65,535-byte stored-block split — a corrupting port would pass today.
9. **[MAJOR — C1] Fix the live underclaim NOW.** `shell.py:1380` says "no canvas pixels" while the function it just called embeds canvas PNGs (Rust says the opposite on the same shared function) — a false disclosure shipping today; decouple the one-line correction from the T1 build.
10. **[MAJOR — C3] Budget interaction contract.** minidom.js never calls `__dosh_step` (fuel-exempt — grep 0 hits) so the paint pass charges zero fuel while wall-time double-charges the page; a wedged realm (watchdog disarmed by default) means the capture hangs with NO verdict. v2 defines the paint pass's budget accounting (host-side capture outside page wall-time, or an explicit carve-out) and the honest verdict on capture-timeout.
11. **[MAJOR — C4] T4 iframe compositing must not violate frame isolation.** Naive postMessage of child pixel buffers into the parent realm = cross-origin pixel disclosure + spoofed channel traffic; use the closure-private host-token pattern (cross-references topic 08/12's consolidated D1 fix).
12. **[MAJOR — C5] Reconcile screencast numbers with topic 12.** Topic 12 assumed ~30:1 PNG compression (120KB/frame) vs this topic's content-independent 3.5MB full frame — ~30× off, inverting H6's own verdict. v2 states the wire format (base64 vs binary — one, consistently) and the numbers both topics carry.
13. **[MINOR — A4] Derive (don't assert) the dirty-rect merge policy.** γ=1.25 and the 25% fallback are byte-negative at their own thresholds (4.0× payload jump at trigger) — v2 re-derives the merge/fallback policy from the rect-size distribution.
14. **[MINOR — A5] Encoder peak memory honestly derived.** Peak liveness is 4 full-size arrays (~62MB @4B/slot, ~122MB @8B/slot), not "75–90MB" — the rewrite-mandatory conclusion survives.

## Verdict
**REVISE — round 1 of 3.** The architecture direction and the bug discoveries hold (Evidence avg 8.33); the gaps are trust-boundary (the spoofable painter is a BLOCKER — the same class as topic 12's D1), tier-contract completeness (missing layout states, encoder bundle), and cross-topic number reconciliation (12's screencast math).

*Scores reconciled by the parent from 03-critic-{A,B,C}.md. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
