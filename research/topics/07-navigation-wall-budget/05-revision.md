# Revision — 07-navigation-wall-budget (v2)

Reviser pass over 00-brief, 01-proposal (v1 H1–H5), 02-research, 03-critic-{A,B,C}, 04-scores (verdict REVISE 7.23, 17 directives). Every load-bearing code fact below was re-verified against the working tree this pass (grep + targeted reads; anchor branch verified statically — the FAILED anchor reproduction stands on three prior independent re-runs, 02-research + critic A + critic C, and was not re-run here for budget discipline). v2 restructures the hypothesis set around the three BLOCKERs (pre-fetch arming, frame lane, pause rule), trap-closes the disarm family by construction, and specs the verdict to the surfaces consumers actually read.

**The one-sentence delta:** v1 armed a deadline at the wrong place (after the fetch), for the wrong lanes (no frames, no Python), on the wrong meter (absolute wall instead of executed-work), with an unverifiable mint rule (epoch observation) and an invisible verdict (JSON nobody reads) — v2 mints a spent-of-work ledger pre-fetch via a CI-enforced call-site whitelist, injects it through the runtime seam so every clone and every realm charges it, counts admissions instead of successes, couples host-call kills to the remaining budget, and surfaces the verdict in the view, the trace, the audit, and the caps.

---

## Directive responses

### 1. [BLOCKER — A2] Arm BEFORE the fetch — ADOPTED, composition derived

Verified this pass: `Session::goto` fetches at session.rs:638–643 (`self.network.fetch(req).await?`) and only then calls `process_fetch_result` at :646 — the v1 arm point. The no-timeout client is confirmed (network.rs:159–163, `Client::builder().cookie_provider(...).build()`, zero `.timeout(` on the fetch path). Under v1, a stalled or slowloris origin hangs before the first eval boundary; the ledger never exists; `Arc<Mutex<Session>>` (mcp.rs:221) is held indefinitely.

