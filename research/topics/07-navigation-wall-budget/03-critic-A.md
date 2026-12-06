# Critique A — 07-navigation-wall-budget (v1)

Adversarial pass over `01-proposal.md` + `02-research.md`. Every attack below was checked against the working tree this turn (greps + targeted reads + one `cargo test` reproduction + numeric re-derivation in sandbox). The research's disproofs and arithmetic largely survive re-verification — my attacks target what the research *missed inside its own findings*: an incomplete bump-site inventory, a salvage with an unresolved R≤0 corner, a guarantee whose arithmetic contradicts the research's own correction, a cap-fix bypassable by a zero-eval path, a disarm-trap instance inside the endorsed fix, a hollow evidence ground for B=45s, a tiered-h design defeated by its own math, and a verdict contract that baits retries.

## Attacks

### 1. The H5 disproof's bump-site inventory is provably incomplete — an 8th bump site (`attestation.resume`, BOTH lanes) was missed

**Claim under attack.** 02-research H5: "`document_epoch`'s own doc comment says 'incremented on every navigation **and DOM mutation**' (`session.rs:215`). Bump sites verified: `process_fetch_result` `:680`, `goto_html` `:890`, click `:1057`, type_text `:1145`, select_text `:1232`, `apply_action` `:1339`, and shell `state.restore` `:1204`." And Discovery 3: "Recommend a separate `nav_epoch` (mint at `process_fetch_result`/`goto_html` only)."

**Attack.** The "verified" inventory is not exhaustive. `grep -rn "document_epoch"` finds an 8th bump site the research never lists: `attestation.rs:596` — `resume_handshake` ends with `session.document_epoch = session.document_epoch.saturating_add(1);`, invoked by the shell command `attestation.resume` (`shell.rs:2539`), and mirrored in the Python lane (`webresearch/attestation.py:465-466`: `new_epoch = int(getattr(session, "document_epoch", 1)) + 1; setattr(...)`). Under epoch-keying, a clearance-gated page that repeatedly drives handshake checkpoint→resume cycles mints a fresh budget per cycle — the same restore-mint disease the research found at `state.restore`, one seam deeper, on both lanes. The disproof's *conclusion* survives (an extra bump site only strengthens "epoch is a mutation counter"), but the *salvage* does not get to inherit the research's "verified" confidence: a mint-point list derived from a grep that missed one site is a list that needs a mechanical guarantee, not an enumeration. The `nav_epoch` must be minted at an explicit call-site whitelist (a single `fn mint_nav_budget()` invoked from exactly two seams), never by observing `document_epoch` changes — otherwise the next missed bump site silently becomes a budget mint.

**Evidence.** My grep (all `document_epoch` references repo-wide): `attestation.rs:596` and `attestation.py:465` absent from the research's list; `shell.rs:2539` (`"attestation.resume"` arm) calls `resume_handshake`; `attestation.rs:580-596` read directly (cookie rehydration, epoch bump, `virtual_clock_ms = None`); `webresearch/attestation.py:455-466` read directly.

**Severity: MAJOR** (implementation trust in the salvage; the "verified inventory" standard was demonstrably not met).

---

### 2. The arc-carry salvage survives restore-loop *resets* — but the research never derives the restore-at-R≤0 corner, and the natural implementation disarms

**Claim under attack.** 02-research salvage: "actions and `state.restore` must NOT mint"; Counterexample 5: "`set_time_limit(0.0)` **disarms**… Any implementation that computes `min(T_eval, R)` with R clamped to 0 will silently disarm instead of 'tighten to zero.' Admission must refuse at R ≤ 0"; Counterexample 6 reserves S for serialize.

**Attack.** I first verified the reset attack *fails* against arc-carry: `state.restore` (`shell.rs:1160-1215`) rehydrates html/url/cookies/storage/history and runs `rt.load_document(&html, &url)` — the ledger is not part of checkpoint state, so restore does **not** reset an Arc-carried budget. Good. But `load_document` is 2 real evals — and the research never derives what the restore path *charges* or how it *arms* once the ledger is exhausted. Three possible implementations, all unaddressed:
- **(i) Admission refused at R≤0** → `state.restore` — a recovery mechanism — becomes impossible on an exhausted tab; the only escape is a fresh `goto` (network refetch). Defensible, but it is a policy the research never states.
- **(ii) Admitted + armed at `min(T_eval, R≤0)`** → `set_time_limit` clamps to 0.0 (`doshgentv8/core/src/lib.rs:1960`) and `eval_raw` arms only `if wall_limit > 0.0` (`:1679`) → the restore's evals run with **no watchdog at all**. The research's own disarm trap (Counterexample 5) re-enters through the very restore path it analyzes in the same document.
- **(iii) Restore granted a reserved mini-budget per call** → `state.restore → burn → state.restore → burn` mints the mini-budget every cycle; restore is nearly free today (no fetch, 2 evals), so K cycles ⇒ unbounded total wall — the exact disease again.

