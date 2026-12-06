# Proposal — 07-navigation-wall-budget (v1)

## Internal reasoning

**What the evidence actually implies.** The audit says "no default per-navigation wall budget." Code truth is more precise, and the precision matters for the design:

1. A **per-eval** wall watchdog exists, works, and IS armed by default on both lanes: the Rust lane arms `WR_NAV_TIMEOUT_MS` (default 10s) at `Runtime` construction (`dosh-browser-core/src/runtime.rs:796-801`), the Python lane arms `WR_JS_TIME_LIMIT_MS` (default 10000) on every context (`webresearch/engine/runtime.py:44-48`, `webresearch/config.py:157-165`). The engine arms it per eval inside `eval_raw` (`doshgentv8/core/src/lib.rs:1679-1685`) via the process-wide supervisor (`doshgentv8/core/src/watchdog.rs`), and each eval starts with `cancel_terminate_execution()` so a terminated isolate recovers on the next eval (`lib.rs:1673`, error surface `Err("interrupted")` at `lib.rs:1846-1855`).
2. What does NOT exist is the **navigation sum**: `run_scripts` executes up to `MAX_SCRIPTS = 120` script evals (`runtime.rs:26`, loop at `:1090-1117` — an eval error is counted and the loop *continues*, which is the graceful-degradation property) plus `drain_timers`' 25 timer passes + 4 clock advances (`MAX_TIMER_PASSES = 25`, `runtime.rs:27`, `:896-910`), plus document-load/boot/dispatch/serialize evals ≈ **163 evals per navigation**, each allowed its full per-eval budget. The benchmark proves the sum is the problem, not any single eval: the T2 gauntlet measured huggingface.co total wall at **54s under a 30s per-eval budget** (`benchmarks/bench-stress-gauntlet-20261108.md:95-103`) — the per-eval cap did not bound the total. cnn.com's 221s is a sum of bounded pieces.
3. Worse, the sum has an **uninterruptible term the watchdog cannot see**: host calls execute synchronously inside the eval (the bridge handler runs on the eval thread, e.g. `host_fetch` at `runtime.rs` dispatch), and the V8 `terminate_execution` flag is honored only when control returns to JS — a hanging host call runs to its own end. The main `NetworkEngine` reqwest client is built with **no timeout** (`network.rs:160-163`); only `fetch_script_source` uses a 3s-timeout client (`runtime.rs:1006-1008`). So a stalled subresource fetch inside page JS stalls the navigation at OS-TCP mercy (~75s+ per call), and an M-call page multiplies that. Today's worst case is genuinely unbounded in two dimensions: N × per-eval-budget, and M × unbounded-host-call.
4. The concurrency amplifier: the MCP server holds `Arc<Mutex<Session>>` (`mcp.rs:221`), so a hung eval inside `wait` (poll loop at `shell.rs:1534-1578`; its `timeout_secs` — 5s default, clamp 30s — bounds *polls*, not the eval at `:1560`) or inside `goto`/`read` blocks **every other MCP command on the session**. A navigation budget is therefore not just page hygiene; it is the session lock's starvation bound.
5. The same disease exists in three other seams, all verified this turn: (a) the proc runner's timeout branch kills the child honestly but returns `Err` via `drive_async(...)?` **without** `record_audit` (`skillion.rs:1157-1236`; the success path audits at `:1218`, the nonzero-exit path at `:1214`, the timeout path audits nothing) — the failing test `test_proc_runner_wall_ms_timeout_kills_hanging_child` asserts the missing `error` verdict and I reproduced it FAILED (panics at `skillion.rs:1421`); (b) `mark_runtime_loaded` is called outside the `run_scripts` success branch (`session.rs:668-678` in `process_fetch_result`, same shape in `goto_html` `:866-889`), so a page whose scripts failed is still flagged runtime-loaded; (c) the JS skillion runner **overwrites** the resident runtime's per-eval budget with `manifest.cost.wall_ms` and never restores it (`skillion.rs:937-938`) — a silent budget-tightening leak (the wasm runner snapshots/restores capability gates but not fuel/time, `:1003-1010`).