**v2 rule (H1′):** the ledger is minted at navigation *entry*, pre-fetch: `goto()` entry (covers every `self.goto` caller — click-link :999, apply_action :1253, `__WR_NAVIGATED` :786, GET submit :827), the POST-submit handler *before* its own fetch at :854, `goto_html()` entry, and `read::read` entry before its fetch (read.rs:35, whose bare `Client::new()` at :44 is the same disease). The doc fetch is wrapped in a transport-side timeout `T_doc = 20s` (Python-lane parity, `webresearch/fetch.py:18` — cross-ref topic 01's no-timeout finding) and charged to the ledger as `phase: "doc_fetch"`.

**Composition, derived (the arithmetic v1 never wrote).** Two placements of T_doc:
- (a) *Inside B:* T_nav ≤ B + h + T_ser ≈ 48.3s preserved; cost — an 18s origin leaves 27s for scripts.
- (b) *Additive:* T_nav ≤ T_doc + B + h + T_ser = 68.3s; the session-lock bound loosens by 51%.

v2 picks **(a)**: the lock bound is the topic's load-bearing guarantee (proposal point 4); doc latencies are a different distribution than page work (p95 ≈ 2.5s endpoint class; Python ships 20s on the same seam), and an origin needing >20s is outside the healthy class by the same fiat that fixes B. T_doc is its own sub-cap with its own honest error (`doc_fetch_timeout`), distinct from `budget_exhausted` (spent ≥ B). Bound as directed: **T_nav ≤ min(T_doc, B) + (B − doc_spent) + h + T_ser ≈ B + h + T_ser ≈ 48.3s**, with T_doc bounded explicitly at 20s.

### 2. [BLOCKER — B1] Arm the frame lane — ADOPTED, own per-realm ledger

Verified this pass: session.rs:1548 — `let _ = rt.run_scripts(&matched.html, &matched.url);` — a full unbounded navigation sum (uncapped attempts, 40/pass injected drains, 25+4 timer passes) with the result discarded, reachable via shell `frame.eval` (shell.rs:1749/:1782) and datadome.rs:238, outside every v1 arm point. `configure_runtime` is called at :1536 — the natural injection point.

**v2 rule (H1′):** `get_or_create_frame_runtime` mints a **frame-realm ledger** (same `NavLedgerState` type, budget `B_frame = 10s`) before :1548. Derivation of B_frame: frame documents are sub-resources; p99 under both lognormal fits is 5.9–7.8s, so 10s clears the healthy tail with ≥22% margin; a frame needing >10s of engine work is pathological class by the same fiat as B. Frame realms are lazy (execution happens long after the parent navigation's ledger has settled — `frame_runtimes.clear()` per nav at :681/:891 re-creates realms per touch), so a *shared per-navigation arc* would charge dead ledgers: own-realm ledger, minted at realm creation, spanning creation `run_scripts` **and** subsequent `frame.eval` evals; bound B_frame + h + T_ser. The `let _ =` is replaced: frame script errors and the frame verdict are surfaced on the `frame.eval` return (the discarded-result honesty wart dies with the same edit).

### 3. [BLOCKER — C1] The pause rule — ADOPTED as the charge model; deadline-vs-spent discharged

**v2 rule (H2′): the ledger is a spent accumulator of executed-work wall, not an `Instant` deadline.** Charge: (i) each eval's wall (including `pump_jobs` and injected drains inside the pass), (ii) host-call wall and throttle/backpressure waits inside evals (wall is unforgiving — v1 invariant 4 stands), (iii) doc-fetch wall. Never charge: (iv) inter-poll `sleep(25ms)` (shell.rs:1573 — agent-requested; the wait's own 5s/30s clamp at :1539 already bounds its occupancy), (v) parked/frozen/think time between commands — the engine runs no evals and holds no work while parked.

**Composition with topic 12, verified:** `initiate_handshake` pins `session.virtual_clock_ms` and `set_virtual_time` on the runtime (attestation.rs:442–452); resume thaws at attestation.rs:598. Nothing pumps while parked (12's mechanism correction: the only pump sites are `wait` shell.rs:1560 and post-load drains runtime.rs:905) — so a 20-minute human handshake charges **zero**, by construction, with no freeze hook needed. Sidecar mirror reads are pure reads (12's counterexample 3) and never charge. **The v1 false-kill class dies structurally:** navigate (5s) → freeze → human clears at +20 min → resume → R unchanged at 40s.

**Idle-animation question, discharged:** the rAF/timer clock is virtual (`__timerNow`, minidom.js:4433/:4444; rAF frame boundary 16.6ms) — a 60s CSS animation burns no navigation wall during a plain navigation (`drain_timers` is a fixed 25+4 passes, runtime.rs:896–909); under `wait`, an animating page costs only its true per-tick interpolation work (µs–ms). "45s kills idle marquee pages" is false; the real false-kill classes were parked time and wait-inheritance, both now uncharged. The wait composition restated in charged-work form: **effective wait bound = min(user timeout, B − spent) over charged work** — a 30s wait on a quiescent page costs ~0 of the ledger and runs its full 30s; the v1 "policy edge" (wait cut at R=5s) survives only for waits whose *page work* exceeds the remainder, which is honest and now documented.

### 4. [MAJOR — A1] The 8th bump site, mechanical whitelist, restore-at-R≤0 — ADOPTED

Verified this pass: `attestation.rs:596` — `session.document_epoch = session.document_epoch.saturating_add(1);` in `resume_handshake` (both lanes: `webresearch/attestation.py:465-466`), the site 02-research's "verified inventory" missed. The lesson is structural: an enumeration that missed one site cannot be the mechanism.

**v2 rule (H6′): budgets are minted ONLY by `fn mint_nav_budget()` called from an explicit whitelist** — `goto()` entry, the POST-submit handler (pre-:854), `goto_html()` entry, `read::read` entry, `get_or_create_frame_runtime` (frame realm), and the action-nav tiers (H7′). `document_epoch` is never *observed* for budget identity; all 8 of its bump sites (:680, :890, :1057, :1145, :1232, :1339, shell.rs:1204, attestation.rs:596) are excluded **by construction**, including the two navigation-shaped ones — `process_fetch_result`'s mint arrives via `goto()` entry, not via the epoch. A **mechanical CI test** greps the repo for `mint_nav_budget` call sites and asserts the set equals the whitelist; a 9th seam fails the build loudly instead of silently minting.

**Restore-at-R≤0 corner, derived (the trap the research found but didn't apply to its own path):** `state.restore` (shell.rs:1199–1201) and `rewind` (session.rs:1429) run `load_document` = 2 real evals. Three implementations: (i) refuse at R≤0; (ii) admit armed at `min(T_eval, R≤0)` → clamps to 0.0 → **disarms** (lib.rs:1958–1961 clamp, arm-if-positive :1679–1685) — the trap re-entering through the analyzed path; (iii) reserved mini-budget per restore → `restore → burn → restore → burn` re-mints per cycle. v2 adopts **(i)**: restore/rewind evals charge the current ledger and are admission-gated identically to scripts; at R≤0 they are **refused loudly** with the escape named in the error itself ("budget exhausted; navigate again for a fresh budget") — recovery on a dead tab costs one network refetch, which is defensible and now *stated policy*, not accident. Fork keeps the v1 guard (refuse when R < g·B, g=0.2 ⇒ 9s).

### 5. [MAJOR — A3] Admission cap + eval cap — ADOPTED, both lanes

Verified this pass: the loop breaks on `ran_count >= MAX_SCRIPTS` (runtime.rs:1090), `ran_count += 1` only in the `Ok` branch (:1113), `Err` counted-and-continues (:1121) — and the strictly worse variant: the dead-src arm `None => continue` (:1103–1106) increments **nothing** (no eval, no error, no success). With `fetch_script_source`'s 3s client (:1004–1008), **10,000 dead-src tags = 30,000s = 8.33h invisible** to every count v1 discussed. Python is the same disease: `ran += 1` fires only after successful `ctx.eval` (runtime.py:1263–1264).

**v2 rule (H3′): count admissions, not evals.** An **admission cap** counts loop iterations *entering* the fetch/translate/eval pipeline — checked at loop top, **before source acquisition**, on the clock regardless of any eval's outcome. Composition preserving partially-broken-page degradation (critic A's counterargument): keep `MAX_SCRIPTS = 120` successes (a page with 150 throwing scripts + 50 good hydration scripts still runs its good ones), add an **error-attempt cap = 240** (the 25-message cap instinct at :1120, scaled), and fold fetch-attempts into the admission count — total admissions bounded ≈ 480. Honest composition statement: count-caps are **work-amplifier bounds, not wall bounds** (480 × 3s dead-src = 24 min without the wall budget); they compose with H1′/H2′, never substitute. Both lanes.

**Count partition identity (rule-5, feeds D12):** `script_tags_total == succeeded + errored + fetch_failed + skipped_by_admission` — an all-erroring page shows `succeeded:0, errored:K`; a dead-src page shows `fetch_failed:K`; the v1 `scripts_ran/scripts_skipped` pair that could express neither dies.

### 6. [MAJOR — A4] The disarm guard set — ADOPTED as invariants with tests

Verified this pass, the full family: `set_time_limit` clamps `seconds.max(0.0)` (lib.rs:1958–1961) → 0.0 **and negatives** disarm; **NaN silently disarms** (`f64::max` ignores NaN → 0.0); arm happens only `if wall_limit > 0.0` (:1679–1685). Config surface: `WR_NAV_TIMEOUT_MS` parses unbounded `f64` (runtime.rs:793–801) — `=inf` passes the `> 0.0` gate and **panics** in `Duration::from_secs_f64` at eval arm; `=nan` fails the gate → silent disarm by config. And the endorsed-fix regression: skillion.rs:938 floors `.max(0.1)` today; v1-H4b's `min(manifest_wall, R)` computes `min(0, R) = 0` for a zero-cost manifest → **disarms the skillion run** — the trap reintroduced by the fix.

**v2 rule (H1′ guard set):** every arm on the nav/skillion lanes goes through one helper — `arm_eval_budget(rt, cap, ledger)` computing `limit = max(0.1, min(cap, R)).clamp_finite_positive()` — and this helper is the **only** code path (greppable, CI-asserted) allowed to call `set_time_limit` on those lanes. Invariants, each with a test: (a) R is derived from `Instant` arithmetic → finite by construction; the helper asserts `is_finite() && > 0` and refuses admission otherwise (NaN-safe because `NaN > 0` is false); (b) the floor 0.1s is unconditional — `min` never sees a 0.0 operand reach `set_time_limit`; (c) config parse validates (`inf`/`nan`/negative → default + warning, never panic); (d) admission refuses at R≤0 — `set_time_limit(0.0)` is unreachable from the budget path. The post-deadline serialize runs on the **reserved** mini-budget S ≈ 0.3–1s carved inside B (admission deadline B − S), never on R≈0.

### 7. [MAJOR — A5] Defend B=45s on fiat + pathological bounding — ADOPTED; harness parity dropped

Confirmed this pass: the bench's method line says "45s wall cap per page" (bench-heavy-sites-v8-20261107.md:8) while the *same batch table* records cnn at **221s** (:56). Either the cap censored the samples (rule-of-three then measures the cap, not the distribution) or it never wired (cnn proves it, at least for cnn) — either way "harness parity" is administrative convenience, not behavioral evidence. **Dropped as a ground.**

**v2 defense (three legs, all stated as such):**
1. **Pathological bounding:** any B ∈ (3.5s, 45s] bounds the measured pathological class (cnn 221s → ≤ B + h + T_ser) which per-eval capping demonstrably cannot (T2: 30s per-eval → 54s total). 45s = **12.9× margin** over the heaviest healthy Rust-lane page (3.5s).
2. **Explicit fiat:** *a page needing >45s of engine+network work is outside the healthy class by policy; it gets partial content + `budget_exhausted`, never a fake 200.* The number is policy, disclosed as policy.
3. **Honest confidence, verbatim-grade:** measured 0/24 healthy renders >45s, but n=24 with a 12.8× data-free gap (3.5→45s); rule-of-three 95% CI upper bound **12.5%**; lognormal model "≤10⁻⁴ modeled" (its FK spans six orders within ±1 SE of σ̂ = 0.185). The heavy-finite "1.61×" calibration is a **Python-lane** number (T2's 28s); the Rust heavy-finite ceiling is unmeasured — a Rust-lane re-measurement is a pre-lock stress test (D-stress), not a blocker: 45s is safe on all measured Rust data by 12.9×. The knob is first-class with per-site override — exactly what SITE-SWEEP-LIMITATIONS.md:86 already prescribes.

### 8. [MAJOR — A6/C-DDoS] The futility signal — ADOPTED

The retry math, verified: attempts/hr = 3600/48.3 = **74.5**; occupancy = 74.5 × 48.3 ≈ 3598s ≈ **99.9%** of the session lock if an agent retries blindly. Budget exhaustion is **bait-amplified denial, not page-triggered DDoS** (the page cannot call goto — navigation is agent/MCP-initiated, mcp.rs:295 → dispatch.rs:47); leverage = verdict quality: an honest 16-block partial is *more* retry-inviting than a visible 221s hang.

**v2 rule (H7′): per-session cumulative retry accounting.** The ledger family tracks consecutive `budget_exhausted` verdicts per (tab, origin), reset by any non-exhausted navigation. After **K = 3** consecutive exhaustions the verdict becomes terminal: **`budget_exhausted_repeat`** with a futility field — "3 consecutive exhaustions on this origin; identical retry likely futile; escalate lane (topics 05/06) or raise `WR_NAV_BUDGET_MS`". Derivation of K: the pathological loop's lock occupancy is bounded at K × 48.3s = **144.9s**; false-positive cost is one verdict that *names the knob* in its own text, so a legitimately-underbudgeted task's escalation path is inside the verdict. The futility field converts the bait from "honest-looking slow success" to "explicit, machine-readable advice to stop."

### 9. [MAJOR — B2] Mint-on-click — DECIDED: two-tier mint with disclosure + futility

Verified this pass: the action-nav seams are click-link **:999** and apply_action goto **:1253** (agent-initiated), and `__WR_NAVIGATED` **:786**, GET submit **:827**, POST submit **:855** (page-initiated effects inside `dispatch_action_effects` — which runs once per action and follows **at most one** navigation, then returns; verified :772–787 — a redirect chain requires repeated agent actions, so per-action page-controlled work is bounded at one nav per action).

**Derivation.** *Share-the-arc (all action-navs inherit the parent's remaining R):* a legitimate 50-page pagination task (1–2s/page) exhausts at cumulative 45s mid-task — a false-kill of a real task class; the agent did nothing wrong. *Fresh-mint-all (every action-nav gets full B):* an N-action loop occupies the lock up to N × 48.3s (N=1000 → 12.5h) — the act-loop aggregate hole, handed back to the page. The discriminator the two options ignore: **who initiated the navigation.**

**v2 rule (H7′): two-tier.**
- **Agent-act navs** (click-link :999, apply_action goto :1253 — the agent chose to navigate): mint **fresh B with disclosure** (`navs_minted` counter in the verdict). Killing legitimate pagination to bound agent-driven loops is a false-kill; the loop is the agent's policy, bounded per action (≤ 48.3s each), honestly disclosed, and the futility signal (D8) terminates pathological loops at 144.9s.
- **Effect-window navs** (`__WR_NAVIGATED` :786, auto-submits :827/:855 — the page chose, under the agent's single action): mint a **sub-budget B_ind = 10s**. p99 under both fits is 5.9–7.8s < 10s (healthy redirects never false-killed); a page must not convert one agent action into a full B of page-controlled work.
The act-path aggregate (inter-action evals uncharged) remains an explicit documented scope boundary with the futility signal as mitigation; the step-API observation gap (`StepObservation` carries no budget field, step.rs:189–260) is named for topic 09. Both tiers feed the futility ledger (D8).

### 10. [MAJOR — B4] Ledger location — ADOPTED: seam-slot Arc, five lifecycle rules

Verified this pass: `get_or_create_runtime` returns `rt.clone()` (session.rs:301, :313) — every `run_scripts` caller (session.rs:667, :878, :1548, read.rs:47) executes on a **clone with no Session handle**; a Session-field ledger is unreachable from the eval loops. `configure_runtime` (:318–341) sets clock/PRNG/fuel/gates — **no time limit** — and is called at every runtime creation including the frame lane (:1536) and the JS skillion runner (skillion.rs:930). The seam-slot pattern exists: `seam.0.url` (session.rs:302), `seam.0.active_cause` (shell.rs:1846).

**v2 rule (H1′):** one `Arc<Mutex<NavLedgerState>>` created at `Session::new`, injected via `configure_runtime` into a `seam.0.nav_ledger` slot — every clone shares the handle; mint = **state reset inside the shared mutex, never a new Arc**, so fork inherits the handle by construction (the `network` Arc :1452 / `wasm_fuel` :1453 precedents). Charge sites: the ~12 nav-path eval sites (runtime.rs:891/:897/:905/:909/:1027/:1042/:1050/:1055/:1111/:1132/:1148) + the wait loop (shell.rs:1560 eval, :1567 serialize) + the doc fetch; telemetry evals (runtime.rs:1159–1194) charged to a named `telemetry` bucket (post-render, tiny — but bookkeeping must be honest, and the bucket makes the Σ-identity testable). **Five lifecycle rules:** (1) mint only at the whitelist (D4); (2) **settle at navigation return** — restore `set_time_limit(T_eval_default)` on the resident runtime (kills the sticky-limit leak `eval_bounded` would inherit, lib.rs:1960; the anti-B14 regression test asserts post-nav `eval "1+1"` and `skill.run` get T_eval, not R_stale); (3) `wait` re-arms at min(user_timeout, B − spent) over **charged work only** (pause rule); (4) admission refuses at R≤0 — never `set_time_limit(0.0)`; (5) every arm goes through the guarded helper (D6).

### 11. [MAJOR — B6] Python lane parity — ADOPTED

Verified this pass: Python has **zero nav-sum budget** (grep `monotonic|deadline|budget` in runtime.py: **0 hits**); the only bound is the per-eval arm (runtime.py:44–48 via `WR_JS_TIME_LIMIT_MS` default 10000, config.py:157–165, 0 disables); `run_scripts` at :374 with success-only `ran += 1` at :1263–1264 — while the *motivating* heavy-finite numbers (T2 huggingface 23–54s) were Python-lane measurements. A budget that exists in one lane is the audit's disease reproduced by the fix.

**v2 rule (H9′):** the same three-rule shape in Python — a `time.monotonic()` spent accumulator minted in `goto`/`read_live` (session.py:722), admission-checked per script **before source fetch** (the dead-src hole is both-lanes), per-eval armed at `min(T_eval, R)` via `ctx.set_time_limit`; **matched defaults**: B=45s, T_eval=5s (tightening Python's 10s per the T2 knee — 1→5s costs +5s total, 5→10s +2s, 10→30s +24s — disclosed as a change), T_doc=20s (already), host_fetch 12s (already — becomes the tiered-h XHR number), admission caps ported. Verdict fields on Python's `Page` (types.py:230; `js_ran` at :76/:243) mirroring Rust's; Python already carries `js_info` into `agent_view_extras` (read.py:114, :184–189) — richer than Rust at this seam, so the Rust side catches *up*, not down.

### 12. [MAJOR — B7/C2] Verdict surfacing — ADOPTED across all five surfaces

Verified this pass: read.rs:115 hardcodes **`"JS: ran in V8 core, errors=0"`** for every js_ran page while `_info` (error messages, counts) is discarded at :48 — an all-erroring page is presented as "errors=0" today, independent of budgets; MCP consumers see only the view (`browser_navigate` → `p.view`, mcp.rs:262; `browser_read` → `res.get("view")`, mcp.rs:288); the Ok-vs-Err shape is unpinned — `if let Ok((mutated, info))` at session.rs:667 drops the partial DOM on Err and the Page would be built from pre-script html with the error-word scavenger heuristic (:723–729) — the blank-200 disease inside the fix; `mark_runtime_loaded` gates `runtime_needs_document` (session.rs:537–546) and suppressing it on a partial render makes the next command re-`load_document` and wipe live JS state at the lazy-load sites — **11 sites, not 9** (shell.rs:881, :929, :1398, :1612, :1756, :1796, :1927, :2379 + skillion.rs:776, :933, :993; counted this pass); the serialize fallback (`__serialize().unwrap_or_else(|_| html.to_string())`, runtime.rs:1148) silently yields the **pre-script** document — and the most likely eval to die at the deadline is exactly this serialize.

**v2 rule (H8′) — the verdict is pinned and surfaced everywhere it can be read:**
1. **Shape:** budget exhaustion rides **Ok** — the partial mutated DOM IS the Page (serialize-what-rendered), carrying the budget fields; `Err` is reserved for hard failures with the error string surfaced (never the :723 heuristic). Three-arm match: clean / `budget_exhausted`-partial / hard-Err.
2. **Page JSON:** `budget: Option<BudgetVerdict>` — `wall_ms, budget_ms, phase ∈ {doc_fetch, scripts, timers, host_call, serialize, telemetry, screenshot, frame}`, sub-meters summing to `wall_ms` exactly, the partition-identity counts (D5), `evals_ran`, `admission_refused`, `serialize: "rendered"|"fell_back_to_source"`, `fuel: "unavailable (page JS not fuel-metered; cooperative host overlay)"`, `blocks_returned` of `blocks_in_serialized_dom` with "true page total unknowable" stated, `retry_hint`.
3. **View** (the surface MCP agents actually see): the errors=0 line replaced with real `info.errors`; on exhaustion a `BUDGET: exhausted at 45.0s in phase scripts — PARTIAL PAGE, NOT COMPLETE; scripts 42..63 never executed; raise WR_NAV_BUDGET_MS` line.
4. **Audit:** the `budget` verdict class alongside ok/error.
5. **Trace + caps:** the verdict keyed by `act_id` via the existing `caused_by` seam (shell.rs:1844–1848) so a click whose induced nav exhausts shows it in the trace bundle; budget state in the capability manifest (shell.rs:1583 "what is unavailable and WHY").
6. **Mark contract:** `mark_runtime_loaded` **stays** on the partial arm — the runtime *does* hold the mutated document; completeness rides the separate `scripts_complete: bool` + budget verdict fields, never the mark (no state-wipe at the 11 lazy-load sites). The v1 `runtime_loaded: false` field dies.

### 13. [MAJOR — C3] `fuel_spent` is a phantom — REMOVED from the v1 verdict

Verified this pass: `__dosh_step` has **zero call sites in minidom.js** (grep: 0 hits; the only live consumer is the skillion runner's instrumented JS, skillion.rs:1080–1086); page JS is not fuel-metered at all; the repo self-discloses the truth (`native_fuel_patch_linked: false`, shell.rs:2048). A real cnn verdict would report `fuel_spent: 0` while the v1 example shows 8.4M — an overclaim at the exact seam the topic names.

**v2 rule:** `fuel_spent` is **removed** from the page-realm verdict; where a fuel field is wanted it ships as `fuel: "unavailable (cooperative host overlay; page JS unmetered)"` using the repo's own honest-unmeasured precedent (skillion.rs:1232–1234 `fuel_used: null / "unmeasured"`; "never a fabricated constant" :1082–1084). The design doc states: TODAY the only real bound is wall; fuel becomes a second dimension only when the fork's native patch links (Branch-native Phase 4, wasm-first) — and even then topic 03's engine-internal hole applies (paint/encode cost zero fuel).

### 14. [MAJOR — C4] Cross-topic ownership table — CARRIED, 11 rows, owner per row

The consolidated table (critic C's deliverable, owners filled, 05/03/12 rules adopted):

| # | Work class | Who controls it | Today's bound | v2 owner + rule |
|---|---|---|---|---|
| 1 | Doc fetch (session.rs:638–643, :854, read.rs:35) | network | none | **07/H1′**: charged to nav ledger; T_doc=20s timeout, phase `doc_fetch` |
| 2 | Script/timer/dispatch/serialize evals (runtime.rs:1081–1148) | page | per-eval 10s, sum unbounded | **07/H1′+H2′**: spent-of-work charging, admission-gated |
| 3 | Host calls inside evals (runtime.rs:531–538) | page | unbounded | **07/H4′**: charged; tiered h (3s/12s) as stretch bound; deadline-coupled cancellation decides kills |
| 4 | `wait` poll evals (shell.rs:1560/:1567) | page callbacks | per-eval only | **07/H2′**: eval wall charged; part of the nav ledger |
| 5 | `wait` poll sleeps (shell.rs:1573) | agent | wait timeout 5s/30s (:1539) | **07/H2′**: **never charged** |
| 6 | Screenshot/paint/encode evals (topic 03) | agent-requested, page-sized | per-eval only; fuel-exempt | **07/H2′+H10′, per 03-critic-C demand**: own `phase: "screenshot"` bucket + own wall arming (a wedged paint returns `budget_exhausted`, not a hang); **not charged to the page's nav ledger** (agent tooling must not steal page budget); fuel-exempt declared |
| 7 | Skillion JS in-page (skillion.rs:937–938) | manifest + page | overwrite, no restore | **07/H5′**: snapshot/restore both meters; arm at `max(0.1, min(manifest, R))`; **admission-refuse when manifest wall > R** |
| 8 | PoW executor window (topic 05) | page difficulty + engine | per-eval 10s (05 derived d ≤ 23.99 bits on it) | **07/H10′ + 05 (owner: 05's re-derivation)**: T_eval 10→5s moves 05's cap to d ≤ log₂(r·5/ln20) = **22.99 bits** (one full bit); reserve the 0.5s PoW envelope in R when a challenge is detected, or refuse the skillion; 05's "safe today" must be re-stated under the 5s regime |
| 9 | Act-path evals (click/type/select/apply_action) | agent + page | per-eval; aggregate unbounded | **07 (scope boundary, documented)**: per-command bounded; futility signal (D8) mitigates loops; aggregate cap named for topic 09 |
| 10 | Frame-realm scripts (session.rs:1548) | page | per-eval, sum unbounded, result discarded | **07/H1′**: own B_frame=10s ledger; verdict surfaced on `frame.eval` |
| 11 | Parked/frozen time (topic 12; agent think time) | agent/human | n/a | **07/H2′ pause rule**: **never charged**; sidecar reads never pump, never charge (12's counterexample 3) |

Row 8 is a Discovery-grade cross-ref for the parent: 05's derived PoW cap silently moves a full bit when 07's T_eval lands; 05 must re-derive or its "safe today" is stale on ship day.

### 15. [MAJOR — C5] The shipped-default doc contract — SPECCED

Verified this pass: `WR_NAV_TIMEOUT_MS` has **zero mentions in docs/ + README** — its entire contract is the runtime.rs:784–795 comment whose heading says "Per-navigation wall budget (the cnn.com fix)" and whose body says "applies to EACH eval… 0 disables" (lies in the heading, confesses in the body); SITE-SWEEP-LIMITATIONS.md:28 ("45s sweep cap hit; config, not engine") and :86 ("higher cap for known-heavy sites — configuration, not engine limitation") both drift the day the engine arms.

**v2 rule (H10′):** a **new env `WR_NAV_BUDGET_MS`** for the navigation sum (default 45000; `0` = documented "nav budget disarmed" — handled at config parse as unbudgeted, never as an armed 0.0 limit); **`WR_NAV_TIMEOUT_MS` keeps per-eval semantics unchanged** — no deployment that tuned it as per-eval silently gets a nav cap. The runtime.rs comment is rewritten so heading matches body. SITE-SWEEP-LIMITATIONS.md:28/:86 updated on ship day: the engine arms 45s by default; the knob is first-class; the per-site override story is the documented retry policy. The shipped doc carries the honest confidence sentence verbatim-grade (D7 leg 3).

### 16. [MINOR — C6] Reason column — RESOLVED: no ALTER TABLE; sibling + bytes_out ride along

Verified this pass: the ledger schema is `skillion_audit (… verdict TEXT NOT NULL, error TEXT NOT NULL)` (shell.rs:173–181) — **no reason column**, and the table is INSERT-only (the reason rides the error string the timeout branch already builds: "proc exceeded wall_ms budget ({wall_ms}ms); child killed (partial stdout {} bytes)", skillion.rs:1203–1207). `record_audit` takes `bytes_out: usize` (verified :694–703) and the success audit passes it (:1227).

**v2 rule (H5′):** **no schema change** — an ALTER TABLE on an append-only ledger for information the string already carries is refused. The fix: `match` on `drive_async(proc_fut)` (instead of the bare `?` at :1219) so **both** Err arms are audited at the same seam — the timeout arm *and* the `Ok(Err(e))` "proc wait failed" sibling (:1194) — each with `record_audit(..., "error", &err)` **and `bytes_out = stdout_buf.len()`** (the partial-output rule-5 disclosure; the branch already collects the buffer at :1198–1201); `fuel_used: None` → the −1/"unmeasured" convention (:708–712). The anchor test turns green; the sibling can no longer exit silently.

### 17. [MINOR — B5] GCRA cut from v1 — ADOPTED as a decision

Verified this pass: **cost.rs contains no GCRA** — it is a passive SQLite ledger (INSERT :44, SUM :61–77; the brief's premise corrected); the real GCRA is `rate_limiter.rs` (τ = interval·(burst−1), :39–41), already wired and **on by default** for per-origin politeness (network.rs:361 `rate_limiter.acquire(host)`). On the synchronous host-call lane (`block_in_place` + `block_on`, runtime.rs:531–538) calls cannot arrive in parallel, so budget-GCRA's only observable effect is **injected wait** — charged to the ledger (accelerating exhaustion for the same content) and page-visible (topic-06 fingerprint surface).

**v2 rule (H4′):** budget-lane GCRA is **cut from v1** (a decision, not a deferral; parked behind topic 06's timing analysis if ever wanted). v1 ships: per-call h + total B + the existing per-origin GCRA untouched. And the straddler analysis is honored in the design: for every fixed h there is a legitimate endpoint whose tail straddles it (FK(3s) = 47.5%/call at m=2.9/σ=0.55; P(≥1 killed in 20 calls) = 100%; the same construction transposes to h=12s at m=11) — tiering moves the straddle point, it cannot remove it. Therefore **deadline-coupled cancellation is the primary kill rule** (abort iff projected end > D_nav — kills only calls that genuinely cannot fit in the remaining budget, FK ≈ 0 among calls that fit), and tiered h survives only as the bound on the **uninterruptible stretch** (the overage term h in B + h + T_ser — a hung call must end even when the ledger has room), never as a content-kill rule. The 02-research corrected burst table (row 5: start 1.70/wait 1.50) is retained for the day the throttle is ever revisited.

---

## v2 hypotheses

### H1′ — Spent-accumulator navigation ledger, minted pre-fetch, injected via the runtime seam

**Mechanism.** `NavLedgerState { nav_id: u64, budget_ms, spent_ms, phase, sub_meters {doc_ms, eval_ms, serialize_ms, host_wait_ms, telemetry_ms, screenshot_ms}, counts, futility, verdict }` behind `Arc<Mutex<…>>`, created at `Session::new`, injected by `configure_runtime` into `seam.0.nav_ledger` (the seam.0.* slot pattern — session.rs:302, shell.rs:1846) so every runtime **clone** (session.rs:301/:313) and every realm (frame :1536, skillion :930) shares it. Mint = in-place state reset, only from the whitelist call sites (D4), only **before** the work: `goto()` entry pre-fetch, POST-submit handler pre-:854, `goto_html()` entry, `read::read()` entry pre-fetch, frame-realm creation pre-:1548, action-nav tiers (H7′). Doc fetch wrapped in `tokio::time::timeout(T_doc=20s)` at the arm seam, charged as `phase:"doc_fetch"` (its own honest `doc_fetch_timeout` error distinct from `budget_exhausted`). Frame realms mint their own instance at B_frame=10s. Every arm goes through the guarded helper (D6 guard set); admission refuses at R≤0; the serialize reserve S≈0.3–1s is carved inside B.

**Predicted outcome.** cnn-class: 221s → ≤ B + h + T_ser ≈ 48.3s with 16 blocks partial + honest verdict; a blackhole origin: bounded at 20s with `doc_fetch_timeout`; a hung iframe under `frame.eval`: bounded at B_frame + h + T_ser with a surfaced verdict; the session lock is guaranteed back within B + overage on every navigation lane including frames.

**Feasibility.** ~1 type + 1 Session field + 1 seam slot + ~13 charge-site wrappers + 5 lifecycle rules + guard helper ≈ 300–400 lines with tests across ~6 files. Risks: the settle rule must not regress post-nav `eval`/`skill.run` (B14 fixture); the whitelist test must be grep-mechanical, not human-enumerated.

**Evidence to prove/disprove.** (a) B10 blackhole-doc fixture → 20s + verdict; (b) B16 frame fixture → bounded + verdict surfaced; (c) B14 stale-limit fixture → post-nav eval gets T_eval; (d) the whitelist CI test fails when a 9th mint site is added; (e) guard-set unit tests (0.0/negative/NaN/inf) all refuse-or-clamp, none disarm-or-panic.

**Math.** Composed bound (T_doc inside B): T_nav ≤ min(T_doc, B) + (B − doc_spent) + h + T_ser ≤ B + h + T_ser ≈ 45 + 3 + 0.3 ≈ **48.3s** worst (wait path + one q); common case B + ε. Session-lock occupancy per navigation ≤ 48.3s + T_doc-when-unbudgeted-config (documented: `WR_NAV_BUDGET_MS=0` restores today's unbounded behavior, by explicit operator choice).

### H2′ — Charging model: executed-work only (the pause rule), with the Σ-bucket identity

**Mechanism.** Charge windows: an eval's wall (including pump_jobs/injected drains inside the pass), host-call wall and backpressure waits inside evals, doc-fetch wall. Never charge: poll sleeps, parked/frozen/think time, sidecar reads. The ledger accumulates `spent_ms` per phase bucket; admission and arming compare `spent + projected` against `budget_ms`. Freeze composes structurally (nothing pumps while parked — attestation.rs:442–452 pins the clock; 12's D3); idle animations burn virtual clock only (minidom.js:4433/:4444; drain_timers is a fixed 25+4 passes).

**Predicted outcome.** A 20-minute handshake returns with R unchanged; a 30s wait on a quiescent page runs its full 30s at ~0 ledger cost; an animating-under-wait page costs its true per-tick work. The invariant `Σ buckets == wall_ms` holds exactly (every wall-second is spent inside exactly one eval, one host call, or the doc fetch — host calls demonstrably run inside the eval window, runtime.rs:531–538).

**Feasibility.** Small once H1′ exists: the charge is an elapsed-time read at each wrapper's return. Risk: defining the window boundary precisely (does the sync parena mirror at runtime.rs:1149 charge to serialize? — yes, it is inside the serialize pass). 

**Evidence.** Parked-freeze fixture: navigate → freeze → thaw → wait succeeds with R unchanged. Wait fixture: 30s wait on quiescent page, spent_ms ≈ 0. Σ-identity test on every fixture.

### H3′ — Admission control: admissions counted at loop entry; success + error caps preserved

**Mechanism.** At the top of the script loop (runtime.rs:~1087), before source acquisition: check the ledger's admission gate (R≤0 → refuse loudly; admissions ≥ 480 → skip-with-count), then proceed. Keep `MAX_SCRIPTS = 120` successes; add error-attempt cap 240; `fetch_failed` (dead-src) counts as an admission. Same shape in Python's loop (runtime.py:1178/:1262–1264 region). The count partition identity ships in the verdict (D5).

**Predicted outcome.** The all-erroring page (K throwing tags) and the dead-src page (K unfetchable tags) become bounded AND visible: `errored: K` / `fetch_failed: K` in the verdict, wall bounded by B regardless; partially-broken pages (150 throwing + 50 good) still run their good scripts up to the caps.

**Feasibility.** Small: one gate + two counters + verdict fields, both lanes. Risk: the 480 figure is a work-amplifier bound, not a wall bound — must be stated as composing with H1′, never substituting (24 min of dead-src admissions without the wall budget).

**Math.** Dead-src storm today: 10,000 × 3s = 8.33h invisible (verified arms: :1103–1106 counts nothing; :1004–1008 the 3s client). Under H3′: admissions ≤ 480 → ≤ 1440s of fetch time, and under H1′ the wall budget cuts it at B regardless; the *visibility* is the cap's real job (`fetch_failed: 480` in the verdict).

### H4′ — Host-call & transport lane: deadline-coupled cancellation primary; tiered h as the stretch bound; T_doc cap; GCRA cut

**Mechanism.** (1) Per-call: a host call is aborted iff its projected end exceeds the navigation's remaining budget (D_nav) — the immune rule (kills only calls that cannot fit; FK ≈ 0 among calls that fit). (2) Tiered h as the uninterruptible-stretch bound regardless of ledger room: static subresources 3s (the existing `fetch_script_source` class, runtime.rs:1004–1008), fetch/XHR 12s (Python-lane parity, runtime.py:688) — h bounds how long a *hung* call can outlive its start, not whether a *slow-legitimate* call may finish. (3) The doc fetch: T_doc=20s inside B (D1). (4) Budget-lane GCRA cut; per-origin politeness stays on the existing rate_limiter (network.rs:361).

**Predicted outcome.** A stalled subresource: bounded at its tier's h, `phase:"host_call"`, even mid-eval (V8 terminates when control returns; overage ≤ h). A slow-legitimate p95=2.5s API: finishes as long as R allows — never killed by a fixed cap it straddles. A late content-bearing XHR after 40s of burn: killed *because* projected end > D (honest — the verdict says so), not because it exceeded a tier.

**Feasibility.** Medium: bridge plumbing for cancellation + the two-tier timeout map + tests. The cancellation check needs a projected-end estimate — conservative rule: `elapsed > h_tier OR projected_end (elapsed + h_tier remaining allowance) > D` — derived in the research pass.

**Math (the straddle, worked).** Lognormal endpoint m=2.9s, σ=0.55 (a legal slow-API profile): FK(3s) = 1 − Φ(ln(3/2.9)/0.55) = 1 − Φ(0.0627) = **47.5%** — nearly every call killed by a fixed 3s cap; P(≥1 in 20 calls) = 100%. Transposed to h=12s at m=11s: identical shape. For every fixed h there exists a legitimate straddler; tiering moves the point, cancellation removes it. Deadline-coupled cancellation kills only calls with projected end > D — among calls that fit, FK ≡ 0 by construction.

### H5′ — Honest-verdict fix set, anchored by the failing proc test

**Mechanism.** (a) Proc runner: `match` on `drive_async(proc_fut)` (skillion.rs:1219) — both Err arms (timeout :1195–1209, wait-failure :1194) get `record_audit(..., "error", &err)` with `bytes_out = stdout_buf.len()`; no schema change (reason rides the error column, D16); the anchor test `test_proc_runner_wall_ms_timeout_kills_hanging_child` (assertion at :1421) turns green. (b) JS runner: snapshot **both** `set_fuel` (:937) and `set_time_limit` (:938) before the run; arm at `max(0.1, min(manifest.cost.wall_ms, R))`; restore both after (mirroring the wasm gate snapshot/restore :1003–1010); admission-refuse when `manifest.cost.wall_ms > R` (the 05 PoW interaction — loud refusal beats start-and-kill mid-hash). (c) The verdict shape: budget exhaustion rides Ok with the partial DOM (three-arm match, D12); `mark_runtime_loaded` stays on the partial arm; `serialize: rendered|fell_back_to_source` disclosed (runtime.rs:1148 fallback); `fuel` labeled unavailable (D13).

**Predicted outcome.** Every budget enforcement writes an auditable verdict; no success-shaped result for budgeted-out work; no state-wipe at the 11 lazy-load sites; no disarm regression for zero-cost manifests.

**Evidence.** Anchor test green; new assertions: skillion restores both meters; refusal when manifest > R; partial-arm mark present; serialize fallback disclosed.

### H6′ — Navigation identity: mint whitelist + mechanical CI test + Arc-carry inheritance

**Mechanism.** Budgets are minted only by `mint_nav_budget()` from the whitelist (D4); `document_epoch` is never observed for budget identity (all 8 bump sites excluded by construction — the attestation resume site :596/:465 included). Arc-carry: fork copies the handle (precedents network :1452, wasm_fuel :1453), so fork/restore/rewind inherit remaining budget by construction — no key lookups, no key-miss. Restore/rewind evals charge the ledger, admission-gated; refused loudly at R≤0 with the escape named in the error. Fork guard: refuse when R < g·B (g=0.2 ⇒ 9s).

**Predicted outcome.** `state.checkpoint → heavy → state.restore` loops, `attestation.resume` cycles, and click loops cannot mint fresh navigation budgets; fork bombs are bounded by one B per family; the whitelist CI test fails loudly on any new seam.

**Evidence.** B12 shell-restore-loop fixture (total wall ≤ B + ε across cycles); attestation-resume fixture (budget unchanged by resume); whitelist test source.

### H7′ — Action-nav policy and futility: two-tier mint + cumulative retry accounting

**Mechanism.** As derived in D9: agent-act navs (click-link :999, apply_action :1253) mint fresh B with `navs_minted` disclosure; effect-window navs (`__WR_NAVIGATED` :786, submits :827/:855) mint B_ind = 10s; both feed the per-(tab, origin) futility counter; K = 3 consecutive exhaustions → terminal `budget_exhausted_repeat` with the futility field naming the knob and the escalation lane. `dispatch_action_effects` follows at most one nav per action (verified :772–787), so per-action page-controlled work is bounded at B_ind + overage.

**Predicted outcome.** A 50-page healthy pagination completes (each page fresh, cheap); a baited retry loop terminates at 144.9s of lock occupancy with machine-readable advice; a page cannot convert one agent action into more than B_ind of induced-nav work.

**Math.** Retry pressure: 74.5 attempts/hr × 48.3s ≈ 3598s ≈ 99.9% lock occupancy ceiling for an unmitigated loop; K=3 caps it at 3 × 48.3 = 144.9s. B_ind: p99 = 5.9s (fit 1) / 7.8s (fit 2) < 10s — healthy redirects clear with ≥22% margin.

### H8′ — Verdict surfacing across every consumer surface

**Mechanism.** The five-surface spec of D12 (view line, Page JSON with partition-identity counts + retry_hint + X-of-Y blocks, audit class, trace via caused_by, caps manifest) + the mark contract (mark stays; `scripts_complete` separate) + the serialize-fallback disclosure + the fuel-unavailable label. `read.rs` carries `info.error_messages` and the budget fields into the Page (the CLI fallback `(raw_html, false)` stays as honest degraded render, now *disclosed* rather than silent).

**Predicted outcome.** An MCP agent that only reads `.view` sees the budget line and the real error count; an all-erroring page is never "errors=0"; a partial page is never presented as complete; a click whose induced nav exhausts shows the verdict in the trace bundle.

**Evidence.** B15 view-honesty fixture (all-erroring page view ≠ "errors=0"); MCP `browser_read` on an exhausted page returns the BUDGET line inside `.view`; trace fixture shows the verdict keyed by act_id.

### H9′ — Defaults and lane parity: B=45s on fiat + bounding; matched defaults both lanes; Python arming

**Mechanism.** B = 45s defended on the three legs of D7 (fiat + pathological bounding + honest confidence; harness parity dropped). Matched defaults: T_eval = 5s (T2 knee: 1→5s costs +5s total, 5→10s +2s, 10→30s +24s; error-set budget-invariant; title survives at every level), B = 45s, T_doc = 20s, h tiered 3s/12s, admission caps 480 — both lanes. Python arming per D11: monotonic accumulator in `goto`/`read_live`, per-script admission gate, per-eval `min(T_eval, R)` via `ctx.set_time_limit`, verdict fields on Python's Page, `js_info`-style disclosure preserved.

**Predicted outcome.** The heavy-finite class is bounded in the lane where it was measured; the cross-lane parity table (fetch 20s/20s, host 12s/12s, per-eval 5s/5s, B 45s/45s, T_doc 20s/20s) has no silent rows; Python's 10s per-eval tightening is disclosed as a change with the T2 knee derivation.

**Evidence.** B17 Python nav-sum fixture; a Rust-lane heavy-finite re-measurement (pre-lock stress, not a blocker).

### H10′ — Cross-topic ownership and the shipped-default doc contract

**Mechanism.** The 11-row table of D14 adopted with owners; the 05 re-derivation (d ≤ 22.99 bits at T_eval=5s; envelope reservation or refusal rule), the 03 screenshot carve-out (own phase + own arming + fuel-exempt declared + not charged to the page ledger), the 12 freeze composition (pause rule; sidecar reads never charge) — recorded as Discovery cross-refs for the parent to promote. The doc contract of D15: `WR_NAV_BUDGET_MS` minted, `WR_NAV_TIMEOUT_MS` unchanged, the runtime.rs comment rewritten, SITE-SWEEP-LIMITATIONS.md:28/:86 updated on ship day, the honest confidence sentence in the shipped doc.

**Predicted outcome.** No neighboring topic's derived number silently moves when 07 lands; no doc line drifts on ship day; the config surface cannot panic or silently disarm (D6 leg c).

**Evidence.** The whitelist + guard tests; a doc-diff review in the PR; 05's re-statement landing in 05's artifacts (owner: 05).

---

## Graveyard

Rejected v1 elements, one-line cause of death each:

1. **v1-H1's `deadline: Instant` ledger semantics** — charged parked/frozen/think time, false-killed navigate→think→act, and broke topic-12's parked handshake by construction (critic C attack 4; pause rule replaces it).
2. **v1-H1's arm-at-`process_fetch_result`** — the fetch at session.rs:638–643 precedes it; a hung origin never reaches the first eval boundary, so the ledger never existed (critic A attack 4).
3. **The "163 evals" worst-case arithmetic** — undercounted ~25×: attempts are unbounded (success-only break), injected drains/ws/telemetry missed; true range ~50–6,400+ (02-research Math §2).
4. **The `overage ≤ h + q = 3.05s` bound** — omits T_ser and misassigns q to run_scripts (checks ride eval returns, not pump ticks); corrected to B + h + T_ser ≈ 48.3s (02-research C2/§5).
5. **Harness parity as a B=45s evidence ground** — the same batch table's cnn 221s proves the "45s wall cap" method line never functioned; parity with a dead config line is policy, not evidence (critic A attack 8).
6. **Uniform h=3s per-call cap** — straddler endpoints false-kill at up to 47.5%/call, 12–29% of 10-call navs (02-research §4; critic A attack 10).
7. **Tiered-h as the content-kill rule** — the straddle transposes to any fixed cap; tiering moves the point, deadline-coupled cancellation removes it (critic A attack 10).
8. **v1-H3's budget-lane GCRA throttle** — wrong premise (cost.rs is a passive ledger), the real GCRA already governs politeness, and on the synchronous lane it only injects ledger-charged, page-visible wait (critic B attack 8).
9. **v1-H5's `document_epoch` keying** — a mutation counter with 8 bump sites; click-mint, restore-mint, attestation-resume-mint, fork key-miss (02-research H5 disproof; critic A attack 1).
10. **v1-H4b's `min(manifest_wall, R)` arming** — `manifest.cost.wall_ms = 0` computes 0 → disarms; regresses the existing `.max(0.1)` floor at skillion.rs:938 (critic A attack 7d).
11. **v1-H4c's literal "mark_runtime_loaded inside the success branch"** — converts a disclosure bug into a state-wipe bug at the lazy-load sites (critic B attack 10 / critic C attack 1); mark stays, completeness moves to verdict fields.
12. **The verdict's `runtime_loaded: false` on partial render** — breaks the lazy-load contract at 11 sites (8 shell.rs + 3 skillion.rs, counted this pass); replaced by `scripts_complete` + budget fields (critic C attack 1b).
13. **The `fuel_spent: 8_421_133` example** — phantom meter: `__dosh_step` has zero call sites in minidom.js; page JS is not fuel-metered (critic C attack 3).
14. **Epoch-keyed fork/restore budget lookups** — fork resets epoch to 1 and mints a new tab id; only Arc-carry works (02-research H5; critic B attack 5).
15. **"Admission-check even on the Err path" as the all-erroring-page fix** — bypassed by the dead-src zero-eval variant (10,000 tags = 8.33h invisible); replaced by admissions counted at loop entry (critic A attack 5).
16. **The v1 wait-composition rule in absolute-wall form** ("effective wait deadline = min(user timeout, remaining budget)") — wait sleeps are not page work; survives only in charged-work form (critic C attack 4).
17. **The v1 verdict JSON shape (no retrieval path, no partition counts, no retry guidance)** — rule-5 failure: silent truncation by omission; replaced by retry_hint + `script_tags_total == succeeded + errored + fetch_failed + skipped_by_admission` + X-of-Y blocks (critic C attack 2).
18. **The "45 = 1.61× the heaviest measured healthy total" calibration** — the 28s heavy-finite figure is a Python-lane measurement; the Rust heavy-finite ceiling is unmeasured (02-research counterexample 1; critic A attack 9).
19. **Fresh-per-action budget minting via epoch bumps** — hands the session-lock bound back to the page (1000 clicks × 45s ≈ 12.5h of "fresh" budgets; critic A attack 3 / critic B attack 2); replaced by the two-tier policy + futility signal.

## What the next research pass must stress

1. **The pre-fetch composition in code:** the exact mint placement in `goto()`/`read::read()`/the POST handler (the ledger must exist before the first `.await` on the fetch), and the `tokio::time::timeout` wrapper's interaction with the NetworkEngine pipeline (SSRF/rate-limit/cache/singleflight all sit inside the fetch — does the 20s cap the whole pipeline, and is that honest?).
2. **Charge-window boundaries:** precisely what delimits an eval's charge (pump_jobs, injected drains, the sync parena mirror at runtime.rs:1149), and the Σ-buckets == wall_ms test on every fixture.
3. **The frame-realm ledger:** B_frame=10s derivation against real frame workloads; the mint-at-realm-creation vs frame_runtimes.clear()-per-nav interaction (realms re-create per navigation — re-mint is correct there, verify no path reuses a realm across epochs); how `frame.eval` surfaces the frame verdict to the shell return.
4. **The two-tier action-nav policy against fixtures:** 50-page healthy pagination must complete; a page-initiated redirect chain must be bounded at B_ind per action; the futility counter must not trip on healthy pagination (reset semantics: per tab+origin, reset by any non-exhausted navigation — derive whether same-origin-only reset is required).
5. **The cancellation-check estimator:** the conservative projected-end rule for deadline-coupled host-call cancellation (elapsed + allowance vs D), and its false-abort rate on the §4 endpoint model.
6. **Python lane:** the monotonic accumulator in `goto`/`read_live`; the 2-pass module retry loop (runtime.py:1330–1345) interaction with admission caps; the verdict-field mirror on Python's Page.
7. **Rust-lane heavy-finite re-measurement** (the 28s number is Python-lane): measure a heavy-finite page on Rust `dosh read` before locking B — this is the one empirical gap the v2 defense concedes.
8. **The whitelist test mechanics:** the grep-derived CI test asserting `mint_nav_budget` callers == the whitelist; prove it fails when a 9th site is added (mutation-test it).
9. **05's re-derivation (cross-ref):** d ≤ log₂(r·5/ln20) = 22.99 bits at T_eval=5s; the envelope-reservation vs admission-refusal rule for PoW skillions; 05's "safe today" restated — owner: 05, but 07's pass must hand over the exact regime.
10. **The screenshot carve-out with 03:** the paint/encode eval's own arming (`min(T_eval, R_cmd)` where R_cmd is the command's budget, not the page's), the `phase:"screenshot"` verdict line, and the fuel-exempt declaration.
11. **The telemetry-bucket decision:** charge telemetry evals to a named bucket (proposed) vs exempt-and-disclose — verify the bucket keeps the Σ-identity testable without distorting the scripts phase.
12. **Settle-rule regression coverage:** the B14 fixture (post-nav `eval`/`skill.run` get T_eval, not R_stale) and the 11 lazy-load sites under partial renders.

## Verification trail

All reads/greps performed this pass, in the working tree (none inherited):

- `session.rs` — targeted reads: :537–546 (`runtime_needs_document` = `!loaded_runtimes.contains(tab_id)`; `mark_runtime_loaded` inserts — the lazy-reload gate), :630–700 (goto: fetch `.await?` at :638–643 **before** `process_fetch_result` at :646; `if let Ok((mutated, info))` at :667 discards partial DOM on Err; mark at :678 outside the Ok-branch; epoch :680; frame clears :681), :772–790 (`dispatch_action_effects`: single `__WR_NAVIGATED` follow → `goto` → `return Ok(Some(page))` — one nav per action, no loop), :854–855 (POST submit fetches then `process_fetch_result` — a second pre-arm fetch), :889–891 (goto_html same shape), :1527–1552 (`get_or_create_frame_runtime`: `configure_runtime` :1536, `let _ = rt.run_scripts(...)` :1548 with result discarded, insert :1551), :1437–1454 (fork: `get_or_create_runtime` :1443, gate/local_storage copies), :1421–1432 (rewind: `load_document` = chargeable evals). Epoch bump sites confirmed: :680, :890, :1057, :1145, :1232, :1339.
- `runtime.rs` — :782–801 (WR_NAV_TIMEOUT_MS: f64 parse unbounded, `> 0.0` gate — inf panics downstream, NaN silently disarms; the mislabeled "Per-navigation" comment), :1000–1010 (`fetch_script_source` fresh 3s-timeout client), :1081–1125 (the loop: break on `ran_count` :1090; dead-src `None => continue` :1103–1106 counts nothing; `ran_count += 1` Ok-only :1113; Err counted :1121), :1145–1149 (`__serialize().unwrap_or_else(|_| html.to_string())` — pre-script fallback).
- `skillion.rs` — :930–942 (JS runner: `set_fuel` :937, `set_time_limit((wall_ms/1000).max(0.1))` :938 — the floor H4b would regress; `runtime_needs_document` lazy-load :933), :694–703 (`record_audit(..., bytes_out: usize, ...)`), :1194–1228 (proc runner: wait-failure arm :1194; timeout arm :1195–1209 with honest string + partial buffer; `drive_async(proc_fut)?` :1219 before any audit; exit-fail audit :1223; success audit :1227 with `stdout_str.len()`), :1080–1086 (`__dosh_step` seam + "never a fabricated constant" disclosure).
- `shell.rs` — :170–186 (`skillion_audit` schema: verdict TEXT + error TEXT, **no reason column**; INSERT-only), :1536–1575 (wait: clamp 5s/30s :1539, break :1557, eval `__advanceTimerClock(50); __drainTimers()` :1560, serialize :1567, sleep(25ms) :1573), :1843–1849 (seam.0.active_cause slot — the caused_by pattern), :2047–2050 (`native_fuel_patch_linked: false` self-disclosure). Lazy-load census: `runtime_needs_document` call sites = shell.rs :881, :929, :1398, :1612, :1756, :1796, :1927, :2379 (8) + skillion.rs :776, :933, :993 (3) = **11** (the critics said 9 — corrected).
- `network.rs` — :155–182 (client builder: no `.timeout(`; `RateLimiter::new` in the engine :178–181), :361 (`rate_limiter.acquire(host)` — the real GCRA, already on). `rate_limiter.rs` :36–45 (τ = interval × (burst−1)). `cost.rs` grep: INSERT :44, SUM :61–77, no rate code — passive ledger, premise corrected.
- `doshgentv8/core/src/lib.rs` — :1673–1690 (`cancel_terminate_execution` per eval; watchdog armed only `if wall_limit > 0.0`), :1955–1961 (`set_time_limit` clamps `seconds.max(0.0)` — 0.0/negative disarm; NaN → 0.0 via f64::max NaN semantics).
- `attestation.rs` — :442–452 (freeze: `virtual_clock_ms = Some(frozen)`, `set_virtual_time` on the runtime), :590–598 (resume: epoch bump **:596**, `virtual_clock_ms = None` thaw — the 8th bump site + the topic-12 composition point). `webresearch/attestation.py` :465–466 (Python mirror of the bump).
- `minidom.js` — grep `__dosh_step`: **zero hits** (fuel is a phantom for page JS); `__timerNow` :4433, dues `__timerNow + delay` :4444/:4451; rAF frame boundary 16.6ms region :4456–4462 — the virtual frame clock.
- `read.rs` — :44–56 (fresh `Client::new()`; `Ok((mutated, _info))` discards the info; `Err(_) => (raw_html, false)` drops partials), :110–120 (hardcoded `"JS: ran in V8 core, errors=0"` at :115).
- `mcp.rs` — :259–265 (`browser_navigate` → `Ok(p) => p.view`), :285–292 (`browser_read` → `res.get("view")`) — consumers see only the view.
- Python lane — `runtime.py` :44–48 (per-eval arm only), :374 (run_scripts), :1263–1264 (`ran += 1` success-only); grep `monotonic|deadline|budget` → **0 hits**; `config.py` :157–165 (WR_JS_TIME_LIMIT_MS 10000, 0 disables).
- Cross-topic — 05's 02-research.md :299–301 (PoW "budget the WALL CLOCK… 10s default ≫ 0.5s envelope — safe today") and :436–439 (d ≤ log₂(r·10/ln20) = 23.99 bits — moves one full bit at T_eval=5s); 03-critic-C.md :105–111 (paint/encode zero-fuel; the demanded `phase:"screenshot"` + wall-arm rule); 12's 02-research.md :82–85 (parked ≈ 0 CPU because nothing pumps; `human_abandoned` mirrors 07's verdict shape).
- Benchmarks — bench-heavy-sites-v8-20261107.md :8 ("Method: … 45s wall cap per page"), :56 (cnn 221s in the same batch table — the cap never functioned), :79, :100 (Rust ">60s timeout").
- Docs — grep `WR_NAV_TIMEOUT_MS` over docs/ + README.md: **zero hits** (its contract is the code comment alone); SITE-SWEEP-LIMITATIONS.md :28 ("45s sweep cap hit; config, not engine") and :86 ("higher cap for known-heavy sites — configuration, not engine limitation").
- Arithmetic re-derived this pass (Python): 3600/48.3 = 74.5 attempts/hr → 74.5 × 48.3 ≈ 3598s ≈ 99.9% occupancy; K=3 → 144.9s; 10,000 × 3s = 8.33h; straddler FK(3s) at m=2.9/σ=0.55 = 47.5%; log₂(10/5) = 1.00 bit; 45/3.5 = 12.9×; rule-of-three 12.5%/10.7%.
- **Not re-run this pass:** `cargo test test_proc_runner_wall_ms_timeout_kills_hanging_child` — the FAILED reproduction stands on three prior independent runs (02-research, critic A, critic C); the branch structure was re-verified statically (:1194/:1195–1209/:1219/:1223/:1227, this pass) and the fix shape is unchanged by anything in v2.
