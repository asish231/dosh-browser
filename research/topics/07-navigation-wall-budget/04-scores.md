# Scores — 07-navigation-wall-budget (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A | B | C | Avg |
|---|---|---|---|---|
| Evidence | 8 | 8 | 9 | 8.33 |
| Feasibility | 7 | 6 | 7 | 6.67 |
| Impact | 9 | 8 | 8 | 8.33 |
| Novelty/Honesty | 7 | 8 | 6 | 7.00 |
| Risk-fit | 6.5 | 6 | 5 | 5.83 |
| **Critic total** | **7.5** | **7.2** | **7.0** | — |

**Overall: 7.23 → REVISE** (threshold 8.0; round-1 of 3).

## What survives
The core diagnosis (per-eval caps cannot bound the sum; the session-lock amplifier; the no-timeout discovery), the H4 anchor (failing proc test independently reproduced 3×), the H5 disproof (epoch is a mutation counter — all 7 bump sites confirmed + critic A's 8th), the lognormal honesty (SE(σ)=0.185, rule-of-three), the inheritance-over-fresh principle, the 48.3s overage arithmetic, and the virtual-clock discovery (rAF/transitions burn no navigation wall — false-kill classes are parked time and wait-inheritance, not animations).

## Revision directives (v2 MUST address all — BLOCKERs first)

1. **[BLOCKER — A2] Arm BEFORE the fetch, or the cnn-class hang survives.** `goto` fetches at session.rs:639-643 (no timeout) BEFORE `process_fetch_result` (`:647`, the proposal's arm point) — the first eval boundary never arrives if the fetch hangs; the ledger never exists. v2 arms the deadline before the fetch (and/or adds a transport-side timeout — cross-ref topic 01: NetworkEngine has none) and the bound becomes B+h+T_ser with T_doc bounded explicitly.
2. **[BLOCKER — B1] The frame lane is unarmed.** `get_or_create_frame_runtime` runs a full unbounded `run_scripts` (session.rs:1548, reachable via `frame.eval`/datadome, result discarded with `let _ =`) through NONE of the arm points. v2 arms frame realms with their own ledger (or a shared per-navigation arc).
3. **[BLOCKER — C1] Discharge the deadline-vs-spent ambiguity with the pause rule.** Charge ONLY executed-work wall (evals, host calls, doc fetch); never poll sleeps, think time, or parked/frozen time — a 20-minute human handshake (topic 12 freeze) must NOT return budget_exhausted. Derived pause rule adopted; the idle-animation question dissolves (virtual clock verified).
4. **[MAJOR — A1] The mint-point whitelist missed an 8th site.** `attestation.resume` bumps the epoch in BOTH lanes (attestation.rs:596 / attestation.py:465). v2 ships a mechanical whitelist test (grep-derived, CI-enforced) and derives the restore-at-R≤0 corner (state.restore runs `load_document` evals; naive `min(T_eval, R)` DISARMS the watchdog — the trap re-enters through the path it analyzed).
5. **[MAJOR — A3] Count admissions, not evals.** `ran_count` is success-only AND the dead-src variant (`None => continue`) runs zero evals counting zero errors — 10,000 dead-src tags = 8.33h invisible. v2's two-cap answer: admission cap + eval cap, both lanes (Python's `ran += 1` is success-only too).
6. **[MAJOR — A4] The disarm family.** `set_time_limit(0.0)` disarms (verified); negative R disarms naturally; NaN silently disarms; `WR_NAV_TIMEOUT_MS=inf` PANICS today at eval time; and H4b's own endorsed fix (`min(manifest_wall=0, R)` = 0) reintroduces the trap, regressing the existing `.max(0.1)` floor at skillion.rs:938. v2 derives the guard set (finite, positive, clamped) as invariants with tests.
7. **[MAJOR — A5] Defend B=45s honestly.** "Harness parity" is hollow — the benchmark's own cnn row (221s) proves the "45s wall cap" config line never functioned. v2 defends the default on fiat + pathological bounding (the only rigorous ground), and discloses the fit's honest confidence (rule-of-three: data supports ≤12.5% claims).
8. **[MAJOR — A6/C-DDoS] The retry-bait abuse case.** Budget-burning is page self-harm — but anti-bot pages WANT self-harm: up to ~74 retry attempts/hour × 48.3s ≈ 99.9% session-lock occupancy. v2's verdict contract carries a futility signal (per-session cumulative retry accounting with an honest `budget_exhausted_repeat` terminal verdict).
9. **[MAJOR — B2] Mint-on-click.** Every action-induced navigation (click-link :999, apply_action goto :1253, `__WR_NAVIGATED` :786, submits :827/:855) flows through the mint seam — pagination act-loops mint fresh 45s per click, handing the session-lock bound back to the page. v2 decides: action-navs share the navigation arc (sub-budget) vs mint-with-disclosure; derive both and pick with the retry-bait math.
10. **[MAJOR — B4] The ledger can't live "in Session."** `run_scripts` executes on a runtime CLONE with no Session handle. v2 adopts the `Arc<Mutex<NavLedgerState>>` injected via `configure_runtime` (the existing `seam.0.*` slot pattern) + the five lifecycle rules (settle on nav return, restore `set_time_limit` default, wait re-arms, refuse admission at R≤0, never pass 0.0).
11. **[MAJOR — B6] Lane parity.** Python has ZERO nav-sum budget while the motivating benchmark numbers were Python-lane measurements. v2 specs the Python arming (runtime.py run_scripts/goto) with matched defaults.
12. **[MAJOR — B7/C2] Verdict surfacing is currently invisible.** read.rs:115 hardcodes `"errors=0"` in the view; MCP consumers only see `.view`; the Ok-vs-Err shape is unpinned (`if let Ok` at session.rs:667 drops the partial DOM on Err and returns blank-200); `runtime_loaded:false` breaks the lazy-load contract at 9 sites; `scripts_ran/skipped` can't express the all-erroring page; rule-5 needs a retrieval path. v2 specs the verdict in view + trace (`caused_by` linkage) + caps + a `scripts_ran` disclosure field separate from the doc-loaded flag.
13. **[MAJOR — C3] `fuel_spent` is a phantom meter.** `__dosh_step` has zero call sites in minidom.js; the only real bound today is wall (`shell.rs:2048-49` self-discloses `native_fuel_patch_linked: false`). v2 removes fuel from the v1 verdict or labels it `unavailable`.
14. **[MAJOR — C4] Cross-topic ownership table (11 rows).** 05's PoW safety was derived against the 10s per-eval default (07 moves it a full bit; `min(manifest, R)` kills PoW mid-hash); 03's critic C demanded a `phase:"screenshot"` carve-out; 12's freeze composes via the pause rule. v2 carries the consolidated table with an owner per row.
15. **[MAJOR — C5] The shipped-default doc contract.** Reusing `WR_NAV_TIMEOUT_MS` for the nav sum is a silent semantic break; today's comment "lies in its heading and confesses in its body"; SITE-SWEEP-LIMITATIONS.md:28/:86 ("config, not engine") drifts on ship day. v2 specs the knob name, its documented default, and the doc updates.
16. **[MINOR — C6] The ledger needs a reason column** (schema shell.rs:173-181 has none — reason rides the error string); the fix covers the "proc wait failed" sibling and passes partial `bytes_out`.
17. **[MINOR — B5] GCRA cut from v1.** cost.rs is a passive SQLite ledger (no GCRA — premise corrected); the real GCRA (rate_limiter.rs) is already ON for politeness; on the synchronous `block_on` host-call lane, budget-GCRA only injects budget-charged wait. v1 ships per-call h + total B; tiered-h per critic A's straddler analysis (FK(3s)=47.5%/call on straddler endpoints — tiering moves the straddle point; deadline-coupled cancellation is the immune design).

## Verdict
**REVISE — round 1 of 3.** The mechanism is right and the anchor is red-green honest (Evidence 8.33); the gaps are arming completeness (three BLOCKERs: pre-fetch, frame lane, pause rule), trap-closure (the disarm family), and surfacing (the verdict must be visible to MCP consumers, not just JSON).

*Scores reconciled by the parent from 03-critic-{A,B,C}.md. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
