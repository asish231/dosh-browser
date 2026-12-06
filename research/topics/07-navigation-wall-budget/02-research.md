# Research pass — 07-navigation-wall-budget (v1)

Researcher verdict pass over `01-proposal.md` (H1–H5). Every load-bearing claim was re-verified against the repo; the proc-runner anchor test was re-run and reproduced FAILED; the lognormal fit, the eval-count arithmetic, the GCRA burst table, and the h=3s false-kill rate were independently re-derived (several corrections found). Code truth below is from the working tree as of this pass.

## Verdict table

| Hypothesis | Verdict | One-line why |
|---|---|---|
| H1 — absolute per-navigation deadline at eval boundaries + honest `budget_exhausted` | **PROVEN** (with 3 corrections) | Eval-boundary checkpoints are real, free, and abundant (verified: every `engine.eval` returns to Rust; ~50–6,400+ per nav); nested arming `min(T_eval, R)` is mechanically supported (`lib.rs:1679-1685`, `set_time_limit` clamp `:1959-1961`); corrections: the 163-eval count is a mid-range estimate not a bound, the doc-fetch phase is unbounded *before* the first eval boundary, and the overage bound must include `T_serialize`, not just `h+q`. |
| H2 — admission stop at `T_admit`=10s | **UNCERTAIN** | Mechanism feasible and bounded (tier-2 wall ≤ B either way), but the T2 gauntlet evidence proves per-eval *truncation* safety, not *admission-stop* safety — the proposal itself concedes this; the "~10–13s" heavy-finite outcome assumes light drains (not derived); module-hydration content loss is unmeasured. |
| H3 — host-call deadline lane (timeout + GCRA) | **SPLIT: timeout+kill PROVEN; GCRA throttle UNCERTAIN** | The no-timeout discovery is fully verified (`network.rs:160-163`, zero `.timeout(` in `network.rs`/`fetch.rs`/`session.rs`; Python lane: 20s `fetch.py:18`, 12s host_fetch `runtime.py:688` — real lane divergence), but h=3s uniform false-kills 1.3–3.4% of calls to a p95=2.5s endpoint (12–29% of 10-call navigations) — tiered h required; the GCRA burst table's row 5 is arithmetically wrong (corrected below), and the throttle's fingerprint risk (topic 06) is real. |
| H4 — honest-verdict fix set anchored by the failing proc test | **PROVEN** (one sub-claim corrected) | Root cause verified statically (timeout branch returns Err via `drive_async(...)?` at `skillion.rs:1219` with no `record_audit` — the only proc audits are gates `:1128`/`:1144`, exit-fail `:1223`, success `:1227`) and dynamically: `cargo test test_proc_runner_wall_ms_timeout_kills_hanging_child` **FAILED, panics at `skillion.rs:1421:9`** (reproduced this turn). JS-runner overwrite-no-restore (`:938`), `mark_runtime_loaded` outside the success branch (`session.rs:678`, `:885`, fork `:1468`) all verified. Correction: `read.rs` already discloses `js_ran` (`:163`); what it drops is the *failure reason* (`_info` discarded at `:50`). |
| H5 — fork/restore inherit remaining budget, keyed by `document_epoch`+tab id | **DISPROVEN as keyed** (inheritance rule sound) | `document_epoch` is a *mutation* counter, not a navigation id: bumped by click (`session.rs:1057`), type_text (`:1145`), select_text (`:1232`), apply_action (`:1339`), and shell `state.restore` (`shell.rs:1204`) — epoch-keyed budgets would mint fresh budget on **every click** and on checkpoint→restore loops (the exact disease H5 exists to kill); `traverse` (`session.rs:145-160`) does NOT bump it (audit finding confirmed); fork's child has a fresh epoch=1 and a new tab id (`session.rs:1451`, `:269`), so key-lookup also misses in the child. The Arc-carry inheritance model (H1's own words) is correct and makes the epoch key unnecessary — salvage: a dedicated `nav_epoch` minted only at `process_fetch_result`/`goto_html`. |

---

## Per-hypothesis evidence

### H1 — absolute deadline at eval boundaries

**Verified in code:**

1. **Per-eval watchdog exists and is armed by default on both lanes.**
   - Rust: `runtime.rs:796-801` — `WR_NAV_TIMEOUT_MS` env, default `10_000.0`, `engine.set_time_limit(nav_budget_ms/1000.0)` at Runtime construction. The comment at `runtime.rs:782-795` calls it "Per-navigation wall budget (the cnn.com fix)" — it is **per-eval** (the mislabel the proposal flags is real).
   - Engine: `doshgentv8/core/src/lib.rs:1673` (`cancel_terminate_execution()` per eval — terminated isolates recover next eval), `:1679-1685` (watchdog armed in `eval_raw` only when `wall_limit > 0.0`), `:1847`/`:1855` (`Err("interrupted")`), `:1959-1961` (`set_time_limit` clamps to `seconds.max(0.0)` — **0.0 disarms**, which the design must never pass as "R=0").
   - Python: `webresearch/engine/runtime.py:44-48` (`ctx.set_time_limit(js_time_limit_ms()/1000.0)` on every context), `webresearch/config.py:157-165` (`WR_JS_TIME_LIMIT_MS` default 10000, 0 disables).
   - Facade re-arm precedent: `doshgentv8/py/src/lib.rs:84` (`wall_limit: 0.0` default), `:127-130` (re-apply after engine swap), `:139-141` (`set_time_limit`).
