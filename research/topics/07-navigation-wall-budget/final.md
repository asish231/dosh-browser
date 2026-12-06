# final.md — 07-navigation-wall-budget: the navigation wall-budget system (ACCEPTED)

**Verdict:** ACCEPT at round 3 (10-scores-v3: E9 F9 I9 N9 R9, avg 9.0). Scope: bound every navigation's wall time honestly — no hang, no silent truncation, no fake success — and surface the bound's verdict to the agent. Design source: 09-revision-final.md's 16 directive responses + 06-research-v2's verified mechanisms; every load-bearing code fact re-verified by the scorer against the working tree (two line pins corrected: read.rs:34/:46; shell.rs:1559).

## 1. The ledger (charge model)

`NavLedgerState { budget_ms, spent_ms, phase_meters, verdict_fields }` behind `NavLedgerHandle(Arc<Mutex<…>>)`, minted **before the transport fetch** (the fetch hang is the disease: goto fetches on a client with no timeout today), injected into the runtime via the `seam.0.*` slot pattern `configure_runtime` already writes. The runtime's guard consults it at every admission.

- **Spent accumulator:** charges only **executed-work wall** — eval windows (host-call waits inside them partitioned to `host_wait`), doc fetch, serialize, telemetry evals. **Pause rule:** poll sleeps, parked/frozen/think time, sidecar mirror reads charge **zero** — a 20-minute human handshake (topic 12) returns no exhaustion.
- **Admission:** an eval / host call / fetch is admitted only if its projected cost fits `R = budget − spent` (host calls: refuse at admission when `R < h_tier`; h_tier 3s static / 12s fetch-XHR). At `R ≤ 0`, page-work admissions are refused loudly; the nav then settles with an honest verdict, never a hang.
- **Config invariant:** `B ≥ T_doc + S` (else warn + fetch-cap `min(T_doc, R)`), so the bound is `T_nav ≤ max(T_doc + T_ser, B + h + T_ser) + T_tail` = 48.4s at defaults.

## 2. The two-tier mint

- **Agent tier** `goto_agent` — the whitelisted command-layer entry (dispatch.rs:47/:83, mcp.rs:260, shell.rs:594, step.rs:336, session.rs:999/:1253/:1567): budget **B = 45s**, knob `WR_NAV_BUDGET_MS` (new name — reusing `WR_NAV_TIMEOUT_MS` was a silent semantic break; the runtime.rs:796-801 comment lie rewritten; SITE-SWEEP-LIMITATIONS.md:28/:86 updated on ship day).
- **Effect tier** `goto_induced` — page-initiated navs (`__WR_NAVIGATED` :786, form submits :827): budget **B_ind = 10s** (margins 1.70×/1.28× over the two redirect-target lognormal fits). XOR-exclusive per action; worst per-action wall = max(B, B_ind) + h + T_ser.
- **Rationale:** a single goto-entry mint hands the session lock back to the page (pagination loops mint fresh 45s per click); the split caps page-initiated wall while agent commands keep full budget.

## 3. The frame lane (provisional ledger discipline)

`get_or_create_frame_runtime` (session.rs:1497-1553) runs `ensure_frame_docs()` as its first statement (:1501) — up to MAX_FRAMES=16 (frames.rs:8) sequential fetches — before the realm exists. The discipline:

1. **Provisional at entry:** mint a provisional frame ledger (B_frame) before :1501; each of the ≤16 frame-doc fetches charges it under the consolidated transport deadline **min(T_doc, R_remaining)**; a fetch is admitted only while R > 0 (degrade to k/16 docs, disclosed `frame_docs_fetched: k`).
2. **Get-path exempt:** at :1527 an existing realm returns with its resident ledger; the provisional is discarded — safe because the **paired-clear invariant** holds: session.rs:681-682 and :891-892 are the only clear sites and each clears `frame_runtimes` + `frame_docs` together (exhaustively grep-verified), so realm-exists ⟹ `frame_docs` non-empty ⟹ cache hit (:1483) ⟹ zero fetches ⟹ the discarded provisional holds 0. A CI test pins the pair.
3. **Mint at CREATE:** on the create path (:1531-1551) the provisional promotes to the realm's ledger — the one whitelisted realm-mint. It spans storage-seed (:1543), creation `run_scripts` (:1547-1548), the drain (:1549), and all later `frame.eval`/screenshot evals, and survives a handshake freeze (resume at attestation.rs:590-598 never clears `frame_runtimes`). The datadome solver's attempts 2+ hit the exempt get path — per-attempt re-mint is structurally dead.

