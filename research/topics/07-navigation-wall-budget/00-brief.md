# Brief 07 — Navigation Wall Budgets (Deadline Math)

## Problem
No default per-navigation wall/CPU budget exists on the read/MCP path. `docs/DOSH-HEAP-PRESSURE-PIPELINE-PLAN.md:195` (Future D): "dosh read still has no default per-navigation wall budget (the cnn.com 221s class); the watchdog (set_time_limit) exists… the MCP server does not arm it by default." `doshgentv8/DOSH-STATE-WEAVE-PLAN.md` §8: "`wall_limit: 0.0` default disarms it… Full arming by default is deferred." The V8 watchdog exists (`set_time_limit`/`wall_limit` — the facade bug where `set_memory_limit` silently disarmed an armed watchdog was already found and fixed per `benchmarks/bench-heavy-sites-v8-20261107.md`). Heavy pages: nvidia.com class exceeded 256MB caps and timed out; cnn.com took 221s; the QuickJS era hit 45s sweep timeouts.

## Evidence base
- Watchdog exists and works when armed (`doshgentv8` facade: `set_time_limit(0.5)` → while(true){} interrupted at 0.50s — benchmark evidence).
- The Rust `wait` command polls `__advanceTimerClock(50); __drainTimers()` under the session lock (`shell.rs:1560-1562`, `:499`) — a budget design must compose with this loop.
- Fuel metering exists (WASM liftoff fuel 10,000,000 default; patch 0003/0010 story — host-seam overlays today).
- Existing caps: 45s wall cap per page in the sweep harness (config, not engine).
- Related Rust failure: `skillion::test_proc_runner_wall_ms_timeout_kills_hanging_child` — the proc runner's wall-timeout kill does NOT write an `error` verdict to the audit (timeout enforcement incomplete) — the same "budget without honest verdict" disease.

## What the research must answer
1. **The budget model:** what are the right default budgets, and what exactly do they bound? Candidates: wall-clock per navigation, wall-clock per script pass, CPU (fuel) per script, per host-call, per JS-eval in `apply_action`. Derive the composition: a navigation = fetch + N script passes + M host calls — the budget must compose without double-charging. Propose the default values WITH derivation (e.g., from the benchmark distribution: p50 page 0.5s, p95 3.5s, pathological 221s — derive a default that bounds the tail at ~2× p95 while never killing a healthy heavy page; state the false-kill tolerance).
2. **GCRA/leakage math (required, worked):** the project already uses GCRA rate governance (Phase 5: per-origin cost ledger). Derive the GCRA equations (theoretical arrival rate, burst tolerance, level equations) for a *deadline* lane: when does a budget consumer get throttled vs killed? Show the arithmetic with concrete numbers (e.g., budget B=30s, quantum q=50ms pump ticks — derive max overage detection latency).
3. **Honest verdict contract:** what does a budgeted-out navigation return? (HTTP-499-style honest result: `budget_exhausted {wall_ms, fuel_spent, phase}`, never a fake 200, never a partial page presented as complete — compose with the "stop lying on failure" audit findings: `mark_runtime_loaded` must move inside the success branch, `session.rs:665-682`).
4. **Composition with the existing watchdog seams:** exactly where the budget arms (MCP server path, shell `open`, `goto`, the `wait` poll loop) and where it disarms (checkpoint/restore must re-arm, fork inherits remaining budget or fresh budget — derive which).
5. **The proc-runner fix:** the same deadline lane must write `error` verdicts on timeout (the failing test is the acceptance criterion).
6. **Test plan:** synthetic hang fixtures (infinite loop page, slow host call, infinite rAF chain), budget-bound assertions, and the CNN-class regression target (221s → bounded, honest).

## Success looks like
A one-PR design: budget plumb-through points (file:line), default values with derivation, the honest verdict JSON contract, GCRA/leakage arithmetic, fork/restore composition rules, and the test suite that proves a hung page can no longer stall an autonomous loop silently.