2. **The navigation sum is the unbounded term — worse than the proposal states.** See Math §2: the true eval count per navigation is ~50 (light page, early timer break) to ~6,400+ (injected-script path), because (a) `MAX_SCRIPTS=120` caps **successful** scripts only — `runtime.rs:1090` breaks on `ran_count`, which increments only in the `Ok` branch (`:1113`); an all-erroring script page runs **every** `<script>` tag (`tree.rs:103` `extract_scripts` has no cap), and (b) each pass of `drain_injected_scripts` (`runtime.rs:1026-1061`, 1 read eval `:1030`, ≤40 injected evals, 1 clear `:1060`) runs after every successful script (`:1118`) and every timer pass (`:899`, `:906`). Timer passes themselves: 25 `__drainTimers()` + 4 `__advanceTimerClock(100)` + 1 `__notifyIntersections` (`runtime.rs:896-909`, consts `:26-27`), plus ≤128 ws-delivery evals (`:874-890`, frame cap 128 at `:881`).
   ⇒ Today's worst case is not 163×10s = 27.2 min but **E×10s + M×∞ with E page-controlled up to ~6,400 (≈17.9 h) and host calls unbounded** — H1's premise (part-caps cannot bound the sum) is confirmed and *strengthened*.
3. **Eval-boundary checks are free.** Every phase of a navigation is a sequence of `engine.eval` calls returning to Rust (`run_scripts` loop `runtime.rs:1081-1145`: per-script eval `:1111`, dispatch `:1135`, drain `:1145`, serialize `:1148`; telemetry evals `:1151-1196`; title `session.rs:671`). A deadline check is one `Instant::now()` + compare per eval (≈20 ns × a few hundred ≈ µs per navigation).
4. **Nested arming is mechanically supported.** `set_time_limit` is a plain `&mut self` setter callable between evals (used exactly that way at `runtime.rs:801` and `skillion.rs:938`); arming per eval happens at `lib.rs:1679-1685`. First-to-fire-wins (per-eval cap vs nav deadline) falls out of both being `terminate_execution` on the same handle (`watchdog.rs:139`).
5. **The session-lock amplifier is real.** `Arc<Mutex<Session>>` at `mcp.rs:221`, `server.rs:29`, `dispatch.rs:15`; MCP `browser_goto` → `dispatch::invoke` (`mcp.rs:295-299`) → `sess.goto` (`dispatch.rs:47`) → `process_fetch_result` (`session.rs:633→650`). A hung eval under this lock blocks every other command.
6. **The seams exist as claimed:** `process_fetch_result` (`session.rs:650`), `goto_html` (`session.rs:866`), `read.rs:44-46` (fresh `reqwest::Client::new()` — **no timeout** — then `Runtime::new`), wait loop (`shell.rs:1534-1580`).

**Corrections to H1 (must be folded into the design):**

