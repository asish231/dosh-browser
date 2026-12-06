# Scores — 02-css-cascade-engine (round 3 → verdict)

**Stage:** S4 SCORE, ROUND 3 (final) | Scorer: FINAL VERIFIER — independent spot-verification of the load-bearing code facts, then rubric scoring of the COMPLETE chain (04-scores + 08-scores + 09-revision-final as one design).

## Independent verification record (this session, repo read-only)

Every check below was re-run by the scorer, not trusted from 09-revision-final.md. **Zero mismatches.**

**(a) The `:3242` deletion safety + closure-hidden Cache A.** `grep -rn "__rules"` repo-wide (excluding vendor/`target/` foreign code) → **exactly one engine hit: the read at `minidom.js:3242`**; zero writers — deletion is safe and closes the prototype-pollution injection. `:2332` confirmed `var kf = {}` (plain object → `kf.__rules` resolves through `Object.prototype`; the vector is real); `:3236-3246` structure exact (`try{` :3236, `doc.__keyframes = kf` :3239, the `||`-read :3242, `} catch (e) {}` :3246 — the silent swallow). `__HOST_TOKEN` at `:51` sits inside the file's top-level IIFE (`(function (global) {`, line 2) — a closure-resident `WeakMap<Document, …>` is **page-unreachable by construction**: no property path exists to read, smash, or enumerate. `__keyframes` de-publish surface exact: :2330 (comment) / :3239 (write) / :5293/:5295/:5306 (readers).

**(b) The activeElement closure.** `_activeElement =` writes at **exactly :1602/:1627/:4124** (grep); `:4119-4127` is a `defineProperty` accessor with a **writable setter at :4124** (`this._activeElement = v`); zero `queueMutation` in :1587–1629 (focus/blur today bump nothing — correctly made new `__bumpCss` sites). Getter-only `activeElement` composes: WHATWG defines it read-only; the getter keeps its `|| body || documentElement` fallback chain; engine writers route through the closure setter. Nit (non-blocking): the readers at :1590/:1617 must also rewire to the closure getter — subsumed by the storage spec and inside the :1587-1629 range 09 cites as evidence.

**(c) The reflection no-ops.** `cssText` → **0 hits** in minidom.js; **no `hidden` IDL exists** (only `hasAttribute("hidden")` consumers at :2582 UA gate and :14412 occlusion gate; :13396 is input-`type="hidden"`, correctly disclosed as a different concern). The fixes are implementable as stated: the `className`/`id` IDLs at :1069+ already reflect via `setAttribute`, and `setAttribute` fires `queueMutation("attributes", …)` at **:1040**, with the style-attribute re-parse (`__parseFromAttr`, :1046-1048) already in place — the exact machinery a `cssText` setter needs.

**(d) The cost table at consistent d̄.** The v2's mixed-d inflation confirmed in 06 (unbucketed rows at d=25 × ~200 ns → "6 ms / 170 ms / 37×"); the rebuilt rows re-derived by the scorer: unbucketed getComputedStyle = 665×1.9×10 ≈ 12.6 k checks × 85–110 ns = **1.07–1.39 ms ≈ parity with today's measured 1.4–2.1 ms** ✓; bucketed cold = 10.6×1.9×10 ≈ 201 × 85–110 ns ≈ 17–22 µs + 20–60 µs map → **0.04–0.08 ms** ✓; unbucketed checkVisibility = 25 × 1.1–1.4 = **27.5–35 ms ≈ 6–8× today's 4.6 ms** ✓; eager DP = 2.49 M × 85–110 ns = **0.21–0.27 s** ✓. One d per table (d̄=10, d_max=25), measured check prices only — internally consistent.

**(e) Fixture (c).** css-transitions-1 §3 starts transitions only on computed-value change; before/after-change styles exclude declarative animations but **include** important-author → the masked inline write (0.5→0.5) starts nothing: the constant-0.5 golden is spec-correct, and (c′) (running transition above important-author per Cascade 5 §6.1 rung 1 > 4, snap at completion) is the correct demonstration of the rung. The winner key's element-attached slot matches §6.1's criterion order; the positional overlay at :2561-2563 confirmed as the named mechanism.

