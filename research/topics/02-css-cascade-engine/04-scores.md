# Scores — 02-css-cascade-engine (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A (adversarial) | B (feasibility) | C (spec) | Avg |
|---|---|---|---|---|
| Evidence | 8 | 7 | 8 | 7.67 |
| Feasibility | 6 | 6 | 7 | 6.33 |
| Impact | 9 | 9 | 9 | 9.00 |
| Novelty/Honesty | 8 | 8 | 6 | 7.33 |
| Risk-fit | 6 | 6 | 8 | 6.67 |
| **Critic total** | **7.0** | **7.2** | **7.6** | — |

**Overall: 7.27 → REVISE** (threshold 8.0; round-1 of 3; not graveyard-eligible).

## What all three agree is SOLID (carries to v2 unchanged)
- The problem is real and bigger than the audit said: **dead-rule share is 90.8%** (604/665, alive=61) — critic A reproduced the composition exactly and found 130 more dead rules the research missed (112 Vue scoped-CSS selectors fail the no-digits attribute regex; 8 keyframe offsets; 10 space-free chains).
- The `!important` inversion bug is real and severe (48 live poisonings; the ladder fix direction is right once corrected).
- The an+b predicate survived 1,449 brute-force cases with zero mismatches; the `:has()` inversion, the specificity-tuple proof, and the `:4264` self-match violation (Selectors 3 §8.1) all hold.
- The tokenizer hardening (H2) and single-source media state (H3) directions survive.

## Revision directives (v2 MUST address all — BLOCKERs first)

1. **[BLOCKER — A1] Cache-invalidation contract.** The doc-version-keyed cache is unimplementable as written: `Text.data`/`nodeValue` setters (minidom.js:849/:854) mutate style text with NO mutation record — `styleEl.firstChild.data += '.secret{display:none}'` leaves the version unmoved. v2 must derive the mutation-visibility closure (enumerate every DOM write path that can change collected rules: text setters, attribute setters, node insert/remove, inline-style writes) and the re-validation cost (2 version bumps/keystroke × full-recalc estimates) — or key the cache on collected-rule content hashes instead of doc version.
2. **[BLOCKER — B3] Lazy+bucketed, not eager-batch.** Per-call math: eager-batch = 3.94M checks (~0.1–0.5s) for ONE `getComputedStyle` vs lazy+bucketed ≈ 0.01–2ms — a ~70× (n/d) pessimization on the six per-element hot sites; ancestor-walkers regress ~10× without bucketing. v2 specifies the two-cache keying split (per-element computed cache vs doc-level rule cache) and its invalidation.
3. **[BLOCKER — B1] Change surface + test embodiment.** 31 touch points (9 collector sites, 12 computedStyle callers, 4 declaration-parse paths, 3 matchMedia sites, styles.py/runtime.py), not 3. All four test files consuming test1.html bypass the minidom engine entirely (`js="never"`) — v2 must add engine-mode regression fixtures FIRST (its per-stage test1 run has zero existing embodiment) and enumerate which of the 31 sites each stage touches.
4. **[MAJOR — C1/A4] Correct the cascade ladder.** v1's quoted ladder REVERSES the normal tier (spec: normal author > normal user > normal UA; Cascade 5 sorting is §6.1, not §6.4 — §6.4 is Layers, which the design ignores). Transitions DO exist and sit ABOVE `!important` (critic A verified `__parseTransitionShorthand`/`__startTransition` at :5236-5290 are live — the research read a stale comment). v2 ladder: transitions > important-author > animation > author-normal > user-normal > UA-normal; plus the inline-important path and `!important`-in-keyframes (ignored per css-animations-1) holes.
5. **[MAJOR — A3] Sibling-index cache correctness.** "Renumber the affected parent" breaks on moves (one appendChild mutates two parents, :415), replaceChild (net-zero childNodes.length, :463-465), and text-node-ref insertions — v2 must derive the cache contract over the actual mutation API surface or use live computation with the batch optimization only where safe.
6. **[MAJOR — B4] At-rule quarantine during sequencing.** The stage-2→3 window turns dead `@media (max-width:640px){.hide-on-mobile{display:none}}` rules into live ungated desktop-applied rules. v2 adds the quarantine guard: at-rules apply ONLY when the media evaluator ships in the SAME stage.
7. **[MAJOR — B5/C6] Viewport: four literals, three geometry truths, one owner.** screen :11924 omitted from `__mediaState`; dpr:2 duplicated from :11937 (recreating the dual-literal anti-pattern inside the fix); `prefers-*` are MQ Level 5 not 4; the persona seam `__WR_DEVICE` (runtime.py:1032) exists and is never wired to `__mediaState`. v2 declares topic-06 ownership of the persona triple and consumes it via the seam; coordinate wave order.
8. **[MAJOR — C3] `:hover` deferral justification is factually wrong.** Trusted pointerover/mouseenter sequences fire on every action (:1296-1306, :13931-13934) — the engine HAS pointer state. The deferral needs an honest three-way coherence story (media says no-hover, CSS says never-match, events say hovered) or a minimal hover-state implementation in the media/CSS state.
9. **[MAJOR — C4/C7] Disclosure + evaluator state home.** The 42 pseudo-element/webkit drops need caps-manifest entries — and the two lanes' caps manifests already contradict each other today (workers/SW entries): v2 specifies the caps schema addition AND the lane-sync mechanism. The single evaluator spans a Python/JS boundary: v2 names the state home (a `__mediaState` JS object mirrored to Python via the existing device seam, or a shared config load — pick one and specify).
10. **[MINOR — B2] Load size costed: +1,240–2,030 net lines (~703–738KB)**; drop the "QuickJS-class" hedging (banned engine); reconcile the V8 recalc figure against per-action budgets (topic 07). Note mksnapshot amortization as mitigation.
11. **[MINOR — B6/C8] Unification semantics.** `querySelector("DIV")` matches today (:4282/:4287) but stylesheet `DIV {}` never does (:2383); class matching lowercases in cascade (spec-wrong); the research's attribute-case recommendation contradicts the spec it quotes. v2 states the unified core's case-sensitivity table (tag/class/attr per HTML semantics) and the flips it forces, disclosed.
12. **[MINOR — C4b] Tokenizer must classify legacy single-colon pseudo-elements** (`:after`×28/`:before`×16 in the fixture — zero `::after`), not misclassify them.

## Verdict
**REVISE — round 1 of 3.** The research direction is validated (Impact 9.0 across all critics); the failures are contract-completeness (cache invalidation, lazy costing, change surface), spec precision (ladder, citations), and disclosure hygiene (caps, hover story). The reviser must answer all 12 directives; anything it cannot answer goes to the topic's graveyard with cause-of-death.

*Scores reconciled by the parent from 03-critic-{A,B,C}.md; every directive cites its source attack. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
