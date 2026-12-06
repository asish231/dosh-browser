# Scores — 07-navigation-wall-budget (round 2 → verdict)

**Stage:** S4 SCORE, ROUND 2 | Critics A 7.3 / B 7.3 / C 7.8 → **7.47 → REVISE — ROUND 3 (final).**

## What survived
15/17 round-1 directives ANSWERED-VERIFIED (C's audit, ~35 spot checks, zero false claims); the two-tier split, the own-instance frame ledger, the freeze composition, the 40-min disproof, the Σ-double-count discovery, the B<T_doc corner, the charge-instrumentation cost (0.03-0.14% of one core at 120 sessions — Mutex sound, atomics unnecessary), and the futility arithmetic (19.45% at C=600s) all verified.

## Round-3 directives (final round)

1. **[BLOCKER — B1/A2] The frame-lane mint placement, resolved once.** "Mint at function entry" fires per `get_or_create_frame_runtime` call (the datadome solver's per-attempt loop re-mints unboundedly — B2 reborn); mint-on-create leaves the ≤16-doc pre-realm fetch uncharged (A2 reborn). Round 3 ships the provisional-ledger discipline: the pre-realm doc-fetch charged under the transport timeout (the consolidated item), the realm's ledger minted at CREATE (get-path early-return at :1527 exempt), sized to cover 16 sequential fetches (16s > B_frame=10s as sized — re-size honestly off frame-doc latencies, not main-doc fits).
2. **[MAJOR — A1] The clear-both fix covers all three lanes** (the link-click early return at :999; `load_document`/`goto` never clear the effect flags — stale submits survive arbitrarily many navigations as ghost POSTs with wrong-base resolution).
3. **[MAJOR — A3/C-i] Re-derive the Σ-identity with throttle_wait carved out** (the five-term partition; topic 09's composition broke the identity silently).
4. **[MAJOR — A4] Futility: initiation ≠ causation.** Heavy pages force agent-tier exhaustions → a 600s lockout on legitimate sites (never re-derived); the induced tier needs its own cumulative signal (C-n's exclusion leaves induced act-loops with zero signal, contradicting the v2's own Counterexample 11).
5. **[MAJOR — A5] The whitelist test's pins.** T2 defeated by one-hop indirection; T3 by whole-struct replacement; the goto_agent caller set unpinned (a page-effect seam through goto_agent silently regresses D9); `read::read` is a T1-pinned mint site with NO arming path (standalone, no Session, no configure_runtime).
6. **[MAJOR — C2] The cooldown needs `retry_after`** in the refused-mint return shape (a silent cooldown is the hang-disease); the mechanism moves from stress-text into H7'.
7. **[MAJOR — C3] The settle-at-return lifecycle contradiction.** Post-return charges (wait-lane, charged solve clicks) land in a closed ledger with no verdict surface; a budget-cut `wait` returns met:false with no budget reason. Ship the open-postage lane or the honest rule-5 truncation note.
8. **[MAJOR — C4] The topic-12 contract goes bidirectional** (the named pump_ms bucket; the solve-lane R≤0 admission decision; the recovery-restore exception — 07's v2 states none of the three).
9. **[MAJOR — C5] The PoW bit-chain corrected everywhere** (24.99@10s → 23.99@5s — 07's row 8 carries a one-full-bit-stale 23.99→22.99).
10. **[MAJOR — C6/B6] The screenshot carve-out goes bidirectional** (03's H7' still burns page wall with no command-ledger concept; 07's own D12 nav-phase enum still lists `screenshot` after C-g evicted it).
11. **[MAJOR — B2] The harness, actually runnable.** `/usr/bin/time -v` is illegal on this machine (BSD time — run it); the `dosh` binary isn't built; the censor policy for an unbounded lane; the 1.5× factor is underived fiat inside a pre-registration (derive or pre-register as fiat explicitly); the M=max-of-p95s statistic stands but fixture (a)'s 24s free-parameter floors the decision at 36≤45.
12. **[MAJOR — B3] The charge census.** ~40+ eval sites vs the 13 inventoried; `drain_runtime_telemetry` runs two engine evals (session.rs:379/:388) — the "pure Rust" claim is factually false; the enumerated-charge list the v2 condemns for mints is the same disease in its own charge design.
13. **[MAJOR — B4] Verdict surfacing to `browser_navigate`'s view** (built by `acd::acd_view` at session.rs:712 — named by neither artifact).
14. **[MAJOR — B5] Python parity honestly divergent.** Effect-navs and frame contexts verifiably exist in Python (runtime.py:1015/:1720; shell.py:513-517) and ~7 mechanisms are silent, not disclosed — the mint seam is one function (goto → read_live).
15. **[MAJOR — B7] The transport-timeout consolidation, owned by 07** (charges land in 07's ledgers; consumed by 01's client swap and 11's image lane); 05's stress item 1 (singleflight/robots/GCRA inside T_doc) answered.
16. **[MAJOR — B8] The effort re-sum stands** (~2,100-3,600 lines / 2-4 engineer-weeks vs the "300-400 lines" estimate — adopt the honest number; the M0-M7 sequencing B supplied).

## Verdict
**REVISE — round 3 of 3 (final).** The mechanism is sound and 15/17 directives verified; the failures are placement consistency (the frame mint, the clear-both lanes), cross-topic citation staleness (PoW bits, the screenshot carve-out, 12's bucket), and honesty-of-scope (the harness, the charge census, Python's silent divergences). All are text-and-contract fixes; the architecture does not change.

*Next: 09-revision-final → 10-scores-v3 → ACCEPT (final.md) or graveyard.*
