# Scores — 03-pixel-raster-pipeline (round 2 → verdict)

**Stage:** S4 SCORE, ROUND 2 | Critics A 6.8 / B 7.0 / C 7.8 → **7.2 → REVISE — ROUND 3 (final).**

## What survived
The frozen-binding layer (structurally sound — all painter dependencies are IIFE closure-locals, empirically verified); the encoder/port arithmetic (all numbers re-derived and confirmed: 57 blocks, 62.7MB current, 15.98MB port); the stage-0 sync need; the +8px removal direction; the collector's style/class coverage; 12 of 14 round-1 directives answered with measurement; and the wire-number reconciliation (the corrected base64 numbers).

## Round-3 directives (final round)

1. **[BLOCKER — A1/B1] The tamper-scan does not close the class. Empirically demonstrated three ways:** (a) a plain `childNodes` write removed a payment overlay with the scan 100% green (the painter reads the tree through page-visible state — the unbounded read set is the hole); (b) a Proxy accepted via `appendChild` fired its get-trap **77× inside the trusted capture** with zero scan anomalies (gOPD forwards to the target); (c) the scan's own detector is spoofable (`getOwnPropertyDescriptor = () => undefined`) and builtin-method swaps ran page code inside the trusted capture 71×. Round 3 abandons scan-of-page-state for **structural closure**: the painter reads closure-private layout state (the capture builds its own snapshot from the tree through a page-unreachable reader — e.g., a brand-checked WeakSet of engine-internal nodes, or a serialize-time tree walk over non-overridable internals), snapshotted builtins for any reflection the capture needs, and the descriptor-scan demoted to a tripwire, not the boundary. Derive the WeakMap/brand alternative B named.
2. **[BLOCKER — A5/C-A5] The tamper-deny contract, closed both doors.** The fail-closed verdict disclosed in caps + rule-6 text (zero hits today); the SVG fallback **forbidden** after `layout_tampered` (the round-1 BLOCKER reopens through the fallback door); the two verdict enums merged into one.
3. **[MAJOR — A2] The scan list incomplete even as a tripwire** (`__layoutFont` :13349/:13401/:13416, `doc.__scrollExtent` :13324 — named by 05-revision's own stress target 2); the cost honesty (the correct per-element proto-walk is ~10ms, 7× the stated constant).
4. **[MAJOR — A6/B-seams] The canvas collector seam** (canvas draw ops produce zero mutation records → the screencast serves stale canvas frames) + the two bypass seams from round 2 (top-layer promotion, scroll) — all three in the collector's field list.
5. **[MAJOR — B3] One occlusion model.** The painter-vs-inspector disagreement (D20) cannot be "disclose" — the flat model gates actions today (`occluded_by:` refusals); fixing D1 arms the butterfly cache with flat-model verdicts contradicting the painter. Ship the shared `__buildZList`.
6. **[MAJOR — B2] The fourth +8px consumer** (`__fullyVisible` :3551-3575 — the only consumer mixing shifted `__box` against unshifted `scrollY`/`innerHeight`; an 8px false-visibility band today that the fix flips) + the completed per-consumer test table.
7. **[MAJOR — B4] The drift gate, non-vacuous.** The Rust `include_str!` self-test fires only on stale binaries (build-then-test CI = vacuous) — move to a boot-time check; the negative control; the Python path-resolution assumption stated (one assumption from tautology); the "fails today" claim corrected (the editable install wins today).
8. **[MAJOR — B5] E1/E2 CI-enforceable** (the Σ classified == rastered_total identity; schema-completeness; the `painterRev` hash of the embedded JS) — "code invariant" is discipline, not mechanism.
9. **[MAJOR — C1/07] The capture's budget ownership goes bidirectional** (charge the command ledger R_cmd, not the page's nav budget — 03's H7' adopts 07's row 6; both artifacts cite the same rule).
10. **[MAJOR — C-D12/A7] The topic-12 numbers propagation** (the parent's TOPICS.md directive stands — 12's round-3 must carry 4,916,624/1,018,024 B and 39.33/8.14 Mbit/s); the golden scope statement (within-persona byte identity) wired to topic 06's fixture-persona.
11. **[MAJOR — B6] Effort re-sum adopted** (~19-29 days honest, vs 15-22 + unpriced mandatory) and the stage-1/2 golden sequencing hole closed (stage-1 baselines depend on stage-2's H2b' — re-sequence or re-baseline).

## Verdict
**REVISE — round 3 of 3 (final).** The v2's evidence culture is the strongest in the program (two empirical harness passes, honest self-corrections), but the spoof-closure claim failed empirically three ways — the round-3 fix is structural (closure-private layout state), not another scan. Everything else is contract completion.

*Next: 09-revision-final → 10-scores-v3 → ACCEPT (final.md) or graveyard.*
