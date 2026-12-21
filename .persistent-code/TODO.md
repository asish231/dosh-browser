# TODO — dorabash.in opens

## Done (evidence in EVIDENCE.md)
- [x] Map the full Chrome protocol from public reference (read-only) — CONTEXT_MAP.md
- [x] Prove the orchestrate flow mints staged cf_clearance under accelerated virtual time (E1)
- [x] Test reload / f_tk GET / md-mdrd POST with the staged clearance (E2–E4: all challenged)
- [x] Eliminate the stack-line hypothesis (E5); scan for exposed hash fn (E6: none)
- [x] Land 6 commits of general engine fixes this session (81994865, 474ed343, e93eaf9f,
      bab352a0, 6765dcdc) — suite 391/391
- [x] Ledger: 2 limitation reports filed + protocol mapping appended

## Open — the single gate
- [ ] Widget VM: name the exact host value the SET writer should store
      (offline replay /tmp/ott/nrun.js: fix the Array.from(undefined) at line ~531,
      then close the widget 16-step bootstrap shim, then read the D/H dump + slot k)
- [ ] Implement that value natively; verify: errs=0, complete posted, token received,
      f_tk exchange succeeds, reload renders real content (title != "Just a moment...")
- [ ] Re-run full suite; commit only my hunks; push

## Blockers
- Sub-agent quota exhausted until 2026-12-24 (swarm unavailable; main-agent sequential passes)
- The remaining instrument is the offline Node replay — harness plumbing work
