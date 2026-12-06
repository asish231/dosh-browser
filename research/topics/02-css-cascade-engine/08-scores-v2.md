# Scores — 02-css-cascade-engine (round 2 → verdict)

**Stage:** S4 SCORE, ROUND 2 | Critics A 7.5 / B 7.2 / C 7.6 → **7.43 → REVISE — ROUND 3 (final).**

## What survived
10/12 round-1 directives ANSWERED-VERIFIED (C's audit) with measurement; the ladder order now spec-correct (§6.1 items 1>4>5>6>7>8 — verified against primary text); the tokenizer; the media evaluator design; the anti-oversell honesty (~29 rules, present and unsold); the persona-seam write-once contract; the QuickJS-lane discovery (26 files verified by union); and the fault-injection discipline.

## Round-3 directives (final round)

1. **[BLOCKER-class — A1] The `:3242` branch is not dead — it is a live prototype-pollution injection vector.** Proved on the facade: `Object.prototype.__rules = 'POISONED'` → the branch returns the poison, the string throws inside `__computedStyle`, and the surrounding `catch(e){}` silently kills animation registration (layout 2,472→847ms). Zero writers repo-wide → deleting is safe AND closes the injection; Cache A's insertion must specify **own-property storage** or it recreates the hole.
2. **[MAJOR — A2] The cold-layout headline does not reproduce.** Fresh-context controls: 2,472/2,483/3,339/2,721ms vs the v2's 4,111-4,587ms (n=2). The structure survives (~66% walk share) but the attribution is overstated: honest removal **52-71%**, not 70-85%; and cold layout recurs **per action** (every mutation bumps the version) — state it.
3. **[MAJOR — A4/B1] The cost table at consistent d̄.** The unbucketed rows use d=25-28 while the bucketed row uses d̄=10, inflating the headline regression ~2.5× (at consistent d̄, unbucketed getComputedStyle ≈ parity with today, not 6ms); every row pads checks at ~200ns vs the measured 85-110ns; Cache A's validation discipline specified (dirty-flag vs hash-on-read — the two contradict; hash honestly priced at 0.02-0.5ms/consultation; the CSS-in-JS source-storm net-negative case addressed); `__cssVersion` is doc-global so the write→read agent lane is **cold by construction** — the user-facing figures are the cold ones.
4. **[MAJOR — B2] Cache A's memory priced** (0.4-0.6MB per fixture page from the census; 12-100MB across the 24-page corpus; 60-480MB at topic-09's 120-resident ambition) + the lazy-decl mitigation (~34 rules functionally apply).
5. **[MAJOR — C1] `doc.__cssVersion` is page-writable** (the round-2 BLOCKER from C: the "exactly one writer" audit checked only engine call sites — the same disease as topic 03's `__box`). The key field goes behind the host token / closure-hidden state.
6. **[MAJOR — A5/B3] The activeElement hole's full closure.** Both proposed fixes survive `document._activeElement = el` direct writes; only closure-hidden state closes them. AND the reflection-surface audit (the unaudited dimension: `el.hidden = true` and `el.style.cssText` are silent no-ops — no IDL reflection — enumerate the class).
7. **[MAJOR — B4] Sequencing: Cache A-lite lands at stage 0.5.** The largest measured win (the dead branch) is currently stage 3, behind two stages that keep paying it.
8. **[MAJOR — B7/C-minor] The touchpoint bijection** (6 orphaned sites including the 7 display gates the `!important` fix flips, `styles.py:103-121` — part of Cache A's own key, and the H3' seam `runtime.py:141/:1032`); the case-flip synthetic fixtures + caps entry (the 0-measured surface is spec-derived, disclosed).
9. **[MAJOR — C2] Fixture (c) asserts a spec-phantom transition.** css-transitions-1 §3: transitions start only on computed-value change — an `!important`-masked inline write starts nothing. Fix the golden.
10. **[MAJOR — C3] The media-split rendering-change contract.** The 20 TRUE/18 FALSE/110-rule influx is measured but no artifact states the page RENDERS DIFFERENTLY (more browser-faithfully; visibility changes both directions) — H8' carries the caps entry.
11. **[MAJOR — C5/C6] The winner key gains §6.1's Element-Attached Styles criterion** (`#a` would beat `style=` in the stated mechanism); the recovery-29 golden's state-reproducibility (the 12 colon-dropped assume transient-state pseudos matchable → the mandated 5→34 golden is state-unreproducible as written); the arithmetic (145+17+4=165 ≠ ≈167).
12. **[MAJOR — C-D10/B6] The topic-07 reconciliation restored (dropped silently)** and the harness designed, not asserted: the 26-file QuickJS→V8 migration scoped (3-6 days honest), the runner contract, the banned-engine oracle policy, the "0 engine lines" contradiction resolved.
13. **[MAJOR — B8] The timeline stated** (18-35 engineer-days from the v2's own component budgets).

## Verdict
**REVISE — round 3 of 3 (final).** The architecture and the measurement discipline are the program's best (live V8, fault injection, honest shrinkage); the failures are reproduction hygiene (the headline), the injection vector hiding as a "dead branch," page-writability of the new key field, and the unpriced memory/sequencing. All bounded.

*Next: 09-revision-final → 10-scores-v3 → ACCEPT (final.md) or graveyard.*