**(f) Stage-0.5 gates.** The pollution regression is a well-formed acceptance gate (post-deletion there is no inherited read to poison; the golden would catch reintroduction). Behavior-neutrality verified: `__collectStyleRules` (:2307-2327) colon-drops at :2320 — at-rule headers (all 39 fixture headers colon-bearing) die, so memoizing today's collector output cannot make gated rules live. The 1,973→1 counter is implementable via the existing `global.__` export pattern (`global.__hiddenCheck` :3615).

**(g) Residual risks.** Genuine, not smoothed: fixture monoculture traces to a measured repo fact (06: "testhtml/ contains exactly ONE capture"), with capture work priced in the timeline; the topic-06 seam is real (`__WR_DEVICE` at runtime.py:1032, `_device_block` :141-150 — verified) and the dependency is one-directional and disclosed; stage-4's dual-evaluator lockstep is deferred-to-build by nature, priced at 4–7 days; the 26-file QuickJS canary status is non-blocking (22 `from quickjs import` + 4 `import quickjs` = 26 union — verified).

**Also cross-verified:** topic-07 anchors exact (00-brief:4/:10 cnn 221 s + 45 s sweep cap; 04-scores:29/:31); the 4 V8 pin lines (:307/:338/:357/:381); the 7 display gates (:2789/:2838/:3059/:3085/:3177 `=== "none"`, :3505/:3600 `toLowerCase()`); Text setters :849/:854 (`this._text = String(v)`, no record — the retained-reference identity premise holds by JS string immutability); `__bumpLayout` plain writes :646/:653, `queueMutation → __bumpLayout` :675 (per-action cold recurrence), validation compare :2717; `styles.py:34-39` `applies_to_screen` + `:103-121` `inject_stylesheets` (`data-wr-external`); AGENTS.md no-Chromium rule (:28-30) intact and the design compliant; arithmetic 145+17+1+1+1 = **165**; timeline naive sum 23.5–44 → 18–35 planning / 23–44 strict (honestly reconciled).

## Dimension scores (0–10; the complete chain 04 + 08 + 09 as one design)

| Dimension | Score | One-line justification |
|---|---|---|
| Evidence (E) | 9.5 | Every load-bearing fact the scorer re-verified matched exactly (~35 checks, zero mismatches); three independent sessions reproduce the BLOCKER-class vector live on the production lane; measurement provenance labeled per source throughout. |
| Feasibility (F) | 9 | Implementable via patterns already proven in this repo (closure IIFE, `defineProperty` IDL reflections, `setAttribute`→record, `global.__` dump exports); line budgets, runner contract, day bands, and the 3–6-day 26-file migration all scoped; only nits: closure rewrite must also rewire the :1590/:1617 readers, stage-4 lockstep is inherently deferred-to-build. |
| Impact (I) | 9 | Moves Tier-0/1 directly: 48 live `!important` inversions + the 7 display gates (visibility truth), the pollution vector closed, 52–71% per-action cold-layout removal, reflection no-ops fixed, media truth, and the first real V8-lane test embodiment. |
| Novelty/Honesty (N) | 9.5 | Claims shrank under reproduction (70–85→52–71%; 37×→6–8×; 34→two labeled series; 167→165), every dead claim is in the Graveyard with cause of death; retained-reference identity validation is a genuinely novel third discipline; the closure-hidden-state invariant generalizes the topic-03 disease class into a written rule. |
| Risk-fit (R) | 9 | Injection closed by deletion + a pollution-regression acceptance gate; the read-mutate-restore forge closed by construction (no field); quarantine population re-derived (17–30); rendering-change contract disclosed with caps entries; cross-topic seams explicit; memory priced; every residual named, none smoothed. |

**Average: 9.2 ≥ 8.0 → ACCEPT.**

## Verdict

**ACCEPT.** All 13 round-3 directives are genuinely closed — each with a specification, a corrected number, or a deletion, pinned to file:line evidence that survives independent re-verification. The round-2 failures (reproduction hygiene, the injection vector hiding as a "dead branch," page-writable key state, unpriced memory/sequencing/timeline) are all answered, and the honesty posture improved *because of* the critique: the headline, the regression multiplier, and the recovery number all shrank to what the evidence supports. The design is implementable as written; every acceptance condition is a measurable golden. `final.md` is written as the acceptance artifact.

*Scored by the final verifier; next: TOPICS.md ✓ + STATUS.md update by the parent.*