**What a naive solution gets wrong.** Three naive moves, all wrong:
- *"Just set a default `wall_limit` everywhere"* — that arms the per-eval watchdog, which is already armed (10s) and demonstrably does not bound the navigation (T2: 30s per-eval → 54s total). It also cannot see host-call hangs (point 3).
- *"Bound the tail at 2× p95 = 7s, hard kill"* — the brief's own tail target is right as a *degradation threshold*, wrong as a kill: the heavy-finite class (huggingface: 23–54s depending on per-eval budget) would be false-killed. A budget that kills healthy-heavy pages converts a slow success into a partial failure and trains autonomous loops to retry-pointlessly.
- *"One budget number for everything"* — per-eval caps, per-host-call caps, and the navigation deadline are three different mechanisms protecting three different things (one script, one call, one navigation). They must nest, not replace each other.

**What THIS architecture rewards.** The repo already has every primitive needed, so the rewarded design is composition, not invention: the process-wide watchdog supervisor (sorted-deadline Condvar loop) is exactly the right shape for a navigation deadline *if the deadline is armed in Rust and checked at eval boundaries* — because the engine already returns to Rust after every eval (163+ free checkpoints per navigation), the check costs nothing. The existing GCRA governor (`rate_limiter.rs:13-100`) is the right shape for the host-call *rate* lane. The existing honest-verdict machinery (`record_audit`, `RunScriptsInfo.error_messages`, the audit "error" verdicts the JS runner already writes at `skillion.rs:967-969`) is the right shape for `budget_exhausted`. And the document-epoch counter (`session.rs:681`) already increments per navigation — the budget ledger gets its identity for free. The project's honesty rules are load-bearing here: a budgeted-out navigation must never be a fake 200, never a partial page presented as complete, and the audit must say `error` — the failing proc test is the acceptance criterion for the whole contract.

---

## Hypotheses

### H1 — Absolute per-navigation deadline, enforced in Rust at eval boundaries, with an honest `budget_exhausted` verdict

**Mechanism.** A `NavLedger { deadline: Instant, spent_ms: u64, phase: NavPhase, sub_meters: … }` lives in `Session` (Arc-shared, so it survives runtime swaps and forks — the fresh-engine-disarm precedent is the fixed facade bug, `doshgentv8/py/src/lib.rs:127-130`). Arm points, all verified seams:
- `Session::process_fetch_result` (`session.rs:649`) — the single seam through which MCP `browser_goto`/`browser_navigate` (mcp.rs:295 → dispatch.rs:47 → `session.goto`:633 → `:647`) and the shell `open`/`goto` paths flow;
- `read.rs:47` (the CLI `dosh read` path creates its own `Runtime` at `:44`);
- the `wait` poll loop (`shell.rs:1534-1578`): each poll's eval (`:1560`) charges the ledger;
- `skillion.rs:937-938`: replace the overwrite with `min(manifest wall, remaining)` and **restore** after the run (mirroring the wasm gate snapshot/restore).

Check rule: after every `engine.eval` return inside `run_scripts`/`drain_timers`/the wait loop, if `now ≥ deadline` (or projected end exceeds it), stop admitting work, serialize the current DOM, and return the honest verdict. Nested arming: each eval's watchdog is armed at `min(T_eval_default, R)` where R = remaining nav budget — first-to-fire wins, so the deadline is enforced even mid-eval with overage bounded only by the uninterruptible host-call term (see H3). The verdict contract:

```json
{ "ok": false, "error": "budget_exhausted",
  "wall_ms": 45012, "budget_ms": 45000,
  "fuel_spent": 8_421_133,
  "phase": "scripts" | "timers" | "host_call" | "serialize" | "doc_fetch",
  "partial": { "title": "...", "blocks": 16, "actions": 100, "scripts_ran": 41, "scripts_skipped": 22 },
  "runtime_loaded": false }
```

Never a fake 200, never a partial page presented as complete: `mark_runtime_loaded` moves inside the success branch (fixing the `session.rs:668-678` finding), `RunScriptsInfo` gains `budget_exhausted: Option<…>`, and the audit ledger gets a `budget` verdict class alongside `ok`/`error`.

**Predicted outcome.** cnn.com: 221s → ≤ 45s + overage ≤ 48.05s (see Math), returning 16 blocks of partial content and an honest verdict; the healthy corpus (p95 3.5s) is untouched (0/27 false kills measured, ≈3×10⁻⁷ modeled — see Math); a hung page can no longer stall the `Arc<Mutex<Session>>` indefinitely — the session lock is guaranteed back within B + overage.