- **(C1) The doc fetch is the first uninterruptible stretch and H1's checks cannot see it.** `session.goto` fetches via `self.network.fetch(req)` (`session.rs:639-643`) and `read.rs:35` via `fetch::fetch(&client,...)` — both on the no-timeout client (`network.rs:160-163`, `fetch.rs:114-120`). No eval boundary exists before the fetch returns, so the ledger alone cannot bound `T_doc`. Fix: wrap the doc fetch in `tokio::time::timeout` at the arm seam (Python lane parity: 20s, `fetch.py:18`) or put a client timeout on the doc lane.
- **(C2) The serialize-what-rendered step runs past D by design, so the overage bound is `h + T_ser`, not `h + q`.** The honest verdict requires `__serialize()` (`runtime.rs:1148`) after the deadline fires; that eval must be armed with a *reserved* mini-budget (note R=0 → `set_time_limit(0)` **disarms**, `lib.rs:1960`). Corrected bound: `T_nav ≤ B + h + T_ser (+q on the wait path)` ≈ 45 + 3 + ~0.3 ≈ **48.3 s** (the proposal's 48.05 s omits `T_ser`; its `q=50 ms` term applies only where checks ride pump ticks, i.e. the wait loop, not `run_scripts`, whose checks are at eval returns).
- **(C3) The 163 figure is an estimate, not a bound** (see Math §2). Harmless for H1's mechanism (more boundaries = finer granularity), but the "163·T" worst-case arithmetic understated today's exposure by ~25×.

### H2 — admission stop at T_admit = 10s

- Feasibility verified: the loop structure (`runtime.rs:1081-1145`) gives a natural pre-admission check point (before fetch/translate/eval of each next script), and deferred+module scripts are chained last (`classic.into_iter().chain(deferred.into_iter())`, `:1081`) — the hydration-risk population is exactly what an admission stop would skip.
- The T2 evidence (`bench-stress-gauntlet-20261108.md:95-103`) says: "the page renders the same content at every budget; lower budgets do NOT produce new breakage (the one slow script dies either way; the error set is budget-invariant)". **This is per-eval truncation evidence — every script still ran.** It does not license the claim that scripts 42..120 *never running* is content-safe. The proposal's own rejection candidate says the same; my verdict matches.
- Boundedness: verified — after the stop, `drain_timers` + serialize are charged to the same ledger, and each drain pass is armed at `min(T_eval, R)`; worst tier-2 wall ≤ B regardless. The claimed "~10–13s" heavy-finite return assumes drain passes are light (25+4 passes × small per-pass cost) — plausible, not derived; worst case is still B=45s.
- The arithmetic claims check out: `T_admit=10s = 2×T_eval` (two heavy-but-healthy 5s scripts always admitted); 10s > p99 under both lognormal fits (5.9s / 7.8s, Math §1).

### H3 — host-call deadline lane

**The no-timeout discovery is fully verified:**
- `network.rs:160-163`: main client = `Client::builder().cookie_provider(...).build()` — **no `.timeout()`**; `insecure_client` (`:171-177`) likewise. Dispatch: `self.client.request(...).send().await` at `network.rs:491-502` — no per-request timeout. `grep -n "\.timeout("` over `network.rs`, `fetch.rs`, `session.rs` → **zero hits**. reqwest's default is no total and no connect timeout ⇒ OS-TCP mercy.
- `fetch_script_source` builds a fresh **3s** client (`runtime.rs:1004-1007`) — the only timeouted client on the Rust fetch path, and it is for *script sources* (static asset class), not API calls.
- Host calls run synchronously on the eval thread: `host_fetch` → `block_in_place(|| handle.block_on(do_fetch))` (`runtime.rs:531-538`); `terminate_execution` is honored only when control returns to JS (V8 interrupt semantics) ⇒ a hanging host call is uninterruptible mid-eval. Confirmed structurally.
- **Python lane parity (parent's question):** `webresearch/fetch.py:18` `DEFAULT_TIMEOUT = 20.0` applied to every httpx client (`client_kwargs`, `:105`); page-JS `host_fetch` uses a sync client with `timeout: 12.0` (`runtime.py:685-696`) and curl-impersonate with `timeout=12` (`:698-706`); module fetch 10s (`modules.py:1010`); trackers 15s (`trackers.py:160`); captcha 60–180s; ws has connect/IO timeouts (`ws.py:119-123`). **The Python lane is timeouted everywhere; the Rust lane's main client is timeouted nowhere — a genuine lane divergence, and h=3s would be 4× tighter than the Python lane's 12s for the same seam.**

**Corrections to H3:**
- **(C4) h=3s uniform is too tight for slow-but-legitimate endpoints.** Parity with `fetch_script_source` compares the wrong asset class (static CDN bundles vs API/XHR). Math §4 derives: a p95=2.5s endpoint loses **1.3–3.4%** of calls to a 3s hard cap (lognormal latency model, median swept 0.5–1.5s); a 10-call navigation loses ≥1 call with probability **12–29%**. The Python lane's 12s on the same seam false-kills ≤6×10⁻⁴. Design fix: tiered h (≈3s static subresources, ≈10–12s fetch/XHR), or h as a *cancellation check* (abort only when projected end > D) rather than a fixed cap.
- **(C5) The GCRA burst table has an arithmetic error at row 5** (start=2.40/wait=2.20 should be start=1.70/wait=1.50) and omits rows 6–8. Corrected table in Math §3. Direction unaffected (burst of 3 admitted, rest cost-serialized), but the numbers as printed are wrong.
- The GCRA equations themselves are verified against the repo: τ=ρ(β−1) (`rate_limiter.rs:37-41`), `check` violation iff `tat > now + tau` — **boundary-inclusive** (`:70`), `new_tat = tat.max(now) + interval` (`:74`), `reserve`'s `start = now.max(tat − tau)` (`:50-51`). Wired into the fetch pipeline at `network.rs:361` (`self.rate_limiter.acquire(host).await` — the acquire sleep is wall-clock *before* dispatch, so throttle waits are nav-budget wall time, as H3 states). Defaults: interval 50ms, burst 5 (`network.rs:59-60`).
- The throttle-inside-page-JS fingerprint risk (page-observable fetch latency, topic-06 surface) is real and unmitigated in the proposal beyond deferral — the split (ship timeout+kill now, throttle later) is the right call.

### H4 — honest-verdict fix set

- **(a) Proc runner root cause — verified statically and dynamically.** Timeout branch (`skillion.rs:1195-1209` in my read; Err(_) arm) kills the child, builds an honest error string, and returns `Err` from the async block; `let (status,…) = crate::step::drive_async(proc_fut)?` (`:1219`) propagates it out of `run_skillion` **before any `record_audit`**. Full audit inventory on the proc path: denied gates `:1128`, `:1144`; nonzero-exit `"error"` `:1223`; success `"ok"` `:1227`; **timeout path: none**. Reproduced: `cargo test --lib test_proc_runner_wall_ms_timeout_kills_hanging_child` → **FAILED, panic at `skillion.rs:1421:9`** (`assertion failed: audit.iter().any(|a| a["skillion"] == "hang.test" && a["verdict"] == "error")`), 0.47s runtime — the kill itself works (`res.is_err()`, "wall_ms budget" in message, elapsed < 5s all pass); only the audit verdict is missing. The proposal's line cites (1211-1214/1218) are ~9 lines stale (actual: timeout arm ~1195, exit-fail audit `:1223`, success audit `:1227`) — same code, drift only.
- **(b) JS runner budget leak — verified.** `skillion.rs:938`: `rt.engine.set_time_limit((manifest.cost.wall_ms as f64 / 1000.0).max(0.1))` overwrites the resident runtime's per-eval limit; the js branch (`:925-981`) never restores it (no second `set_time_limit`), and `set_fuel` at `:937` likewise. The wasm branch snapshots and restores capability gates (`prior_gates` `:1012`, restore `:1076`, test `:1466-1490`) but restores neither fuel nor time. Err branch does write `"error"` audits (`:979`).
- **(c) `mark_runtime_loaded` placement — verified.** `process_fetch_result`: the call at `session.rs:678` is outside the `if let Ok((mutated, info)) = rt.run_scripts(...)` success branch — it fires even when `get_or_create_runtime` fails or `run_scripts` returns Err; `goto_html` same shape (`:885`, epoch bump `:890`); fork's unconditional mark at `:1468` follows `load_document(...)?` (which does propagate errors, so fork's case is milder — the mark is honest iff load succeeded, which the `?` guarantees there; the *navigation* paths are the dishonest ones).
- **(d) `read.rs` — corrected.** The silent raw-HTML fallback exists (`read.rs:47-53`: on `run_scripts` Err → `(raw_html, false)`), **but `js_ran` is already disclosed** on the returned Page (`js_ran: _js_ran`, `:163`). What is dropped is the *reason*: `Ok((mutated, _info))` discards `RunScriptsInfo` (error messages, console). H4d as written ("the returned Page carries js_ran disclosure" as the fix) is already half-done; the honest fix is carrying `info.error_messages` + a budget field, not adding `js_ran`.

### H5 — fork/restore inheritance and epoch keying

- **Inheritance rule derivation: sound.** Fresh-on-restore ⇒ `checkpoint → heavy → rewind → retry` resets the budget every cycle (unbounded wall per navigation); inherit ⇒ ≤ B per nav id across all retries. Same for fork (fresh ⇒ K×B per family). Verified the restore path rewinds state, not wall-clock: `rewind` (`session.rs:1421-1433`) restores saved HTML + `rt.rewind_parena(cp_id)`; engine-side `__dosh_checkpoint`/`__dosh_rewind` are parena snapshots (`doshgentv8/core/src/lib.rs:546-590`).
- **The epoch keying is broken — this is the disproof.** `document_epoch`'s own doc comment says "incremented on every navigation **and DOM mutation**" (`session.rs:215`). Bump sites verified: `process_fetch_result` `:680`, `goto_html` `:890`, **click `:1057`** (fn at `:967`), **type_text `:1145`**, **select_text `:1232`**, **apply_action `:1339`**, and shell **`state.restore` `:1204`** (restore rehydrates document+storage, `shell.rs:1190-1215`). NOT bumped: `traverse` (`session.rs:145-160` — the audit's finding, confirmed: it restores html/url from snapshots, no epoch change, no runtime reload), `rewind` (`:1421`), `fork` (`:1437`), `wait`. Consequences for H5 as specified:
  1. **Click-minting:** an adversarial `act → act → act …` loop mints a fresh budget per action under epoch-keying — the reset disease one level down.
  2. **Restore-minting:** `state.checkpoint → heavy work → state.restore` bumps the epoch (`shell.rs:1204`) ⇒ fresh budget every cycle — the exact loop H5's derivation rules out, via a different restore command than the one it analyzed.
  3. **Traverse-inherit:** `traverse` is a real page swap that does *not* bump ⇒ the traversed-to page would inherit the previous page's remaining budget (under-spending, benign but semantically wrong), and any engine work on it charges the old ledger.
  4. **Fork key-miss:** `fork()` builds the child with `Self::new` (`session.rs:1451`) ⇒ child `document_epoch` resets to 1 (`:269`) and gets a **new tab id** — a (tab_id, epoch) lookup in the child cannot find the parent's ledger. Only the **Arc-carry** model (H1's own "Arc-shared, survives runtime swaps and forks") works; the two hypotheses' keying models are mutually inconsistent, and the Arc model makes the epoch key unnecessary.