`rewind` (`session.rs:1421-1433`) has the same corner (it runs `load_document` + `update_page_after_action`) and is equally unaddressed. The salvage needs one explicit sentence: *restore/rewind evals charge the current ledger and are admission-gated identically to scripts; at R≤0 they are refused loudly, and the documented escape is a new navigation.* The fork guard gets this treatment (`R < g·B` refused); restore/rewind get none.

**Evidence.** `shell.rs:1190-1215` (state.restore: `load_document` at `:1199-1201`, epoch bump `:1204`); `session.rs:1421-1433` (rewind: `rt.load_document(&saved_html, &url)` at `:1429`); `lib.rs:1958-1961` + `:1679-1685` read directly (clamp + arm-if-positive).

**Severity: MAJOR** (design gap inside the salvage; the trap was found by the research but not applied to the path it just analyzed).

---

### 3. Arc-carry's restore-loop immunity is true but *vacuous* — the actual abuse vector is the unbudgeted act-path the research fences off as "scope"

**Claim under attack.** 02-research Counterexample 2: "H1's arm-point list does not charge `act`/`click`/`type_text`/`apply_action` evals — a 1000-action autonomous loop is bounded per-command (per-eval 10s) but not in aggregate. Out of scope for 'per-navigation' but must be stated as a scope boundary."

**Attack.** What work can actually burn wall *after* a restore? Scripts do not re-run (restore only `load_document`s). The heavy post-restore work is **actions** — and each action runs dispatch/serialize evals armed at the resident per-eval cap, *uncharged to any ledger*, and each click **bumps the epoch** (`session.rs:1057`; same at `:1145`, `:1232`, `:1339`). So the adversarial restore-loop the salvage must survive doesn't need restore to *reset* anything: loop `state.restore → click → click → … → state.restore → …` and the burn arrives through the act lane — bounded per-command (10s/eval) but unbounded in aggregate (1000 actions ≈ up to 2.8 h of `Arc<Mutex<Session>>` occupancy, every per-command budget "fresh"). Arc-carry closes the navigation-budget reset hole; the abuse simply moves one lane over, into the hole the research itself catalogued and then declared out of scope. A scope boundary is not a defense — the design needs an explicit aggregate bound (a per-tab occupancy ledger, or per-origin action GCRA composing with the Phase-5 lane), or the topic's own success criterion ("a hung page can no longer stall an autonomous loop") is only true for the navigation-shaped half of the loop.