**Feasibility.** Effort: medium — ledger type + plumb-through at the 4 seams + verdict plumbing in `process_fetch_result`/`goto_html`/`read` + `mark_runtime_loaded` move ≈ 5 files, ~250 lines with tests. Risk: false kills of unmeasured heavy-finite pages (mitigated by H2's admission tier and the configurable knob); test churn where tests assert current lying behavior (`goto_html` marks loaded on script failure — those tests must be *updated to the honest contract*, which is the point).

**Evidence that would prove/disprove.** Prove: (a) re-run the 28-site benchmark with the budget armed — all healthy sites ≤3.5s unchanged, cnn bounded ≤48s with verdict; (b) hang fixtures (below) bounded; (c) `mark_runtime_loaded` absent on the exhausted path. Disprove: any healthy corpus page regressing in rendered content or tripping the budget; or the overage guarantee violated (wall_ms > B + h + q).

**Math (worked).**
- *Worst case today (why per-eval capping cannot work).* Evals per navigation: 1 `__load` + ~8 pre-boot + 1 MINIDOM_JS + ≤120 scripts (`MAX_SCRIPTS`, runtime.rs:26) + 1 dispatch + 25 timer passes + 4 advances + 1 notify + 1 serialize + 1 title ≈ 163 evals. With per-eval cap T: worst nav = 163·T + M·h_host. At T=10s: 1630s ≈ 27.2 min, and h_host is *unbounded* (no reqwest timeout, network.rs:160-163) ⇒ no finite bound exists. Formally: per-eval capping bounds max-of-parts; only an absolute deadline bounds the sum.
- *Default budget derivation (B = 45s, T_eval = 5s).* Distribution from the verified 28-sample table (bench-heavy-sites-v8-20261107.md:26-57), sorted: 0.1, 0.1, 0.1, 0.1, 0.3, 0.35, 0.4, 0.48, 0.49, 0.5, 0.5, 0.6, 0.78, 1.0, 1.0, 1.1, 1.2, 1.2, 1.3, 1.5, 1.5, 1.9, 2.1, 2.2, 2.4, 3.2, 3.5, 221 (seconds; n=28).
  - p50 (nearest-rank ⌈0.5·28⌉ = x₍₁₄₎) = **1.0s**. (The brief's "p50 0.5s" comes from a broader corpus; I derive under both.)
  - p95 (⌈0.95·28⌉ = x₍₂₇₎) = **3.5s** (Hyndman-interpolated 3.395s).
  - Healthy max = 3.5s; pathological P = 221s; tail ratio P/p95 = 63×.
  - Fit lognormal T ~ LN(m, σ²). With m = p50 = 1.0: σ = ln(p95/p50)/z₉₅ = ln 3.5/1.645 = 1.2528/1.645 = **0.7613**. Extrapolated p99 = m·e^(z₉₉·σ) = e^(2.326×0.7613) = e^1.771 = **5.9s**. (Under the brief's m = 0.5: σ = ln 7/1.645 = 1.1829, p99 = 0.5·e^(2.326×1.1829) = 0.5·e^2.7516 = **7.8s**. Both < 10s.)
  - *T_eval (per-eval cap) = 5s*, from the T2 gauntlet's marginal-cost table (huggingface total vs per-eval budget: 30s→54s, 10s→30s, 5s→28s, 1s→23s): the pathological script burns min(natural, T_eval) once — raising T_eval 1s→5s costs 5s of total, 5s→10s costs 2s, 10s→30s costs 24s. 5s sits past the knee; error-set is budget-invariant and the title survives at every level (T2), so 5s loses nothing measured.
  - *T_admit (script-admission stop, H2) = 10s* = 2·T_eval: two heavy-but-healthy scripts always fit, and 10s > p99 under both fits (5.9s, 7.8s) — the soft tier clears the extrapolated healthy tail with ≥22% margin. The brief's "~2× p95" = 7s target is satisfied by the *phase* bound: no new script pass is admitted after 10s, so the pathological tail is cut at ≈2–3× p95 of *admitted work*.
  - *B (hard) = 45s*: the heavy-finite class at T_eval=5s measures 28s (T2); the "never kill a healthy heavy page" requirement gives B ≥ 1.5 × 28 = 42s; round to **45s = the existing sweep-harness cap** (bench method, bench-heavy-sites-v8-20261107.md:8) — moving the cap from config into the engine, one number everywhere.
  - *False-kill tolerance, derived.* FK(B) = Pr[T_complete > B | healthy] under the LN fit: with m=1.0, σ=0.7613: z = (ln 45 − ln 1)/0.7613 = 3.8067/0.7613 = 5.001 ⇒ FK = 1 − Φ(5.0) = **2.9×10⁻⁷**. With m=0.5, σ=1.1829: z = (3.8067+0.6931)/1.1829 = 3.804 ⇒ FK = **7.1×10⁻⁵**. Target FK ≤ 1% ⇒ satisfied by ≥4 orders of magnitude under both fits; measured FK on the corpus = 0/28 (cnn is the pathological class by definition). Stated tolerance: *a page needing >45s of engine+network work is outside the healthy class by policy; it gets partial content plus `budget_exhausted`, never a fake 200.*

### H2 — Two-tier degradation: admission stop at T_admit, bounded drain, serialize-what-rendered

**Mechanism.** Inside `run_scripts`, the script loop checks wall time before *admitting* each next script (fetching its source, translating, eval'ing): past T_admit = 10s, no new passes run; `drain_timers` and serialization proceed under their own mini-budgets charged to the same ledger, and the verdict reports `scripts_skipped`. Hard kill remains B = 45s (H1).

**Predicted outcome.** Heavy-finite pages (huggingface-class) return at ~10–13s instead of 28–54s, with the same *rendered* content the T2 sweep observed — T2's error-set invariance ("the one slow script dies either way; the error set is budget-invariant", gauntlet :100-103) predicts admission stops are safe. Pathological pages (cnn) skip most of the ad-stack and return honest partials far under the hard bound.

**Feasibility.** Small-medium: one gate in the `run_scripts` loop + ledger charge for drain/serialize + tests. Risk: **the T2 evidence does not actually prove this** — T2 varied per-eval budgets (every script still *ran*, just truncated), while an admission stop means scripts 42..120 never execute. Deferred/module scripts (the loop defers modules to the end, runtime.rs:1082-1089) are exactly where modern SPAs hydrate content.

**Evidence that would prove/disprove.** The module-hydration fixture (test plan): a page whose visible content is built by the 60th deferred module script. If the 10s-stopped render loses content the full render has, T_admit must scale (per-script projected-cost admission: stop when Σ running cost > remaining R) or the tier is disproven in its simple form.

**Math.** Content-safety margin: at T_admit = 10s, admitted scripts consume ≤10s; drain+serialize ≤ 25+4 passes each capped by remaining budget R = B − t. Worst tier-2 wall = T_admit + Σ drain evals × min(T_eval, R) → bounded by B regardless. The design question is purely *informational* (which scripts ran), not *timing*: the wall bound is B either way; the tier trades completeness for latency.

### H3 — Host-call deadline lane: per-call timeout + GCRA throttle; kill at the navigation deadline

**Mechanism.** Two independent fixes for the uninterruptible term verified above:
1. *Per-call cap h = 3s* on every `host_fetch`/`host_ws_*` through the bridge — parity with `fetch_script_source`'s existing 3s client (runtime.rs:1006-1008) — enforced Rust-side (a `tokio::time::timeout` wrapper like the proc runner's at skillion.rs:1178-1182, or a client timeout on the NetworkEngine client at network.rs:160). This is the only way to bound a host call mid-eval, because V8's `terminate_execution` is deferred until the call returns.
2. *GCRA throttle* on the host-call sub-lane, reusing `rate_limiter.rs` with cost-scaled booking (below). Throttle = delay the call; kill = projected end past the navigation deadline D (H1). The per-origin HTTP GCRA already in `NetworkEngine` (network.rs:178) governs *inter-request politeness*; the new sub-lane governs *per-navigation budget consumption*.

**Predicted outcome.** A page fetching a stalled subresource is bounded at 3s, not OS-timeout; an ad-stack fetch storm (cnn-class) is throttled to the sustained rate with burst tolerance and then killed at D with `phase: "host_call"`.

**Feasibility.** Medium-large: bridge plumbing + GCRA state per (navigation, origin) + tests. The per-call timeout alone is small and low-risk. **Risk**: inserting GCRA waits *inside page JS execution* changes observable timing (page-observable fetch latency), which touches the persona-coherence/fingerprint surface (topic 06) — the throttle must be designed to look like ordinary network backpressure, or deferred to a follow-up while the timeout+kill ship first.

**Evidence that would prove/disprove.** Slow-host-call fixture bounded at ~3s with honest verdict; fetch-storm fixture shows TAT-throttling in telemetry; no timing regressions on the healthy corpus (p95 unchanged).

**Math (worked GCRA for the deadline lane).**
- *Repo baseline* (rate_limiter.rs:37-41, 58-75): interval ρ, burst β, τ = ρ(β−1); per-origin TAT; on event at t: `start = max(t, TAT − τ)`, `TAT' = max(TAT, start) + ρ`; violation iff `TAT − t > τ`, wait = `(TAT − τ) − t`.
- *Burst semantics derivation.* For identical costs c = ρ, k back-to-back events are all admitted immediately iff after k−1 events `TAT − t_k = (k−1)ρ ≤ τ = (β−1)ρ` ⟺ k ≤ β. So τ = ρ(β−1) admits exactly a burst of β — this is *why* the repo's formula is what it is, and it carries over unchanged to cost-scaled booking.
- *Cost-scaled deadline lane.* Book each op's cost cᵢ, not a fixed ρ: `TAT_i = max(t_i, TAT_{i−1}) + c_i`; projected end `E_i = TAT_i`. **Throttle** iff `TAT_i − t_i > τ` (op waits until `TAT_i − τ`; wait time is wall time and therefore still charged to the nav ledger — wall clock is unforgiving). **Kill** iff `E_i > D` (the absolute navigation deadline). Throttle protects the *origin* (rate); D protects the *session* (total); D always wins because it is absolute.
- *Concrete arithmetic.* Host-call lane: ρ_h = 0.5s (sustained ≤2 calls/s), β = 4 ⇒ τ_h = 0.5×3 = **1.5s**. Fetch cost c = 0.8s (RTT estimate). Page bursts 8 fetches at t = 0.00, 0.05, …, 0.35 (50ms pump-quantum spacing), D = start+45. Applying `start = max(t, TAT − τ)`, `TAT_out = max(TAT, start) + c`, conforming iff `TAT − t ≤ τ`:
  | i | t | TAT_in | TAT−t | start | TAT_out | action |
  |---|---|-------|-------|-------|---------|--------|
  | 1 | 0.00 | — | — | 0.00 | 0.80 | admit |
  | 2 | 0.05 | 0.80 | 0.75 | 0.05 | 1.60 | admit |
  | 3 | 0.10 | 1.60 | 1.50 | 0.10 | 2.40 | admit (boundary = τ) |
  | 4 | 0.15 | 2.40 | 2.25 | **0.90** | 3.20 | **throttle** (wait 0.75s) |
  | 5 | 0.20 | 3.20 | 3.00 | 2.40 | 4.00 | **throttle** (wait 2.20s) |
  | … | … | … | … | … | … | each later call throttles onto the cost-serialized lane |
  So the burst admits **3 immediate** (⌊τ/c⌋+1 = ⌊1.5/0.8⌋+1 = 2 boundary-exclusive, 3 boundary-inclusive — the repo's `check` uses `tat > now + tau` violation, i.e. boundary-inclusive) and throttles the rest onto the 0.8s cost-serialized lane. Each throttled call's wait is wall time charged to the nav ledger; when the running TAT reaches D − c = 44.2, the next projected E = 45.0 exceeds 45 ⇒ **kill**, verdict `phase: "host_call"`.
- *Max overage / detection latency.* The nav deadline is checked at eval returns (163+ per navigation — free) and pump ticks q = 50ms (the wait loop's clock quantum, shell.rs:1560). The only uninterruptible stretch is an in-flight host call, bounded by h: **overage ≤ h + q = 3.0 + 0.05 = 3.05s = 6.8% of B** (worst case); common case (JS boundary) ≤ q = 50ms = 0.11% of B. This is the number the honest verdict's `wall_ms` will actually show.

### H4 — The honest-verdict fix set, anchored by the failing proc-runner test

**Mechanism.** (a) On the proc timeout branch (`skillion.rs:1211-1214`), `record_audit(..., "error", &err)` before returning — and the same for the `Ok(Err(e))` wait-failure branch; the failing test `test_proc_runner_wall_ms_timeout_kills_hanging_child` (`skillion.rs:1404-1422`, reproduced FAILED at `:1421` this turn) is the acceptance criterion. (b) JS runner: snapshot the current per-eval limit before `skillion.rs:938` and restore it after the run (mirror the wasm gate snapshot/restore at `:1003-1010`); arm at `min(manifest wall, remaining nav)` instead of overwriting. (c) `mark_runtime_loaded` moves inside the `run_scripts` success branch in `process_fetch_result` (`session.rs:668-678`) and `goto_html` (`:866-889`); fork's unconditional `mark_runtime_loaded` (`session.rs:1468`) follows `load_document`'s honest result. (d) `read.rs:47-53` stops silently falling back to raw HTML on script failure: the fallback stays (honest degraded render) but the returned Page carries `js_ran/budget` disclosure.

**Predicted outcome.** Every budget enforcement in the codebase writes an auditable verdict: proc timeouts → `error` verdict (test turns green); JS skillions → `error` verdicts (already written at `:967-969`) with no budget leak; navigations → `budget_exhausted`; nothing anywhere returns success-shaped results for budgeted-out work.

**Feasibility.** Small: (a) is ~10 lines; (b) ~10; (c) ~20 with test updates; (d) ~30. Risks: tests that currently assert the lying behavior must flip to the honest contract — that is the audit's intent, not a regression.

**Evidence.** `cargo test test_proc_runner_wall_ms_timeout_kills_hanging_child` passes; new assertions: no `mark_runtime_loaded` on exhausted paths; audit rows exist for every kill.

### H5 — Fork inherits remaining budget; checkpoint-restore inherits; only a new navigation epoch mints a fresh budget

**Mechanism.** The ledger is keyed by navigation identity — the existing `document_epoch` (`session.rs:681`, incremented per `process_fetch_result`) plus tab id. `fork()` (`session.rs:1438-1468`) clones the Arc'd ledger into the child (shared deadline and spent-time); the child's fresh runtime re-arms its per-eval watchdog at `min(T_eval, R_remaining)` (fresh engines default disarmed — the facade-bug precedent, py lib.rs:127-130). Checkpoint-restore (`rewind`, session.rs:1425-1433; `__dosh_checkpoint`/`__dosh_rewind`, doshgentv8 core lib.rs:546-590) keeps the same ledger: rewinding the Parena does not rewind wall-clock.

**Derivation (which rule and why).** Two candidate rules for restore: (i) re-arm fresh ⇒ an adversarial or buggy loop can `checkpoint → heavy work → rewind → retry` and reset its budget every cycle ⇒ unbounded total wall for one navigation id — the exact disease this topic exists to kill; (ii) inherit remaining ⇒ total wall across all retries of a navigation id ≤ B. Therefore **inherit**. The same argument forces fork to inherit: fresh-budget forks multiply worst-case wall by the fork count K (K×45s per family); shared-ledger forks are bounded by one B per navigation id. But a fork born with R ≈ 0 is useless silently, so add a **fork guard**: refuse `fork()` when R < g·B (g = 0.2 ⇒ 9s at B = 45s) with an honest error — refusing loudly beats a fork born 90% dead. Re-arming happens **iff** the navigation id changes: `goto`/`read`/`open` (new epoch).

**Predicted outcome.** Fork-bomb and restore-loop amplification are structurally impossible; the family wall ≤ B + overage; parallel-tab work (topic 09) composes by giving each tab's navigation its own id and ledger.

**Feasibility.** Small once H1's ledger exists: Arc clone at `session.rs:1451`, guard at `:1439`, re-arm in the child's `get_or_create_runtime` path. Risk: starving legitimate long speculative branches — mitigated by the guard and by B being per-navigation, not per-session.

**Evidence.** Fixtures: fork-under-budget test (fork with R < 9s refused); restore-loop test (N rewind cycles, total wall ≤ B + ε); fork re-arm test (child eval watchdog = min(T_eval, R)).

---

## Budget composition across fetch + N scripts + M host calls (no double-charging) — the worked rule

Definition: a navigation's wall time is a **partition by phase ownership**: `T_nav = T_doc + Σᵢ₌₁..N T_eval(i) + T_serialize`, where each script eval's time already contains its host calls (the bridge is synchronous — the call runs on the eval thread, inside the eval's wall window, and the per-eval watchdog already counts it): `T_eval(i) = T_js(i) + Σ_{k ∈ calls(i)} (T_host(k) + T_throttle_wait(k))`.

Invariants:
1. **Each wall-second is charged to exactly one bucket** (`doc_fetch | eval_i | serialize`). Host-call meters, GC time, and throttle waits are *sub-meters* (slices of their owning eval bucket) — reported in the verdict for diagnosis, never added into the total again. The invariant to test: `Σ buckets == wall_ms` exactly.
2. **Nested caps are not double-charges.** Per-eval watchdog = `min(T_eval_default, R_remaining)`; per-call cap h nests inside the eval window; the nav deadline D nests outside everything. First-to-fire wins; the caps bound *parts*, D bounds the *sum* (the T2 30s→54s result is the empirical proof that part-caps alone leave the sum free).
3. **Fuel is a different dimension** (instruction count, `set_fuel`, session.rs:331/351) and is never converted to or from wall time; the verdict reports both (`wall_ms`, `fuel_spent`) as orthogonal meters.
4. **Throttle waits are wall time** and belong to the eval bucket that was waiting — GCRA politeness never pauses the clock.

Worst-case bound with the design (H1+H2+H3): `T_nav ≤ B + h + q = 45 + 3.05 = 48.05s` guaranteed, versus today's unbounded `163·10s + M·h_unbounded ≈ 27+ min and worse`.

---

## Rejection candidates

- **H2 (admission stop) is my weakest hypothesis.** The T2 invariance evidence is about *per-eval truncation* (every script ran, badly), not *admission stops* (later scripts never run). Deferred modules are precisely where SPA content lives; a 10s stop may gut hydration on unmeasured pages. It still deserves testing because without it the hard 45s kill is the only bound and every heavy-finite page pays full price; and its failure mode is honest (the verdict says `scripts_skipped: 78`).
- **H3's GCRA-throttle half is speculative.** Throttling inside page-visible fetches changes the page's observable timing (fingerprint surface, topic-06 interaction). The per-call timeout + deadline-kill half is load-bearing and low-risk; I expect the researcher to potentially split H3 and demote the throttle to a follow-up.
- **B = 45s and the lognormal tail argument are corpus-fitted on n = 28.** The FK figure (3×10⁻⁷) is model extrapolation, not measurement; the honest statement is "0/28 measured, model says ≤7×10⁻⁵ under the pessimistic fit." A single new healthy page at 50s would move B. The number survives review mainly via harness parity (45s cap already in the sweep method), not the fit.
- **p50 discrepancy with the brief.** The brief's "p50 0.5s" is not what the verified benchmark table gives (1.0s). I derived defaults robust under both; the researcher should reconcile which corpus the audit meant before locking T_admit.

## Verification trail (performed this turn)

- `doshgentv8/core/src/watchdog.rs` (full read) — process-wide supervisor: sorted-deadline Condvar loop, `terminate_execution` on fire, O(1) disarm/drop.
- `doshgentv8/core/src/lib.rs:1314` (wall_limit field), `:1457`/`:1573` (ctor 0.0), `:1673` (cancel_terminate per eval), `:1679-1685` (arm in `eval_raw` when >0), `:1846`/`:1855` (Err "interrupted")), `:1958-1961` (setter clamp ≥0).
- `doshgentv8/py/src/lib.rs:84` (default 0.0), `:127-130` (re-arm after engine swap — the fixed facade bug), `:139-141` (`set_time_limit`).
- `webresearch/engine/runtime.py:44-48`, `webresearch/config.py:157-165` (per-eval 10s default, Python lane).
- `dosh-browser-core/src/runtime.rs:796-801` (WR_NAV_TIMEOUT_MS 10s default, Rust lane — per-eval, mislabeled "per-navigation" in its comment), `:26-27` (MAX_SCRIPTS=120, MAX_TIMER_PASSES=25), `:869-910` (drain_timers: 25+4 evals), `:1061-1145` (run_scripts loop; eval error → count and continue), `:1006-1008` (fetch_script_source 3s client).
- `dosh-browser-core/src/network.rs:160-163` (NetworkEngine reqwest client: **no timeout**), `:178` (RateLimiter in engine).
- `dosh-browser-core/src/rate_limiter.rs:13-100` (GCRA: τ=ρ(β−1), TAT, reserve/check semantics).
- `dosh-browser-core/src/skillion.rs:937-938` (JS runner overwrites set_time_limit, no restore), `:1003-1010` (wasm gate snapshot/restore), `:1157-1236` (proc runner tokio timeout; timeout branch returns Err **without** record_audit), `:1214`/`:1218` (exit-fail/success do audit); `cargo test test_proc_runner_wall_ms_timeout_kills_hanging_child` run: **FAILED**, panics at `skillion.rs:1421` (audit verdict assertion).
- `dosh-browser-core/src/session.rs:543-546` (mark_runtime_loaded), `:633-682` (goto → process_fetch_result; mark_runtime_loaded outside run_scripts success at `:678`; document_epoch at `:681`), `:866-889` (goto_html same shape), `:1425-1433` (rewind/checkpoint-restore), `:1438-1468` (fork: fresh session, wasm_fuel inherited, unconditional mark at `:1468`).
- `dosh-browser-core/src/shell.rs:1534-1578` (`wait` poll loop; `timeout_secs` 5s default/30s clamp bounds polls, not the eval at `:1560`), `:537` (execute_command signature). Brief's "shell.rs:499" citation is stale drift — the only `__advanceTimerClock` site in shell.rs is `:1560`; the `:499` region is ShellStore SQLite code.
- `dosh-browser-core/src/mcp.rs:221` (Arc<Mutex<Session>>), `:275/:285/:295` (browser_search/read/goto → dispatch); `dispatch.rs:14`, `:47` (invoke → session.goto).
- `dosh-browser-core/src/read.rs:29-56` (CLI read: fresh Runtime, unbounded run_scripts, silent raw-HTML fallback).
- `benchmarks/bench-heavy-sites-v8-20261107.md:8` (45s cap = harness config, not engine), `:26-57` (28-sample distribution used for the derivation), `:79` (cnn 221s + "MCP server does not arm a default budget" note).
- `benchmarks/bench-stress-gauntlet-20261108.md:95-103` (T2 sweep: 30s→54s, 10s→30s, 5s→28s, 1s→23s; error-set budget-invariant; title full at every budget).
- `docs/DOSH-HEAP-PRESSURE-PIPELINE-PLAN.md:194-197` (Future D, verbatim confirmation of the brief's framing).
- Distribution recomputation from the raw table: p50 = 1.0s (brief says 0.5s — flagged, both carried through the derivation), p95 = 3.4–3.5s, healthy max 3.5s, pathological 221s.

## Test plan (acceptance)

1. **Infinite-loop script fixture** (`<script>while(1){}</script>`): per-eval watchdog kills the script ≤ T_eval; page returns with the error recorded; nav bounded.
2. **Infinite timer/rAF chain fixture**: drain_timers bounded by MAX_TIMER_PASSES + ledger; nav bounded; `phase: "timers"` verdict.
3. **Stalled-host-call fixture** (local TCP listener that accepts and never responds): bounded at h=3s, `phase: "host_call"`; today this hangs to OS timeout.
4. **Fetch-storm fixture** (100 subresource fetches): GCRA TAT throttling visible in telemetry; killed at D with honest verdict.
5. **Module-hydration fixture** (content in the 60th deferred module): the H2 falsification probe.
6. **CNN-class regression**: ad-stack synthetic + real cnn.com spot check: 221s → ≤48.05s, `budget_exhausted` with 16 blocks partial, audit `error`/`budget` verdict present.
7. **Proc-runner**: `test_proc_runner_wall_ms_timeout_kills_hanging_child` green (the anchor).
8. **Honesty assertions**: `mark_runtime_loaded` absent on every exhausted path; `read` discloses js failure; budget-restore after JS skillion run; fork guard refusal; restore-loop total wall ≤ B + ε.