- **Fork guard:** feasible — guard at the top of `fork()` (`session.rs:1439`), the ledger as an Arc field would travel with the child exactly as `network: Arc` (`:1452`) and `wasm_fuel` (`:1453`) already do. `wasm_fuel` inheritance (`:1453`) is the in-repo precedent for "child inherits the parent's budget scalar."
- **Salvage:** mint a dedicated `nav_epoch`/ledger only at `process_fetch_result` (`:680`) and `goto_html` (`:890`); `traverse` should mint (it swaps the document) or explicitly re-charge; actions and `state.restore` must NOT mint.

### Wait-poll composition (parent's item e)

- **Verified: `wait` bounds polls, not evals.** `shell.rs:1539`: `timeout_secs` default 5.0, `clamp(0.0, 30.0)`; the loop breaks on `start.elapsed() >= timeout_secs` (`:1557`) or condition met; the poll's engine work is one eval `"__advanceTimerClock(50); __drainTimers()"` (`:1560`) + `pump_jobs` + `rt.serialize()` (serialize eval at `runtime.rs:1337`), then `sleep(25ms)` (`:1573`). Nothing bounds that eval except the resident runtime's per-eval watchdog (10s default) — and a hanging `host_fetch` inside a timer callback is **unbounded** (no network timeout). So a `wait` issued at t=29.9s can hang forever despite its 30s "timeout". Confirmed exactly as the proposal claims (the brief's `shell.rs:499` cite is stale; the only `__advanceTimerClock` site in shell.rs is `:1560` — also confirmed).
- **Does H1 make `wait` honest? Yes, with one policy edge.** Under H1+H3: each poll's eval charges the nav ledger and is armed at `min(T_eval, R)`; host calls inside it are capped at h (tiered, C4); the serialize eval likewise charges. Worst `wait` wall = `min(timeout_secs, R)` + one eval ≤ `min(T_eval,R)` + h + serialize ≤ D + h + T_ser. The edge: `wait` after a navigation that spent 40s inherits R=5s, so a user-requested 30s wait is cut at 5s with `budget_exhausted` — honest (the verdict says so) but the proposal never states the composition rule; it should: **effective wait deadline = min(user timeout, remaining nav budget)**, and a fresh navigation is the documented way to get a fresh budget.

---

## Math re-derivations

### §1 The lognormal fit, its provenance, and its honest confidence

**Where the parameters come from.** The distribution is the 28-row batch table in `benchmarks/bench-heavy-sites-v8-20261107.md` (lines 26-57; "Batch results (dosh read, V8)", 45s wall cap noted as *method* at line 8). Raw sorted values (s): 0.1, 0.1, 0.1, 0.1, 0.3, 0.35, 0.4, 0.48, 0.49, 0.5, 0.5, 0.6, 0.78, 1.0, 1.0, 1.1, 1.2, 1.2, 1.3, 1.5, 1.5, 1.9, 2.1, 2.2, 2.4, 3.2, 3.5, 221 — n=28, of which 3 are bot-wall early-exits (amazon 202, booking, airbnb) and 1 is the pathological class (cnn 221s), leaving **24 genuine healthy renders**.

- p50 (nearest-rank, x₍₁₄₎) = **1.0s** — the proposal is right, the brief's "p50 0.5s" is not what this table says (the proposal's flag is verified; 0.5s must come from the broader corpus the audit had in mind; both are carried below).
- p95 (x₍₂₇₎) = **3.5s**; Hyndman-interpolated (h = 27·0.95+1 = 26.65): 3.2 + 0.65·(3.5−3.2) = **3.395s** ✓.
- **Fit 1 (median 1.0):** σ = ln(3.5)/z₀.₉₅ = 1.25276/1.64485 = **0.7616** (proposal says 0.7613 — a small rounding slip, immaterial). p99 = e^(2.32635·0.7616) = e^1.7716 = **5.88s** ✓ (≈5.9). FK(45) = 1 − Φ(ln45/0.7616) = 1 − Φ(4.998) = **2.90×10⁻⁷** ✓.
- **Fit 2 (brief's median 0.5):** σ = ln7/1.64485 = **1.1830** ✓; p99 = 0.5·e^2.7330 = **7.84s** ✓; FK(45) = 1 − Φ(4.4998/1.1830) = 1 − Φ(3.804) = **7.1×10⁻⁵** ✓.
- cnn under fit 1: Pr[T>221] = 1 − Φ(5.400/0.7616) = 1 − Φ(7.09) ≈ 7×10⁻¹³ ⇒ cnn is not drawn from the healthy distribution (class separation is legitimate, not circular, *for classifying cnn*).

**Is lognormal defensible from n points? The honest answer: it is a design heuristic, not a measured tail.**
- The fit consumes both parameters with two quantiles (p50, p95) ⇒ 0 degrees of freedom; no goodness-of-fit test has meaningful power at n=28.
- The p95 estimate is the 27th order statistic of 28 — Beta(27,2) sampling distribution. Asymptotic SE of a sample quantile: SE(Qₚ) = √(p(1−p)/n)/f(Qₚ). With the fitted density f(3.5) = φ(1.645)/(3.5·0.7616) = 0.0387: **SE(Q₉₅) ≈ 1.06s**, so SE(σ̂) = (1.06/3.5)/1.645 ≈ **0.185**. At ±1 SE on σ alone (p50 held fixed): σ=0.577 ⇒ FK(45) = 2×10⁻¹¹; σ=0.947 ⇒ FK(45) = 2.9×10⁻⁵. **The model's FK(45) spans six orders of magnitude within one standard error.** SE(Q₅₀) ≈ 0.18s (the brief's 0.5s is ~2.8 SE below the table's median — a genuine corpus discrepancy, not noise).
- Four samples sit at 0.1s — almost certainly the harness measurement floor (censoring), which biases σ̂ **downward** and the extrapolated tail **optimistic**.
- **Nonparametric floor (what the data alone supports):** 0/24 healthy renders exceed 45s ⇒ rule of three: the 95% CI upper bound on the true healthy-class FK is 3/24 = **12.5%** (10.7% if all 28 are counted). The honest confidence statement is: *"measured 0/24–0/28; the lognormal model says 3×10⁻⁷ (fit 1) to 7×10⁻⁵ (fit 2), but with n=28 the model's tail is unvalidated extrapolation across a 12.8× data-free gap (3.5s → 45s)."*
- **B=45s survives anyway, on different grounds:** (i) harness parity (the sweep cap is already 45s — bench line 8 — moving it from config into the engine is one number everywhere); (ii) 45s = 1.61× the heaviest *measured* healthy total (T2's 28s at T_eval=5s; see the lane caveat in Counterexamples §1); (iii) it bounds the pathological class (cnn 221s → ≤48.3s) which per-eval capping demonstrably cannot (T2: 30s per-eval → 54s total). The FK number should be quoted as "≤10⁻⁴ modeled," not "3×10⁻⁷."

**T_eval = 5s from the T2 marginal-cost table** (gauntlet `:95-103`: 30s→54s, 10s→30s, 5s→28s, 1s→23s; title full, error-set budget-invariant): marginal total cost 1→5s = +5s, 5→10s = +2s, 10→30s = +24s ⇒ the knee is at or below 5s. Arithmetic verified. T_admit = 2·T_eval = 10s > p99 both fits ✓.

### §2 Eval-count: the ~163 claim vs the code

Counted from the code (first navigation on a fresh runtime):

| Phase | Evals | Evidence |
|---|---|---|
| Boot (once per runtime) | 7 pre-boot + 1 MINIDOM_JS = 8 | `runtime.rs:819-831` (`__WR_ENGINE`, `__WR_STORAGE_SEED`, `__WR_HISTORY_LENGTH`, `__WR_HOST_LOG_TAKES_LEVEL`, `__WR_UA`, `__WR_CTX_KEY`, `__WR_DEVICE`), `:834` |
| `load_document` | 2 (`__load` + clear-injected) | `runtime.rs:849`, `:851` |
| Script loop | S successes ≤120; **attempts unbounded**; per success +2 (injected read+clear) | `:1090` break on `ran_count` (successes only, `:1113`); Err counts+continues (`:1121`); `extract_scripts` uncapped (`tree.rs:103`); `drain_injected_scripts` at `:1118` (read `:1030`, clear `:1060`) |
| Dispatch | 1 | `runtime.rs:1131-1141` |
| `drain_timers` | 25 `__drainTimers` + 4 advances + 1 notify = 30; +2 per pass/advance (injected read+clear); +≤128 ws frames | `runtime.rs:896-909`, consts `:26-27`, ws `:874-890` |
| Serialize | 1 | `:1148` |
| Telemetry | 7–8 (`__WR_NAVIGATED`, FORM_SUBMIT, DIALOGS, POPUPS, PUSHED, REPLACED, HISTORY_MOVE±reset) | `:1151-1196` |
| Title | 1 | `session.rs:671` |

- The proposal's 163 = 1+8+1+120+1+25+4+1+1+1: **undercounts** the injected drains (2 per successful script + 2 per timer pass ≈ 58–250), the ws lane (≤128), and telemetry (~7). Typical page (S=30, no ws/injected): ≈ **199**; worst case with the injected-script path (40 per drain): script loop 120×42 + drain 25×43+4×43+1+128 + boot/load/dispatch/serialize/telemetry ≈ **6,400+ evals**.
- **Answer to "163 × 10s":** today, an eval that burns its full 10s per-eval cap at every boundary gives 163×10 = **1,630s ≈ 27.2 min** for the counted set — and the true worst case is E×10s with E up to ~6,400 (≈17.9 h) *plus* M×unbounded host calls. **Under H1 the sum is bounded:** admission requires R>0; each admitted eval is armed at min(T_eval, R) so it ends by t_start+R ≤ D; the only past-D work is the in-flight host call (≤ h) and the reserved serialize (T_ser). ⇒ **T_nav ≤ B + h + T_ser ≈ 48.3s guaranteed** (wait path adds q). The 45s deadline does bound the 27-minute/18-hour explosion; the mechanism (per-eval `set_time_limit` + check at eval returns) is verified present.

### §3 GCRA: τ = ρ(β−1) re-derived, and the corrected burst table

**Repo equations** (`rate_limiter.rs`): τ = interval·(burst−1) (`:37-41`); on event at t with prior TAT: violation iff TAT − t > τ (`:70`, boundary-inclusive admission); `new_tat = max(tat, now) + interval` (`:74`); reserve: `start = max(t, TAT − τ)`, `TAT' = max(TAT, start) + ρ` (`:47-56`).

**Burst derivation (worked).** Fresh host, k back-to-back events at t=0 (worst case): event k sees TAT_in = (k−1)ρ, admitted iff (k−1)ρ ≤ τ = (β−1)ρ ⟺ k ≤ β. **τ = ρ(β−1) admits exactly a burst of β** — the repo's formula is correct and the boundary-inclusive `check` admits the β-th event at equality. ∎

**Cost-scaled deadline lane (c=0.8s, ρ_h=0.5s, β=4 ⇒ τ=1.5s), 8 calls at 50ms spacing — corrected table** (`start = max(t, TAT−τ)`, `TAT' = max(TAT, start) + c`, conforming iff TAT − t ≤ τ):

| i | t | TAT_in | TAT−t | verdict | start | wait | TAT_out |
|---|---|---|---|---|---|---|---|
| 1 | 0.00 | 0.00 | 0.00 | admit | 0.00 | 0 | 0.80 |
| 2 | 0.05 | 0.80 | 0.75 | admit | 0.05 | 0 | 1.60 |
| 3 | 0.10 | 1.60 | 1.50 | admit (boundary = τ) | 0.10 | 0 | 2.40 |
| 4 | 0.15 | 2.40 | 2.25 | **throttle** | 0.90 | 0.75 | 3.20 |
| 5 | 0.20 | 3.20 | 3.00 | **throttle** | **1.70** | **1.50** | 4.00 |
| 6 | 0.25 | 4.00 | 3.75 | throttle | 2.50 | 2.25 | 4.80 |
| 7 | 0.30 | 4.80 | 4.50 | throttle | 3.30 | 3.00 | 5.60 |
| 8 | 0.35 | 5.60 | 5.25 | throttle | 4.10 | 3.75 | 6.40 |

The proposal's rows 1–4 are correct; **row 5 is wrong** (printed start=2.40/wait=2.20; correct start=1.70/wait=1.50 — the repo's wait is `(TAT − τ) − t = 1.70 − 0.20 = 1.50s`); rows 6–8 (waits 2.25/3.00/3.75) were elided. The burst admits **3 immediate** (2 if all-at-one-instant), then the lane cost-serializes at 1 call per c=0.8s. Kill rule: next call's projected end E = TAT_in + c > D ⇒ kill; with D=45 the kill arms when TAT reaches 44.2 ✓ (as the proposal says). **Note:** in the cost-scaled variant the steady-state rate is 1/E[c] (=1.25 calls/s), not 1/ρ — ρ survives only inside τ; the design doc should say the sustained rate is set by the cost model, τ by the burst tolerance.

### §4 h=3s vs a p95=2.5s endpoint (false-kill derivation)

Model the endpoint latency as lognormal with p95 = 2.5s and median m ∈ {0.5, 1.0, 1.5}: σ_e = ln(2.5/m)/1.645. FK(h) = Pr[T > h] = 1 − Φ(ln(h/m)/σ_e):

| endpoint p50 | σ_e | FK(h=3s) | P(≥1 killed call in a 10-call nav) | FK(h=12s) |
|---|---|---|---|---|
| 0.5s | 0.978 | **3.35%** | **28.9%** | 5.8×10⁻⁴ |
| 1.0s | 0.557 | **2.43%** | **21.8%** | 4.1×10⁻⁶ |
| 1.5s | 0.311 | **1.28%** | **12.1%** | 1.1×10⁻¹¹ |

**Conclusion:** a hard 3s per-call cap kills the p96–p99 tail of a legitimate p95=2.5s endpoint; multi-call pages lose ≥1 call in 12–29% of navigations. A 12s cap (the Python lane's existing `host_fetch` timeout, `runtime.py:688`) reduces per-call FK to ≤6×10⁻⁴. Uniform h=3s is **not** compatible with slow-legitimate API endpoints; h must be tiered by asset class or coupled to the nav deadline rather than fixed at the static-asset parity number.

### §5 Worst-case bound with the design (corrected)

Let D = navigation deadline, T_eval the per-eval cap armed at min(T_eval, R), h the (tiered) host-call cap, T_ser the reserved serialize budget, q the wait-loop quantum (25ms sleep; 50ms timer advance `shell.rs:1560`).
1. Admitted evals end by D (arm at min(T_eval, R) ⇒ fires at D at the latest; JS honors the flag at the next back-edge).
2. Past-D work: the in-flight host call returns within h; then JS terminates (ε); the serialize eval runs within its reserved T_ser.
⇒ **T_nav ≤ B + h + T_ser + ε ≈ 45 + 3 + 0.3 ≈ 48.3s** (worst), common case B + ~ε. On the wait path add one q. The proposal's `h + q = 3.05s` is right in spirit, omits T_ser, and mis-assigns q (checks on `run_scripts` are at eval returns, not pump ticks). The invariant "Σ phase buckets == wall_ms" is achievable because every wall-second is spent inside exactly one eval or the doc fetch — host calls and throttle waits are sub-slices of their owning eval (host_fetch demonstrably runs inside the eval: `runtime.rs:531-538`).

---

## Counterexamples & edge cases

1. **The T2 lane ambiguity (weakens the B=45s "1.5× heavy-finite" derivation).** T2's huggingface totals (23–54s) do not match the Rust `dosh read` lane's 0.5s for the same page (bench table line 33) — they match the Python lane's known ~26–27s profile (bench `:100-104` "the Python lane's own slowness"). The T2 harness is not among `doshgentv8/core/examples/` (checked: only the synthetic benches are committed). So "heavy-finite at T_eval=5s = 28s" is most likely a **Python-lane** number, and the Rust lane's heavy-finite ceiling is **unmeasured** (Rust corpus max 3.5s healthy; cnn ">60s timeout" pathological, bench `:113-116`). B=45s still stands (parity + pathological bounding), but "45 = 1.6× the heaviest healthy Rust page" is not among the established facts.
2. **Click-minted budgets (H5 keying).** `act` loops: click bumps epoch (`session.rs:1057`) — under epoch-keying each action mints a fresh 45s; an agent doing 1000 actions on one page occupies the session lock for up to ~5.6h with every budget "fresh." Even under the corrected nav-epoch model, H1's arm-point list does not charge `act`/`click`/`type_text`/`apply_action` evals — a 1000-action autonomous loop is bounded per-command (per-eval 10s) but not in aggregate. Out of scope for "per-navigation" but must be stated as a scope boundary, or the ledger should cover inter-navigation tab occupancy.
3. **`state.restore` budget reset (H5).** `checkpoint → heavy → restore` bumps the epoch (`shell.rs:1204`) ⇒ fresh budget per cycle under epoch keying. The proposal analyzed the parena rewind path only; the shell-level restore is a second, higher-level restore path with the same disease.
4. **Traverse (H5).** A real page swap that does not bump the epoch (`session.rs:145-160`) — under any epoch-derived keying it inherits silently. Under Arc-carry it also inherits (same tab, same session). Decide explicitly whether history traversal mints a budget; today's `traverse` does not even reload the runtime (no `mark_runtime_loaded`, no `load_document`), so inheriting is *cheap-correct* but should be documented, not accidental.
5. **The R=0 disarm trap (H1/H2).** `set_time_limit(0.0)` **disarms** the watchdog (`lib.rs:1960`, arm only `if wall_limit > 0.0` at `:1679`). Any implementation that computes `min(T_eval, R)` with R clamped to 0 will silently disarm instead of "tighten to zero." Admission must refuse at R ≤ 0, and the serialize step needs a positive reserved budget.
6. **The serialize-past-D overage (H1).** The honest verdict requires serializing after the deadline fires; if that eval is armed at R≈0 it either disarms (5) or dies instantly producing garbage. Reserve S ≈ 0.3–1s inside B (effective admission deadline B−S).
7. **The doc-fetch blind spot (H1).** No eval boundary exists during `session.goto`'s fetch (`session.rs:639-643`) or `read.rs:35`; a stalled origin hangs the navigation before the ledger's first checkpoint. The `budget_exhausted` contract's `phase: "doc_fetch"` is only implementable with a fetch timeout (C1) — Python parity: 20s.
8. **The proc timeout branch also has a wait-failure sibling.** `Ok(Err(e))` ("proc wait failed", `skillion.rs:1194`) returns through the same unaudited `drive_async(...)?` — H4a's fix must cover both branches or the test-fix misses a sibling path.
9. **js_ran vs failure-reason (H4d).** `read.rs` already discloses `js_ran` (`:163`); the silent part is the dropped `RunScriptsInfo` (`:50`). A fix that adds `js_ran` adds nothing; a fix that carries `error_messages` does.
10. **All-erroring script pages.** Because `ran_count` counts successes only (`runtime.rs:1090` vs `:1113`/`:1121`), a page of K erroring scripts runs K evals — MAX_SCRIPTS does not bound it. Under H1 this is bounded by D; without H1 it is K×10s. Worth an explicit admission-check even on the Err path (H2's gate should check the clock regardless of the eval's outcome).

---

## Discovery

1. **`MAX_SCRIPTS` caps successful scripts, not eval attempts** (`runtime.rs:1090`, `:1113`, `:1121`; `tree.rs:103` uncapped extraction): an all-erroring page evaluates every script tag it carries. Today this is unbounded wall (K×10s); it also inflates the eval-count range to ~6,400+ via the injected-script lane (`runtime.rs:1026-1061`, 40/drain, refilled per pass). Relevant to topic 08 (proc/skillion hardening) as a page-controlled work amplifier.
2. **Lane divergence, quantified:** Python lane is timeouted at every seam (fetch 20s `fetch.py:18`, host_fetch 12s `runtime.py:688`/`:702`, modules 10s, trackers 15s, ws connect/IO); the Rust lane's central client has **no timeout anywhere** (`network.rs:160-163`; zero `.timeout(` in `network.rs`/`fetch.rs`/`session.rs`), and `read.rs:44` uses a bare `Client::new()`. The Rust lane is strictly weaker on the exact axis this topic budgets.
3. **`document_epoch` is a mutation counter** (`session.rs:215` doc comment; bump sites `:680`, `:890`, `:1057`, `:1145`, `:1232`, `:1339`, `shell.rs:1204`; non-sites `traverse :145`, `rewind :1421`, `fork :1437`): any budget/fencing design keying on it inherits both the click-mint and restore-mint holes. Recommend a separate `nav_epoch` (mint at `process_fetch_result`/`goto_html` only) — this also cleans up the `act`-path epoch fencing semantics (`shell.rs:645-664`) which currently conflates "document changed" with "navigation happened."
4. **Fork resets `document_epoch` to 1** (`session.rs:1451`, init `:269`) and mints a new tab id — any key-lookup budget model misses in the child; only Arc-carry works (in-repo precedents: `network` Arc clone `:1452`, `wasm_fuel` scalar copy `:1453`).
5. **The proc runner's `Ok(Err(e))` wait-failure branch is a second unaudited exit** (sibling of the anchor bug; `skillion.rs:1194` region) — include it in H4a's fix.
6. `wait`'s serialize-per-poll (`shell.rs:1567`, `runtime.rs:1337`) means a poll is 1 timer eval + 1 serialize eval — the H1 charge model must count both, and the 30s clamp cannot bound a poll whose eval hangs on a host call (fixed only by H3's h).

---

## Verification trail (this pass)

- `benchmarks/bench-heavy-sites-v8-20261107.md` — full read: 28-row table verified (n=28; p50=1.0, p95=3.5, cnn 221s line 79; 45s cap = method line 8; Rust cnn ">60s" `:113-116`).
- `benchmarks/bench-stress-gauntlet-20261108.md` — full read: T2 table `:95-103` (30s→54s, 10s→30s, 5s→28s, 1s→23s; budget-invariant error set); T2 harness NOT in `doshgentv8/core/examples/` (checked: ab_pool, ladder, pressure, race, remediation, spill_abuse, spill benches only).
- `dosh-browser-core/src/runtime.rs` — targeted reads: `:26-27` (consts), `:466-540` (host_fetch: NetworkEngine path, block_in_place `:531-538`, fake-599 error JSON), `:782-801` (WR_NAV_TIMEOUT_MS arm + mislabeled comment), `:819-834` (7 pre-boot + MINIDOM), `:849-851` (load_document evals), `:866-910` (drain_timers: ws ≤128, 25+4+1), `:990-1007` (fetch_script_source 3s client), `:1026-1061` (drain_injected_scripts), `:1060-1197` (run_scripts: break `:1090`, eval `:1111`, Ok `:1113`/`:1118`, Err `:1121`, dispatch `:1135`, drain `:1145`, serialize `:1148`, telemetry `:1151-1196`).
- `dosh-browser-core/src/tree.rs:103` — `extract_scripts` uncapped.
- `dosh-browser-core/src/network.rs` — `:130-200` (client build `:160-163` no timeout; insecure client `:171-177`; RateLimiter::new `:178-181`; defaults `:59-60`), `:214-260` (fetch pipeline), `:361` (rate_limiter.acquire), `:491-502` (dispatch, no per-request timeout). `grep "\.timeout("` over network.rs/fetch.rs/session.rs: zero hits.
- `dosh-browser-core/src/fetch.rs:114-120` — builder.send(), no timeout.
- `dosh-browser-core/src/rate_limiter.rs` — full read: τ `:37-41`, reserve `:47-56`, check `:58-75` (boundary-inclusive `:70`), acquire `:78-95`, tests confirm burst semantics.
- `dosh-browser-core/src/skillion.rs` — targeted reads: `:925-981` (js runner: overwrite `:937-938`, audit ok `:965`, audit error `:979`), `:998-1018`/`:1076` (wasm gate snapshot/restore), `:1128`/`:1144` (proc gate audits), `:1157-1241` (proc runner: tokio timeout `:1178-1181`, timeout branch `:1195-1209`, `drive_async(...)?` `:1219`, exit-fail audit `:1223`, success audit `:1227`), `:1404-1422` (the anchor test).
- **`cargo test --lib test_proc_runner_wall_ms_timeout_kills_hanging_child`** in `dosh-browser-core` → **FAILED** at `skillion.rs:1421:9` (audit-verdict assertion), 0.47s. Reproduced this pass.
- `dosh-browser-core/src/session.rs` — targeted reads: `:145-160` (traverse: no epoch bump, no runtime work), `:215` (epoch doc comment), `:269` (epoch init 1), `:543-546` (mark_runtime_loaded), `:633-690` (goto → fetch → process_fetch_result; mark at `:678`; epoch `:680`; title eval `:671`), `:866-890` (goto_html same shape; mark `:885`, epoch `:890`), `:967`/`:1057` (click), `:1076`/`:1145` (type_text), `:1157`/`:1232` (select_text), `:1242`/`:1339` (apply_action), `:1421-1433` (rewind), `:1437-1470` (fork: `Self::new` `:1451`, network Arc `:1452`, wasm_fuel `:1453`, unconditional mark `:1468`).
- `dosh-browser-core/src/shell.rs` — targeted reads: `:570-664` (status/actions/act with stale-epoch fencing `:645-664`), `:1190-1215` (state.restore: cookie rehydrate, load_document, mark, **epoch bump `:1204`**), `:1525-1585` (wait: timeout `:1539`, break `:1557`, eval `:1560`, serialize `:1567`, sleep `:1573`). `grep __advanceTimerClock` in shell.rs: only `:1560` (brief's `:499` cite confirmed stale).
- `dosh-browser-core/src/mcp.rs:221` + `:290-299`, `src/dispatch.rs:15`/`:47`, `src/server.rs:29` — Arc<Mutex<Session>> + goto path.
- `dosh-browser-core/src/read.rs:29-163` — fresh `Client::new()` `:44`, fetch `:35`, Runtime::new `:46`, silent fallback `:47-53`, `js_ran` disclosed `:163`, `_info` discarded `:50`.
- `doshgentv8/core/src/lib.rs` — targeted reads: `:1655-1730` (eval_raw: cancel_terminate `:1673`, arm `:1679-1685`), `:546-590` (__dosh_checkpoint/__dosh_rewind parena snapshots), grep `:1314`/`:1457`/`:1573`/`:1847`/`:1855`/`:1959-1961`.
- `doshgentv8/core/src/watchdog.rs` — full read: sorted-deadline Condvar supervisor, terminate_execution `:139`, O(1) disarm/drop.
- `doshgentv8/py/src/lib.rs:82-141` — wall_limit 0.0 default `:84`, re-arm after swap `:127-130`, set_time_limit `:139-141`.
- `webresearch/fetch.py:18`/`:93-118` (DEFAULT_TIMEOUT 20.0, client_kwargs), `webresearch/engine/runtime.py:44-48`/`:685-706` (per-eval arm; sync host_fetch client timeout 12.0, curl 12), `webresearch/config.py:157-165` (WR_JS_TIME_LIMIT_MS 10000).
- Math recomputed this pass (TypeScript, exact): quantiles, both lognormal fits (σ=0.7616/1.1830; FK(45)=2.90e-7/7.13e-5), SE(Q95)=1.06s, SE(σ)=0.185 with FK range 2e-11…2.9e-5, rule-of-three 12.5%/10.7%, corrected 8-row GCRA table, h=3s FK table (1.28–3.35%; 10-call 12.1–28.9%).

**Bottom line for the scoring pass:** H1 and H4 are implementable as designed modulo the five corrections C1–C5 (doc-fetch timeout, serialize reserve + R=0 disarm trap, eval-count honesty, tiered h, corrected overage bound); H3's GCRA-throttle half and H2 should be demoted per the proposer's own flags; H5 must swap its key from `document_epoch` to a true navigation epoch minted only at the navigation seams, and adopt H1's Arc-carry model as the *only* budget identity (fork/restore inheritance then falls out for free).