**Evidence.** `session.rs:1057` (epoch bump inside click, after `dispatch_action_effects`), `:1145`/`:1232`/`:1339` (same shape for type/select/apply_action — all run evals, none in H1's arm-point list); 02-research Counterexample 2 (the conceded scope hole).

**Severity: MAJOR** (the scope-boundary claim does not survive its own adversarial case).

---

### 4. BLOCKER: H1's guarantee is internally inconsistent — the deadline arms *after* the unbounded fetch, and the research's own corrected bound (§5) omits T_doc

**Claim under attack.** 02-research verdict table: "H1 — **PROVEN** (with 3 corrections)"; Math §5: "⇒ **T_nav ≤ B + h + T_ser + ε ≈ 45 + 3 + 0.3 ≈ 48.3s guaranteed**"; correction C1: "the doc fetch is the first uninterruptible stretch and H1's checks cannot see it… No eval boundary exists before the fetch returns."

**Attack.** The arming point decides this, and I verified it in code: `Session::goto` fetches at `session.rs:639-643` (`self.network.fetch(req).await?`) **before** `process_fetch_result` (`:646-647`) — the proposal's arm point. `read.rs` is the same shape (fetch at `:35`, `Runtime::new` at `:46`, arm at `:47`). The `Runtime` — and therefore even the per-eval watchdog — does not exist until *after* the fetch returns. The main client has no timeout (`network.rs:160-163`; my grep over `network.rs`/`fetch.rs`/`session.rs`: zero `.timeout(` on the fetch path). Therefore under H1-as-specified: a stalled origin, or a slowloris origin dribbling the body at <1 byte/s (reqwest with no total timeout never errors on a trickling connection), hangs the fetch forever; the ledger is never created; the deadline never arms; `Arc<Mutex<Session>>` is held indefinitely. **The first eval boundary never arrives — the cnn.com-class hang is not killed by H1's mechanism.** It is killed only by C1 — which the verdict table files as a *correction* while §5's "guaranteed" 48.3s bound carries **no T_doc term at all**. The guarantee arithmetic contradicts the research's own correction in the same document. Worse, C1 as offered is incomplete: if the tokio wrapper adopts Python parity (20s), the composed bound is either 20 + 48.3 = **68.3s** (cap outside B — the quoted guarantee is wrong) or the 20s comes *out of* B (a legitimate slow origin spends 20s of the scripts' budget — a composition neither doc derives). And the bench never decomposes cnn's 221s into fetch vs scripts (`bench-heavy-sites-v8-20261107.md:79` gives one number), so the headline "221s → ≤48.3s" cannot even be attributed to the mechanism H1 proves. H1 must be re-stated: *arm the ledger at `goto`/`read` entry (pre-fetch), bound T_doc with an explicit timeout cap, and write the bound as T_nav ≤ min(T_doc_cap, B) + (B − T_doc_spent) + h + T_ser* — a derivation that appears in neither document.

**Evidence.** `session.rs:633-647` (fetch-then-arm order, read directly); `read.rs:29-53`; `network.rs:160-163` (builder, no timeout); `bench-heavy-sites-v8-20261107.md:8` ("45s wall cap per page" — the method) vs `:26-57` (cnn row: 221s, same table).

**Severity: BLOCKER** (the central guarantee is conditional on a fix the proof does not include; the corrected bound §5 is arithmetically inconsistent with correction C1).

---

### 5. The MAX_SCRIPTS finding is real but the research's fix framing is bypassable — the dead-src variant runs zero evals, counts zero errors, and is invisible to every count the research discusses

**Claim under attack.** 02-research Discovery 1 + Counterexample 10: "`MAX_SCRIPTS` caps successful scripts, not eval attempts… an all-erroring page evaluates every script tag it carries… Worth an explicit admission-check even on the Err path."

**Attack.** Verified first: the loop breaks on `ran_count` (`runtime.rs:1090`), `ran_count += 1` only in the `Ok(_)` branch (`:1113`), the `Err` branch counts `info.errors` and continues (`:1121`), `extract_scripts` is uncapped (`tree.rs:103`). All true. But the research analyzes only the *eval-error* variant and misses the strictly worse one: the **fetch-failure** path — `fetch_script_source(...) → None → continue` (`:1102-1106`) — increments *nothing*: no eval, no `info.errors`, no `ran_count`. A page with K dead-`src` script tags costs K × (DNS+TCP+HTTP, each capped at 3s by the script-fetch client `runtime.rs:1004-1010`) of pure network waiting: **10,000 tags ⇒ up to 8.33 h with zero evals and zero errors** — invisible to `MAX_SCRIPTS`, to the error-count bookkeeping, and to the research's proposed fix as worded ("admission-check even on the Err path" checks the clock after evals; there is no eval here to error). Only a pre-admission gate placed *before source acquisition* catches it — which H2's own wording ("before fetching its source") happens to say but the research's counterexample framing does not. The honest cap counts **admissions** — loop iterations entering the fetch/translate/eval pipeline — not successes, not errors, not evals.

**Evidence.** `runtime.rs:1090-1121` read directly (the full match with the `None => continue` arm); `runtime.rs:1004-1010` (3s client); `tree.rs:103` (uncapped extraction); derivation: 10,000 × 3 s = 8.33 h (sandbox-computed).

**Severity: MAJOR** (the fix as framed is bypassable; the research's own counterexample understates the hole it found).

---

### 6. "Count attempts not successes" has one real counterargument — and a two-cap answer the research should adopt instead of 1:1

**Claim under attack.** The honest-cap fix direction (my derivation brief on Counterexample 10 / Discovery 1).

**Attack/derivation.** Is there a reason NOT to count attempts 1:1? Yes, one real one: **partially-broken pages**. Today a page with 150 throwing scripts followed by 50 good hydration scripts runs all 200 (errors are free admissions — verified at `:1121`); 1:1 attempt-counting stops at 120 and silently skips the good ones — a content regression on a real class (browser-conditional scripts that throw in the wrong browser, A/B junk tags). But this counterargument does not rescue the current design: **free admissions are the bug** — an adversarial page gets unbounded free work precisely by making everything error or dead-src. The honest fix is two caps, preserving degradation semantics: keep `MAX_SCRIPTS = 120` for successes, add an **error-attempt cap** (e.g., 240 — the same instinct as the existing 25-message cap at `:1120`) and a **fetch-attempt cap** for the dead-src path (Attack 5); total admissions bounded ≈ 480 with the degradation path intact up to that bound. And state the composition honestly: any count-cap is a *work-amplifier* bound, not a wall bound — without H1's deadline the caps still leave K×10 s; they compose, they do not substitute.

**Evidence.** `runtime.rs:1090-1121` (the Ok/Err/None admission arms); `:1120` (25-message cap precedent).

**Severity: MINOR** (design guidance — but it blocks the naive 1:1 fix).

---

### 7. The disarm-trap family is bigger than R=0 — and the proposal's own H4b fix reintroduces it for zero-cost manifests

**Claim under attack.** 02-research Counterexample 5: "Any implementation that computes `min(T_eval, R)` with R clamped to 0 will silently disarm… Admission must refuse at R ≤ 0"; H4b: "arm at `min(manifest wall, remaining nav)` instead of overwriting."

**Attack.** Verified the base trap: `set_time_limit` clamps `seconds.max(0.0)` (`doshgentv8/core/src/lib.rs:1958-1961`); `eval_raw` arms only `if self.wall_limit > 0.0` (`:1679-1685`). Now the family, none of which the research derives:
- **(a) Negative R arises *naturally*.** The deadline fires mid-host-call; the next eval computes `min(T_eval, R<0)` → clamp → 0.0 → **disarm at the exact moment the budget is exhausted**. The likeliest victim is the research's own post-D serialize eval (Counterexample 6's reserve is the fix, but the research presents the trap and the serialize-reserve as two separate notes when they are one bug: the post-deadline control flow must never compute `min(T_eval, R)` with R≤0 — anywhere, not only in `run_scripts`).
- **(b) NaN silently disarms.** Rust `f64::max` ignores NaN ("if one argument is NaN, the other is returned") ⇒ `set_time_limit(NaN)` → `wall_limit = 0.0` → disarm, no error. One NaN `R` anywhere in the plumb-through silently disarms the lane. The admission rule "refuse unless R > 0" happens to be NaN-safe (NaN > 0 is false) — but only if written that way at *every* arm site.
- **(c) +inf panics at eval time — a live crash-from-config path today.** `WR_NAV_TIMEOUT_MS` parses as `f64` with no upper bound (`runtime.rs:793-800`): `WR_NAV_TIMEOUT_MS=inf` → `inf > 0.0` → `set_time_limit(inf)` → arm at next eval → `Duration::from_secs_f64(inf)` → **panic**. (`WR_NAV_TIMEOUT_MS=nan` → `NaN > 0.0` false → silent disarm by config.) The proposed `min(T_eval, R)` is safe only if R comes from bounded `Instant` arithmetic and is validated finite at every new arm site — unstated.
- **(d) The endorsed fix contains the trap.** Today the JS runner floors: `(manifest.cost.wall_ms as f64 / 1000.0).max(0.1)` (`skillion.rs:938`) — a zero-cost manifest gets **0.1 s/eval**, not disarm. H4b as written — "arm at `min(manifest wall, remaining nav)`" — computes `min(0, R) = 0` for `manifest.cost.wall_ms = 0` (a legitimate "no wall budget declared" value) → `set_time_limit(0.0)` → **disarmed skillion run = unbounded**, a regression from today's behavior, introduced by the fix the research endorsed while hunting this exact trap family. The correct formula keeps the floor: `max(floor, min(manifest_wall, R))` with the floor semantics stated.

**Evidence.** `lib.rs:1958-1961` and `:1679-1690` read directly; `runtime.rs:786-801` read directly (env parse, mislabeled "Per-navigation" comment, `> 0.0` gate); `skillion.rs:937-938` read directly (`.max(0.1)` floor); Rust std semantics for `f64::max`/`Duration::from_secs_f64` (NaN/inf/overflow).

**Severity: MAJOR** (concrete disarm regression inside the endorsed fix; plus live config-crash path today).

---

### 8. "Harness parity" as evidence for B=45s is hollow — the harness's own data proves the 45s cap never functioned

**Claim under attack.** 02-research Math §1: "**B=45s survives anyway, on different grounds:** (i) harness parity (the sweep cap is already 45s — bench line 8 — moving it from config into the engine is one number everywhere); (ii) 45s = 1.61× the heaviest *measured* healthy total…; (iii) it bounds the pathological class."

**Attack.** Bench line 8 says: "Method: `dosh read <url>` batch, **45s wall cap per page**." The *same document's* batch table records **cnn.com at 221s**. Two horns, both fatal to ground (i):
- **If the cap was enforced** during the batch, the 28 samples are right-censored at 45s by construction: "0/24 healthy renders exceed 45s" is then true *by construction*, and the rule-of-three (3/24 = 12.5%) measures **the cap, not the distribution** — the nonparametric floor the research correctly insists on is invalid under the very method its data came from.
- **If the cap was never wired** (the cnn row proves it was not, at least for cnn), then "harness parity" means inheriting a number that **never bounded anything** — parity with a dead config line.

Either way, harness parity is not behavioral evidence; it is administrative convenience ("one number everywhere") — a policy argument. The research's own honesty program (which correctly demolished the lognormal FK number) leaves this ground standing untouched. The honest defense of B=45s is grounds (ii)+(iii) *plus explicit fiat*: any B > 3.5s bounds the measured pathological class; 45s specifically is inherited from a config line that its own bench shows was never enforced; the FK quote should be "policy, not measured" — as the research's rule-of-three (12.5% CI floor) already implies. One sensitivity note the rule-of-three also misses: the three bot-wall early-exits are excluded from n ("24 genuine healthy renders"), but bot-wall pages are precisely the class a budget must not false-kill on a clearance-retry (topics 05/06) — shrinking n by excluding them dodges the interaction the budget will actually meet in production.

**Evidence.** `bench-heavy-sites-v8-20261107.md:8` (method, 45s cap) vs `:26-57` (cnn 221s in the same batch table) vs `:79` (cnn narrative); my sandbox re-derivation: rule-of-three 3/24 = 12.5%, exact binomial upper bound 11.73%; 3/28 = 10.7% / exact 10.15% — the research's arithmetic is right *given uncensored data*; the censoring is the attack.

**Severity: MAJOR** (the strongest-listed ground is evidence-of-nothing; the research accepted it without checking the same document's contradiction).

---

### 9. B's heavy-finite calibration is a Python-lane number installed on the Rust lane

**Claim under attack.** Proposal: "the heavy-finite class at T_eval=5s measures 28s (T2); … B ≥ 1.5 × 28 = 42s; round to 45s"; 02-research Counterexample 1 (admitting T2 "match[es] the Python lane's known ~26-27s profile") and Math §1 ground (ii), which still counts "1.61× the heaviest measured healthy total (T2's 28s…)".

**Attack.** On the Rust lane — the lane this budget is installed on — the same page measures 0.4–0.5s (bench table `:33`; re-run table "huggingface.co | Rust `dosh read` | 0.4s"). The heavy-finite class B is calibrated to protect (28s at T_eval=5s) **has never been observed on the Rust lane**; the class's measured existence is a Python-lane artifact the bench itself attributes to "the Python lane's own slowness." Rust-lane evidence alone supports B anywhere in (3.5s, 45s] with ≥12.9× margin over the heaviest healthy page — the choice of 45 is cross-lane fear, not lane data, and its cost is tail latency: the pathological class gets 45s of rope it does not need (cnn-class retry: 4.6× improvement at B=45 vs ~15×+ at B=10–15s). The research flags the lane ambiguity but does not propagate it into the B defense it endorses. Honest statement: "B=45s is safe on all measured Rust data by ≥12.9×; its heavy-finite justification is a Python-lane figure of unproven transfer; a Rust-lane re-measurement of a heavy-finite page should precede locking the default."

**Evidence.** `bench-heavy-sites-v8-20261107.md:33` (huggingface 0.5s) and the post-pipeline table ("huggingface.co | Rust `dosh read` | 0.4s"); 02-research Counterexample 1 (the admission); sandbox: 45/3.5 = 12.9×, 45/28 = 1.61×, 221/48.3 = 4.6×.

**Severity: MINOR** (the research carried the caveat inline; the number is safe — just not evidenced on its lane).

---

### 10. Tiered h does not fix the false-kill class it was derived against — the straddler endpoint re-applies at ANY fixed cap; the load-bearing fix is the deadline-coupled cancellation the research demotes to an "or"

**Claim under attack.** 02-research C4: "Design fix: tiered h (≈3s static subresources, ≈10–12s fetch/XHR), or h as a *cancellation check* (abort only when projected end > D) rather than a fixed cap."

**Attack.** The research's §4 model (lognormal per-call latency) is exactly right — and it defeats its own recommendation. Take the adversarial endpoint choice: latency with **median just under the cap** (m=2.9s, σ=0.55 — a legal slow-API profile): FK(3s) = **47.5%** — nearly every call killed (vs the research's 1.28–3.35% for its p95=2.5s endpoints). A 20-call page: P(≥1 kill) = **100.0%**; a 50-call page at the research's own m=0.5 numbers: P(≥1 kill) = 81.8%. The same construction transposes to h=12s with an endpoint at m=11s: identical. **For every fixed h there exists a legitimate endpoint whose tail straddles it** — tiering moves the straddle point; it cannot remove it. The only cap immune to the straddler is the deadline-coupled cancellation (abort iff projected end > D), because it kills only calls that genuinely cannot finish inside the remaining budget — FK by definition ≈ 0 among calls that fit. Add the cascade construction: the adversarial page issues its content-bearing XHR *last* (after 40s of burn) and gates hydration on its `.then()` — under `min(h, R)` arming, the late call is killed with probability →1 as R→0 **regardless of h**, and the nav "succeeds" with content lost. The research's own math therefore forces the design it demoted: the cancellation check is the load-bearing half; tiered-h should be demoted exactly as the GCRA-throttle half of H3 was.

**Evidence.** Sandbox re-derivation (lognormal FK): straddler m=2.9/σ=0.55 ⇒ FK(3s)=47.5%, P(≥1 in 20)=100.0%; research §4 table reproduced exactly (FK 1.28–3.35%; P(≥1 in 10) 12.1–28.9%; FK(12s) 5.8e-4…1.1e-11); 02-research C4's own wording ("or h as a cancellation check").

**Severity: MAJOR** (the recommended half of the fix is the weak half, by the document's own model).

---

### 11. The honest `budget_exhausted` verdict, unqualified, is retry-bait — the proposal's own "trains autonomous loops to retry-pointlessly" warning applies to the design's core deliverable, and neither doc analyzes it

**Claim under attack.** Proposal H1 verdict contract (`budget_exhausted` + `partial {blocks: 16, …}`, "never a fake 200") and the proposal's naive-solution warning: "a budget that kills healthy-heavy pages converts a slow success into a partial failure and trains autonomous loops to retry-pointlessly."

**Attack.** Derive the abuse case my brief demands. A page that burns its own budget (deliberate tar-pit or cnn-class accidental ad-stack) returns 16 blocks of partial content + an honest `budget_exhausted`. For the page this is self-harm (renders partially) — but for an **anti-bot page, self-harm is the goal**: the budget converts today's unbounded hang into a *bounded, honest-looking slow success*, which is strictly more retry-inviting than a visible 221s hang. Each retry costs B + h + T_ser = 48.3s of `Arc<Mutex<Session>>` occupancy; a baited agent retries at up to ~74 attempts/hour ⇒ ~99.5% session-lock occupancy by one page's bait. Budget exhaustion is therefore **not** a page-triggerable DDoS primitive against other commands (the page cannot call `goto` — verified: navigation is agent/MCP-initiated, `mcp.rs:295` → `dispatch.rs:47`) — it is a **bait-amplified denial**: leverage = verdict quality. Without a futility signal in the verdict (phase + `scripts_skipped` ratio + an explicit "budget fully consumed by page work; identical retry likely futile; escalate lane" field), the honest verdict *amplifies* retry traffic versus today's single long hang, and holds the session lock 48.3s per baited attempt. The proposal noticed this failure mode for false *kills* and forgot it for honest *exhaustions*; the research never mentions it. Composing mitigation: verdict futility field + the existing per-origin GCRA lane governing *navigation* rate (the Phase-5 machinery the brief already assumes).

**Evidence.** `mcp.rs:221` (`Arc<Mutex<Session>>`); `session.rs:633-647` (lock held across fetch+process); sandbox: 3600/48.3 = 74.5 attempts/hour ⇒ 74.5 × 48.3 = 3598s ≈ 99.9% occupancy ceiling; proposal H1's own warning text.

**Severity: MAJOR** (missing analysis in the core deliverable; the fix is one verdict field + one rate-lane note — but it must be specified).

---

### 12. Serialize-fallback honesty hole: a killed serialize silently yields the PRE-script document

**Claim under attack.** H1's "serialize-what-rendered" + the honest `partial` contract (proposal H1; research Counterexample 6).

**Attack.** `runtime.rs:1148`: `self.engine.eval("__serialize()").unwrap_or_else(|_| html.to_string())` — if the serialize eval is killed (by the deadline's own fire, or the per-eval watchdog), the fallback returns the **original, pre-script html**. Under the design, the most likely eval to die at the deadline is exactly this serialize — so the verdict's `partial.blocks` can silently describe the *un-rendered* document while the verdict claims "partial content, honestly." The serialize-reserve S fixes the arming, but the contract must also disclose *fallback-vs-rendered* (a `serialize: "rendered" | "fell_back_to_source"` field), or the honest verdict contains an undisclosed approximation — a violation of the project's own honesty rules.

**Evidence.** `runtime.rs:1145-1148` read directly (the `unwrap_or_else(|_| html.to_string())` fallback).

**Severity: MINOR** (one field; but it is an honesty-rule hole in the honesty fix itself).

---

## What survives

I attempted to break each of the research's load-bearing findings and could not break these:

- **The H5 disproof core.** `document_epoch` is a mutation counter. My independent grep confirmed all seven claimed bump sites (`session.rs:680`, `:890`, `:1057`, `:1145`, `:1232`, `:1339`, `shell.rs:1204`), confirmed the non-sites (`traverse` `session.rs:145-160` swaps html/url only — no bump, no runtime work; `rewind` `:1421-1433` — no bump, verified `update_page_after_action` `:1344-1402` contains no epoch write; `fork` `:1437+` — child built by `Self::new`, epoch resets to 1 at `:269`), confirmed the doc comment (`:215`), and found an **eighth** site (Attack 1) that only strengthens the disproof. The inheritance-rule derivation (fresh-on-restore ⇒ unbounded; inherit ⇒ ≤ B) is sound.
- **Arc-carry vs restore-loop *resets*.** I tried to construct the reset attack and it fails: the ledger is not part of checkpoint state; `state.restore` rehydrates html/cookies/storage/history only. Restore does not reset an Arc-carried budget — the research's salvage direction is correct (its gaps are Attacks 2–3, not the core).
- **The proc-runner anchor.** Independently reproduced this turn: `cargo test --lib test_proc_runner_wall_ms_timeout_kills_hanging_child` → **FAILED, panic at `skillion.rs:1421:9`** (0.45s; kill works, elapsed < 5s, "wall_ms budget" in message — only the audit verdict missing). Both unaudited exits verified: `Err(_)` timeout arm (`:1195-1217`) and `Ok(Err(e))` wait-failure (`:1199`), both returning through `drive_async(proc_fut)?` at `:1219` before any `record_audit` (exit-fail `:1223`, success `:1227`).
- **The no-timeout discovery.** My grep over `network.rs`/`fetch.rs`/`session.rs`: zero `.timeout(` on the fetch path (only a test-channel `recv_timeout` at `network.rs:841` and an unrelated 180s skillion timeout at `session.rs:1913`). Python-lane parity numbers spot-checked (`webresearch/fetch.py:18`, `shell.py:830-855` restore is pure rehydration).
- **The ran_count success-only cap** (Attack 5's verification) and the eval-count ranges: consts `MAX_SCRIPTS=120`/`MAX_TIMER_PASSES=25` (`runtime.rs:26-27`), drain structure 25+4+1+ws≤128 (`:866-910`, with the early break on `"0"`/`"false"`/`"null"` — the research's counts are upper bounds, honestly stated), `classic.into_iter().chain(deferred.into_iter())` (`:1081` — H2's hydration-risk population is real).
- **The research's arithmetic.** Reproduced exactly in sandbox: p50=1.0/p95=3.5 (nearest-rank, Hyndman 3.395); both lognormal fits (σ=0.7616/1.1830; FK(45)=2.90e-7/7.13e-5); SE(Q95)=1.065s; **SE(σ)=0.1849 ≈ 0.185**; FK range across ±1 SE = 2.04e-11…2.89e-5 = **6.15 orders** ("six orders" holds); rule-of-three 12.5%/10.7% (exact binomial 11.7%/10.2% — the approximation is conservative); the entire §4 h-table (FK 1.28–3.35%; P(≥1 in 10) 12.1–28.9%; FK(12s) 5.8e-4…1.1e-11); 163×10s = 27.2 min; GCRA τ=ρ(β−1) and reserve semantics (`rate_limiter.rs:37-56`).
- **The disarm trap at R=0** (verified — and extended, Attack 7); **the JS-runner overwrite leak** (`:937-938`, no restore in the js branch); **`mark_runtime_loaded` outside the success branch** (`session.rs:678`, `:885` — plus a detail the research missed: on `run_scripts` Err, the error *string* is discarded by `if let Ok`, so failed navigations report zero js errors); **the wait loop** (`shell.rs:1539` clamp 5s/30s, `:1557` break, `:1560` the only `__advanceTimerClock`, `:1567` serialize, `:1573` sleep — timeout bounds polls, not evals).

## Scoring inputs

| Dimension | Score | Justification |
|---|---|---|
| Evidence | **8** | Nearly every file:line cite re-verified true; anchor test independently reproduced; math reproduced exactly. Deductions: the "verified" bump-site inventory missed a site (Attack 1), the dead-src zero-count variant was missed inside the finding it did verify (Attack 5), and the harness-parity ground was accepted without checking the cnn-vs-cap contradiction inside the same bench document (Attack 8). |
| Feasibility | **7** | The seams and mechanisms are real and implementable (I verified the loop structures, the setter, the guard precedents). But the deliverable as it stands needs: C1 folded into H1 with T_doc in the bound (Attack 4), restore/rewind R≤0 rules (Attack 2), the H4b floor fix (Attack 7d), admission-gate placement before source acquisition (Attack 5) — all small, all currently unspecified, all load-bearing for the guarantees quoted. |
| Impact | **9** | Bounds a genuinely unbounded class (today's worst case: ~6,400 evals ≈ 17.9 h + unbounded host calls + unbounded fetch — all verified), delivers honest verdicts, greens the anchor test, frees the session lock. Tier-0 movement. |
| Novelty/Honesty | **7** | The self-downgrades are exemplary (lognormal → "design heuristic," rule-of-three floor, lane ambiguity, H2 UNCERTAIN, H3 split) — the honesty program works. But the verdict table still says PROVEN for a hypothesis whose headline guarantee is conditional on an unadopted correction (Attack 4), the B-defense retains a hollow ground (Attack 8), and the serialize fallback (Attack 12) is an undisclosed approximation inside the honesty fix. |
| Risk-fit | **6.5** | A disarm-trap instance lives inside the endorsed H4b fix (Attack 7d); the restore-at-R≤0 corner is open (Attack 2); the act-path scope hole is not a defense (Attack 3); the retry-bait behavioral risk of the core verdict is unanalyzed (Attack 11); tiered-h is defeated by the document's own model (Attack 10). None of these are fatal; all are unspecified risk the revision must close. |

Average: **7.5** → **REVISE** (6.0–7.9). The architecture is right; the guarantee arithmetic, the salvage corners, and the verdict's behavioral contract are not yet closed.

## Verification trail (this pass)

- `grep -rn "document_epoch"` (repo-wide, rs/js/py): full bump-site census — found `attestation.rs:596` + `attestation.py:465-466` (missed by the research); confirmed the seven research-listed sites.
- Reads: `session.rs:140-160` (traverse), `:210-218`/`:265-272` (epoch doc/init), `:633-652` (goto fetch-then-process order), `:660-690` (process_fetch_result: run_scripts Ok-branch, mark at :678, epoch :680, title :671), `:875-892` (goto_html same shape), `:1057`/`:1145`/`:1232`/`:1339` (action epoch bumps), `:1344-1402` (update_page_after_action — no epoch write), `:1418-1470` (rewind, fork: `Self::new` :1451, wasm_fuel :1453, unconditional mark :1468).
- Reads: `shell.rs:1160-1215` (state.restore: load_document evals, epoch bump :1204), `:1190-1215` + `:2530-2545` (attestation.resume arm → resume_handshake), `:1534-1580` (wait loop: clamp :1539, break :1557, eval :1560, serialize :1567, sleep :1573).
- Reads: `runtime.rs:24-28` (consts), `:782-805` (WR_NAV_TIMEOUT_MS f64 parse, no upper cap, mislabeled comment), `:866-912` (drain_timers + ws≤128 + early break), `:990-1010` (3s script-fetch client), `:1081-1125` (run_scripts: break :1090, Ok increment, Err continue, None→continue dead-src arm), `:1145-1150` (serialize + pre-script fallback), `:1004-1010`.
- Reads: `attestation.rs:455-490` + `:580-610` (initiate/resume handshake, epoch bump :596); `webresearch/attestation.py:455-475`; `webresearch/shell.py:825-860` (Python restore = pure rehydration).
- Reads: `doshgentv8/core/src/lib.rs:1955-1965` (set_time_limit clamp), `:1673-1690` (cancel_terminate + arm-only-if>0); `doshgentv8/py/src/lib.rs:82-90` + `:137-142` (facade stores unclamped wall_limit).
- Reads: `network.rs:155-182` (client builder, no timeout); `fetch.rs`/`session.rs` timeout grep (zero on path); `rate_limiter.rs:37-56` (τ, reserve); `tree.rs:95-115` (uncapped extract_scripts); `modules.rs:82-94` (translate_module).
- Reads: `skillion.rs:930-945` (overwrite + .max(0.1) floor), `:1190-1228` (timeout/wait-failure arms, drive_async? :1219, audits :1223/:1227), `:1415-1422` (anchor test).
- **`cargo test --lib test_proc_runner_wall_ms_timeout_kills_hanging_child`** in `dosh-browser-core`: **FAILED** at `skillion.rs:1421:9`, 0.45s — independently reproduced.
- Reads: `benchmarks/bench-heavy-sites-v8-20261107.md:1-58` + `:75-120` (method line 8, full 28-row table, cnn 221s row + narrative :79, Rust re-run table 0.4s huggingface, ">60s timeout" cnn); `benchmarks/bench-stress-gauntlet-20261108.md:95-103` (T2 table).
- Sandbox re-derivation (TypeScript, exact): rule-of-three + exact binomial bounds; SE(Q95)=1.065s, SE(σ)=0.1849; FK(45) under σ±1SE = 2.04e-11…2.89e-5 (6.15 orders); both §4 h-tables + straddler construction (m=2.9/σ=0.55 ⇒ FK(3s)=47.5%); dead-src storm 8.33h; 6,400 evals × 10s = 17.78h; retry-bait 74.5 attempts/hour ≈ 99.9% lock-occupancy ceiling; B margins 12.9× (Rust) / 1.61× (T2).