**B_frame = 30s** (interim, disclosed): 16s fetch floor (16 × main-doc median 1.0s — frame-doc latencies unmeasured, replaced by M0's frame fixture) + 10s realm (p99-class allowance) + 4s sequential-jitter margin. Worst frame-lane wall ≈ 30 + 3.42 ≈ **33.4s**. Disclosed boundary: per-navigation frame aggregate ≤ N_realms × B_frame (realm creation is agent/solver-controlled — same class as agent goto mints).

## 4. Trap guards (the disarm family)

- `set_time_limit(min(cap, R))` **never receives 0.0** (floor 0.1s), never NaN/inf/negative — parsed once, clamped finite-positive; `WR_NAV_BUDGET_MS` rejects unparseable/≤0 values at config read, not eval time.
- PoW (05): a manifest wall > R is **refused at admission** — never run a hash under `min(manifest, R)` (mid-hash kill). Post-M2 (T_eval 10→5s), 05's cap moves 24.99 → 23.99 bits (d ≤ log₂(rD/ln20), r=10⁷) — the re-derivation lands in the same diff.
- Restore/rewind/resume evals are **command-lane** work (§6): they charge the command's ledger and are admission-gated identically — the naive gate at R_nav≤0 that would block topic 12's recovery restore is dead (recovery is a command with its own R_cmd).

## 5. Futility + cooldown (retry-bait defense)

- **Agent-tier counter** K=3 exhaustions on the same (tab, origin) → terminal `budget_exhausted_repeat` + **hard mint cooldown C=600s keyed (tab, origin, B)**. Occupancy cap: non-reading abuser holds the lock 144.9/(144.9+600) = **19.45%** (vs 100% under advisory-only — the hard block wins the false-positive comparison too, with the escape named in the terminal verdict).
- **Refused-mint shape (rule-5):** a mint refused under cooldown returns **Ok** with `budget_verdict: refused_cooldown {retry_after_ms (decrementing), exhausted_count, origin, knob}` and view line `BUDGET: cooldown active — retry after Xs, raise WR_NAV_BUDGET_MS, or use a fresh tab`. A silent cooldown is the hang-disease; `retry_after_ms` lets an MCP loop distinguish wait vs escalate.
- **Escapes:** the countdown; any B change re-keys (changed retry policy re-admits); a fresh tab re-keys. First exhaustion's retry_hint names the knob + heavy-finite possibility, so a reading agent never reaches K.
- **Induced tier's own signal:** per-(tab, origin) `induced_exhaustions: n` — disclosure-only (never terminal, never feeds the agent counter; C-n's exclusion intact). At n ≥ K_ind=5 (pre-registered fiat), effect-tier verdicts append the advisory "page redirects on every action — consider aborting."
- **K_tab = 6 consecutive-only** rotation backstop (any non-exhausted nav resets it; random-crawl false positive ≈ (1/28)⁶ ≈ 2×10⁻⁹; a deliberately heavy list can hit it — disclosed; the escape is one fresh tab, which 09's parallel crawlers run by design).

## 6. The command ledger R_cmd (post-return lifecycle)

Every post-navigation command executing page work — `wait`, act-path commands, `frame.eval`, screenshots, 12's solve verbs, restore/recovery — mints a per-invocation **command ledger** (B_cmd = 45s, `WR_CMD_BUDGET_MS`) at command entry. The nav ledger settles at navigation return (verdict rides the returned Page); post-return work charges the owning command's ledger — no charge lands in a closed ledger. Command responses carry their own budget fields (today's wait response at shell.rs:1573-1580 — `{met, polls, elapsed_ms, timeout_secs, checks}`, no budget — gains `budget: {wall_ms, cut, …}`). A budget-cut wait returns `met: false` + `budget_cut: true` + the truncation sentence — silent truncation dies. Sub-meters `{screenshot_ms, pump_ms, eval_ms, serialize_ms, telemetry_ms}`; **12's contract:** declared `pump_ms` executes real callbacks charged to the solve command's R_cmd under the named bucket; at R_cmd ≤ 0 mid-solve, remaining admissions refuse and the solve returns `solve_aborted_budget` (never a silent half-solve); recovery-restore is a command (own fresh R_cmd) — 12's parked handshake stays recoverable. **03's contract:** the capture eval is a command charging R_cmd under `screenshot_ms`, never the page's nav ledger (03-H7′ adopts this; the nav phase enum evicts both `screenshot` and `frame`: final = {doc_fetch, scripts, timers, host_call, serialize, telemetry}).

## 7. Charging (choke point) + the Σ-identity

- **One choke point:** every internal eval routes through **`Runtime::eval(phase, code)`** (evolution of today's `Runtime::eval(code)`, runtime.rs:1331) — the phase parameter is mandatory, so an eval site cannot compile without declaring its phase. The choke point charges the owning ledger via the seam slot (nav ledger during a navigation; R_cmd for command work; frame realm ledger; read ledger in `read::read`). Census today: 105 raw `.eval(` hits (runtime.rs 72, session.rs 14, shell.rs 12, skillion.rs 3, datadome.rs 4) vs 13 inventoried — the mechanical rename prices at ~40+ sites. Charge classes: telemetry harvest (runtime.rs:1159-1194, 8 evals) → telemetry phase; drain evals (session.rs:379 localStorage, :388 sessionStorage) → telemetry, owning ledger; dispatch read/clear (:778/:780/:791/:793) → the act command's R_cmd; frame storage-seed (:1543) + datadome solver (:246/:344/:356/:515) → frame realm ledger; `on:page.load` skillion trigger → nav ledger; act-path click/type/submit (runtime.rs:1221-1289) → act command's R_cmd. **Mints stay whitelisted** (enumeration is right for a small review-governed set); charges are a choke point — the v2's own lesson applied to the correct half.
- **Enforcement belt (adopts the round-3 verifier's fix):** `engine` (runtime.rs:741, `pub` today) is made private to the runtime module as part of the rename — a future direct `engine.eval` bypass then fails to compile; belt-and-suspenders: a CI grep asserts no `.engine.eval(` outside the choke point. "Closes by construction" is true only with this belt.
- **Σ-identity (five-term disjoint partition):** `wall_ms == doc_ms + eval_js_ms + host_wait_ms + serialize_ms + telemetry_ms` (host waits inside eval windows partition to `host_wait_ms`; politeness slices live inside `doc_ms`/`host_wait_ms`). `throttle_wait_ms` is a **cross-phase diagnostic column, never an identity term** (≤ doc+host_wait; hint names politeness iff ≥ 10% of wall — pre-registered fiat; crawl-mode doc sentence "budget verdicts include politeness time" unconditional — 09's invariant rides it). Worked check: 5.0 + 20.0 + 10.0 + 0.3 + 0.2 = 35.5 == wall; throttle_wait = 6.0; the naive seven-column sum (41.5) is the double-count disease the fixtures kill.

## 8. Effect-flag supersession (the ghost-POST fix)

Today the effect flags clear at exactly two sites, both in dispatch (:780 `__WR_NAVIGATED`, :793 `__WR_FORM_SUBMIT`); `load_document` clears only `__WR_INJECTED_SCRIPTS` (runtime.rs:856); `goto` never clears; the link-click lane returns at :999 before dispatch — a stale submit survives arbitrarily many navigations and fires from the wrong page context (ghost POST, wrong-base `base.join` at :784-785/:794). The rule: **any same-context navigation supersedes pending same-context effects** (real-browser semantics). Mechanics: (a) the private fetch+process core shared by `goto_agent`/`goto_induced`/POST clears both slots after the winner is read into a local; (b) **`load_document` clears both slots** — the structural belt (every same-context document swap funnels through it, `run_scripts`' first statement at runtime.rs:1062; a post-load `location.href` by later scripts is unaffected — the clear precedes script execution); (c) verdict carries `superseded_effects: [...]` when a non-empty loser slot was cleared. `__WR_POPUPS` untouched (telemetry-only, runtime.rs:1175). **Python already does this** — engine/runtime.py:1015 clears both flags in one statement at load; the Rust fix reaches the Python lane's existing discipline.

## 9. Verdict contract + surfacing

- **On every Page:** `budget: Option<BudgetVerdict>` — {state ∈ ok | budget_cut | doc_fetch_timeout | refused_cooldown | budget_exhausted_repeat | …, wall_ms, the five Σ terms, throttle_wait_ms, phase=last, ran/err/fetch_failed counts, retry_hint}. The script partition {succeeded, errored, fetch_failed, skipped_by_admission} expresses the all-erroring page honestly.
- **View:** `browser_navigate`'s view is built by `acd::acd_view` (session.rs:712) — it gains the honest JS line (`JS: ran in V8 core, errors=N` with the **real** count — the read-lane fix mirrored; read.rs:115's hardcoded `errors=0` fixed the same way) and `BUDGET: wall=X.Xs/B=45s phase=<last> ran=A/120 err=E fetch_failed=F` on every navigate, full verdict block on exhaustion/partial. The :721-729 scavenger is scoped: `Page.errors` carries only real eval errors; its output moves to a diagnostic `error_like_lines: k` (it fires on the Ok arm whenever js_errors is empty and contradicts `fetch_failed` in the same JSON today). The blank-200 disease rides the **Ok** arm (the Err arm is near-dead — the single `?` at runtime.rs:1062 fires before any mutation) — D12-1's Ok-partial shape is where the honest verdict earns its keep.
- **Trace/caps:** `caused_by` linkage (runtime.rs:124 console; :496-510/:572-586 network) carries the verdict into trace bundles; the caps manifest reports the active knobs (B, B_ind, B_frame, B_cmd, T_eval, T_doc). MCP consumers see `.view` (mcp.rs:260-262) — surfacing there is mandatory, not optional.
- **read lane:** `read::read` is standalone (no Session; bare `Client::new()` read.rs:34, fresh `Runtime::new` :46) — it **self-mints** (budget B), injects into its runtime's seam slot directly, its fetch rides the transport deadline and charges the doc phase; disclosed divergence: no futility counter/cooldown on this lane (CLI loop reads the verdict from stdout; per-invocation bound = B + h + T_ser).

## 10. The whitelist test (mints)

- **T1 — mint-site pin:** {goto_agent, goto_induced, POST-submit handler, goto_html, read::read, get_or_create_frame_runtime(create-path promotion)} — the frame entry-provisional is the frame site's internal mechanics, one site. Epoch bumps never mint (8 sites: session.rs:680/:890/:1057/:1145/:1232/:1339, shell.rs:1204, attestation.rs:596).
- **T2 — capability threading (compile-time):** `goto_agent(&mut self, cap: &AgentNavCap, …)`; `AgentNavCap` has a private constructor, created at the command layer and passed down. Forbidden paths (`state.restore`, `rewind`, `resume_handshake`, checkpoint/restore) never receive one — a future `rehydrate()` calling goto_agent **does not compile**. Grep axes (forbidden-path tokens) remain as belt.
- **T2c — caller pin:** goto_agent's callers == the audited 8 agent sites; a new page-effect seam routed through it fails T2c and the compiler; a new legitimate agent command is a visible whitelist diff.
- **T3/T3b — ledger immutability:** `NavLedgerHandle` fields private to nav_ledger.rs; pinned pub surface {charge, remaining_ms, snapshot, verdict, settle, mint_site}; **no refund/reset mutator exists** — charges are facts. CI greps impl blocks for `pub fn` ⊆ the pinned set; token list includes `= NavLedgerState`, `*ledger.lock() =`, Arc-replacement.
- **T4 — seam-slot pin:** the ledger is injected only via `configure_runtime` / the read-lane self-mint; a second injection point fails.

## 11. Python parity (no-silent-rows)

| # | Mechanism | State | Seam / divergence |
|---|---|---|---|
| 1 | Nav accumulator B=45s | PORTED | one seam: `Session.goto` (session.py:722) → `read_live` (read.py:200); per-eval `min(T_eval, R)` via ctx.set_time_limit |
| 2 | Admission caps (incl. 2-pass module retry) | PORTED | count admissions at loop entry + retry passes |
| 3 | T_doc=20s | ALREADY PARITY | fetch.py:18 DEFAULT_TIMEOUT |
| 4 | Verdict fields + BUDGET view line | PORTED | Python's navigate view mirrors the Rust line |
| 5 | Two-tier induced (B_ind) | DIVERGENT | Python mints B for every nav; Rust-lane refinement; retry-bait implication disclosed |
| 6 | Frame contexts / B_frame | DIVERGENT | context evals, 0.5s per-eval (shell.py:1388); no frame ledger |
| 7 | Futility / cooldown / K_tab | DIVERGENT | Rust-first |
| 8 | Mint whitelist | DIVERGENT | one function, review-governed; no grep-CI |
| 9 | Command ledger R_cmd | DIVERGENT | wait/act uncharged; per-eval caps only |
| 10 | Σ-identity / sub-meters | DIVERGENT | ran/err counts only |

## 12. Transport-timeout consolidation (owner: 07)

One transport-layer per-request deadline at the NetworkEngine/fetch seam: (a) client-level default (30s class — 01's flagged-but-unowned fix), (b) per-request override plumbing (T_doc, h-tiers, frame-doc min(T_doc, R), 11's image lane), (c) honest timeout error types per phase (`doc_fetch_timeout`, `frame_doc_timeout`, `subresource_timeout` — kind, charging phase, wait decomposition). The deadline caps the whole pipeline (robots :351, GCRA :361, singleflight :429 waits included) — excluding politeness would re-open the hang through the politeness door; the honesty costs are paid by disclosure: `throttle_wait_ms` covers the doc phase; politeness-caused timeouts name politeness; singleflight waiters carry `waited_on_inflight_ms` (honest attribution). Interaction with 01's client timeout: effective cap = min(client, per-request), both ends named.

## 13. The M0 harness (pre-lock, actually runnable)

- **Wrapper:** python3 subprocess + `time.monotonic` to stderr (`/usr/bin/time -v` is BSD-illegal on this machine — verified; CPU-pinning dropped — no taskset on macOS; disclosed: serial runs on an idle machine).
- **Prerequisite:** `cargo build --bin dosh` (target/debug/ has zero dosh binaries today — verified); build time in the estimate.
- **Censor policy:** external 90s per-run cap (2× B candidate); a killed run is censored (">90s", excluded from p95, counted); ≥1 censor of n=10 on a site ⇒ pathological-class, excluded from M. p95@n=10 = 9.5th order statistic — max and n reported alongside.
- **Decision rule (pre-registered):** M = max(p95 across **live** heavy-finite sites, censor-excluded); if **M + h + T_ser + T_tail ≤ 45** (i.e. M + 3.42s) → B=45 stands, arithmetic reported; else raise B to the next round number ≥ M + 3.42s and re-derive the lock bound (cost disclosed). The 1.5× multiplier is dead; fixture (a) demoted to an amplification probe (its 24s no longer co-determines M); the **frame fixture** (16-frame local page, per-fetch latency + creation run_scripts wall) replaces B_frame's interim fiat.
- **Output:** `benchmarks/bench-rust-nav-budget-<date>.md` — table, censor column, decision arithmetic, B/B_frame lock statement.

## 14. Cross-topic ownership table (13 rows)

| Row | Item | Owner / contract |
|---|---|---|
| 1 | PoW cap re-derivation (24.99@10s → 23.99@5s) | 05 re-derives; lands in 07's M2 diff; refuse-at-adoption when manifest > R |
| 2 | Futility signal | 07 owns the counter + cooldown |
| 3 | Pause rule / freeze composition | 07's pause rule + 12's freeze — parked time charges zero |
| 4 | Sidecar-reads carve-out | 07's Reason column tags sidecar reads; 12's mirror evals ride it |
| 5 | Politeness (throttle_wait_ms) | 07 owns the column; 09's crawl-mode doc sentence unconditional |
| 6 | Screenshot carve-out | **bidirectional:** 03-H7′ adopts R_cmd (screenshot_ms); 07 owns the mechanism; nav enum evicts screenshot |
| 7 | Frame realm work | 07's frame ledger (never the page's nav ledger) |
| 8 | T_eval default 10→5s | 07 M2; 05's bit chain follows |
| 9 | Act-loop aggregate | row-9 scope boundary — per-command bounded; nav-producing loops covered by futility/induced counters |
| 10 | Reason column | 07's ledger schema; 12's pump disclosure rides it |
| 11 | B ≥ T_doc + S invariant | 07 (fourth assertion in the guard set) |
| 12 | pump_ms / solve abort / recovery-restore | **bidirectional with 12:** named R_cmd bucket; `solve_aborted_budget` at R≤0; recovery is a command (own R_cmd) |
| 13 | Transport-timeout consolidation | 07 owns; consumers 01 (client swap), 11 (image lane) |

## 15. Test matrix

1. **Paired-clear invariant:** both clear sites clear together; a future unpaired clear fails CI; discarded get-path provisionals carry 0.
2. **Σ-fixtures:** five-term sum == wall_ms exactly; throttle_wait ≤ doc+host_wait; the 41.5 double-count shape fails.
3. **Whitelist family:** T1 token pin, T2 forbidden-path + compile-fail (a capless goto_agent call in a test crate), T2c caller census, T3b pub-surface diff, T4 seam pin.
4. **Guard set:** 0.0/NaN/inf/negative rejected at config; floor 0.1s; B < T_doc warns + fetch-caps; PoW manifest > R refused at admission.
5. **Futility:** K=3 → terminal + cooldown; refusal shape carries decrementing retry_after; B re-key clears; fresh-tab re-key clears; induced counter never feeds the agent counter; K_tab resets on any non-exhausted nav.
6. **Lifecycle:** nav ledger settles at return; post-return charges land in the command ledger (assert: no charge in a closed ledger); budget-cut wait returns met:false + budget_cut + the truncation sentence; solve aborts as solve_aborted_budget.
7. **Supersession:** stale submit after k link-clicks never fires; `superseded_effects` disclosed on the mixed case; `__WR_POPUPS` unaffected.
8. **Surfacing:** every navigate view carries the BUDGET line; errors=N equals the real count (all-erroring page ≠ errors=0); scavenger output in `error_like_lines`, not Page.errors.
9. **Harness pre-registration:** the M0 bench artifact locks B and B_frame with its arithmetic printed; frame fixture replaces the 30s fiat.

## 16. Effort, sequence, disclosed approximations

**~2,100-3,600 lines across ~15 Rust + ~5 Python files; 2-4 engineer-weeks** single-implementer + the harness day + the build prerequisite. **M0** harness pre-lock → **M1** ledger + guards + admission caps + choke point (with the engine-privatization belt) + settle + command ledger → **M2** defaults (T_eval=5s; 05's PoW re-derivation same diff) → **M3** verdict surfacing (view/Page/trace/caps; acd_view injection; scavenger scoping) → **M4** two-tier + futility + cooldown + induced counter → **M5** transport-timeout consolidation, then the frame lane (provisional discipline + B_frame re-size) → **M6** host-call cancellation estimator → **M7** Python parity (the ported half) + ship-day docs.

**Disclosed approximations, each with its replacement path:** B_frame=30s interim (M0 frame fixture); ≥10% politeness gate and K_ind=5 (pre-registered fiats, named); frame-doc latencies unmeasured (main-doc median stand-in); act-loop and N_realms aggregates (per-command bounded, documented boundaries); read lane no-cooldown (CLI verdict via stdout); Python's six divergences (the no-silent-rows table). The residual one-bit-stale citation class and the enumerated charge list are graveyarded; the proc-anchor failing test (independently reproduced 3× in rounds 1-2) remains the red-green anchor for the charge model.
