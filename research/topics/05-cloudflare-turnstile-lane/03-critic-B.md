# Critique B — 05-cloudflare-turnstile-lane (v1)

Critic B (feasibility/engineering), S3, 2026-11-30. Scope: attack the plan's realism — the
execution vehicle, the observation harness's hook surface, the verdict-contract integration, the
PoW deadline budget, the vault's stickiness preconditions, and the timeline. Every attack cites
`02-research.md`, `01-proposal.md`, or code I read myself (file:line in Verification trail §V).
The researcher's own live-probe artifacts (`/tmp/cf-full.html`, `/tmp/cf-head.txt`, `/tmp/orch.js`,
`/tmp/orch-head.txt`) still exist on disk and were re-inspected byte-for-byte this pass.

---

## Attacks

### 1. H3's "buildable today" is false in the Rust lane: the orchestrate never fetches.

**Claim under attack.** 02-research H3 feasibility verdict: "the lane is buildable **today** on the
live engine (V8 + minidom + gates-open + native WASM + byte-preserving clone + crypto)."

**Attack.** The orchestrate is not a `<script src>` tag — I re-read the captured shell: its only
script tag is the nonce'd inline bootstrap, which injects the orchestrate via
`document.createElement('script')` + `head.appendChild(a)` (verified in `/tmp/cf-full.html`). That
rides the injected-script detector queue, and in the **Rust lane that queue's fetch is dead by
default and broken when enabled**:
- `drain_injected_scripts` (runtime.rs:1027-1055) → `fetch_script_source` (runtime.rs:916-1010),
  which returns `None` unless `WR_FETCH_EXTERNAL_SCRIPTS=1` (runtime.rs:982-989) — an opt-in env
  gate that exists "so synchronous page loads on single-threaded runtimes never block on CDN
  bundles" (runtime.rs:981-983). Default off ⇒ the orchestrate is never fetched, `info.errors`
  never even records it.
- When enabled, the fetch runs on a **freshly built reqwest Client**
  (runtime.rs:1003-1008: `Client::builder().timeout(3s)`) with **no `cookie_provider`** — unlike
  the NetworkEngine client (network.rs:159-163, which wires `cookie_provider(Arc<Jar>)`). The
  orchestrate request therefore carries none of the `__cf_bm`/`__cflb` cookies the shell just set,
  and the fresh `__cf_bm` the orchestrate endpoint sets back (observed in `/tmp/orch-head.txt`) is
  dropped. The 02-research's own counterexample #12 says "the challenge handshake is cookie-bound"
  — a cookie-less orchestrate fetch is a different client to Cloudflare's edge.
- The fetch also bypasses NetworkEngine dispatch (SSRF filter, rate limiter, cache, ledger
  NetworkRecord); only the pre-check mock/block rules run (runtime.rs:936-972). A challenge-driven
  fetch lane that skips the SSRF guard is a security regression vector, not just a fidelity gap.

**Evidence.** runtime.rs:916-1010 (read in full), network.rs:159-163, `/tmp/cf-full.html` (bootstrap
injection), `/tmp/orch-head.txt` (fresh `__cf_bm` on the orchestrate response).

**Severity: BLOCKER** for the Rust-lane H3 claim as written. Not fatal to the lane: the Python lane
does fetch it (see #2 for that lane's own breaks). Fix sizing: reroute the injected-script fetch
through `NetworkEngine.fetch` (async seam) and condition the env gate on challenge-platform
origins — a focused patch, but it is real work the research did not count.

### 2. The Python lane's engine subresource egress bypasses the proxy — a split-IP handshake that invalidates H1's in-VM instrumentation and H3's proxied runs.

**Claim under attack.** 02-research H1 feasibility check: "Python lane has curl_cffi Chrome-124
impersonation (`webresearch/fetch.py:20`) and `WR_PROXIES` pool (`webresearch/session.py:2949-2951`)…
Nothing in H1 requires solving anything" — presented as the ready measurement substrate; and the
proposal's H3 capability story ("network: on") implies the engine's network lane composes with the
session's proxy.

**Attack.** The session's proxy reaches only the page-fetch lane. Inside `run_scripts`, the
engine's subresource clients are constructed **without any proxy**: `sync = httpx.Client({timeout,
follow_redirects, headers, cookies})` (runtime.py:687-696) and
`curl_sync = _curl_requests.Session(impersonate=chrome124, timeout, headers, cookies)`
(runtime.py:698-706) — no proxy kwarg; grep `_wr_proxy` in runtime.py: **0 hits** (the tag
`make_client` sets at fetch.py:213-215 is never read by the engine). Every JS-driven request — the
orchestrate src fetch (runtime.py:217-221) and all in-page fetch/XHR (`do_request`,
runtime.py:713+) — egresses from the host's **real IP**, while the page itself egressed via the
proxy. Consequences: (a) Cloudflare sees one cookie set arriving from two source IPs — per the
lane's own H2 model the direct/datacenter-IP lane is scored "challenged instantly"
(ANBC-RESEARCH-RFC.md:193-196), so every in-engine challenge run measures the *wrong*
configuration; (b) the host IP is disclosed to the challenge origin on every JS-driven request — a
privacy leak the lane must not ship. H1 step (3) "in-VM instrumentation … via existing
ledger/engine hooks" produces corpus data that is invalid until this is fixed.

**Evidence.** runtime.py:685-712, :217-221, :713-716; fetch.py:93-116 (`client_kwargs` proxy
threading), :206-215 (`make_client` tags `_wr_proxy`); session.py:2953-2971 (pool assigns proxy at
session create only).

**Severity: BLOCKER** for H1-step-3 / H3 through `WR_PROXIES`; **MAJOR** for the lane overall
(fix ≈ 20-40 LoC: thread `client._wr_proxy` into both engine clients — but it is a hard
prerequisite for any honest proxied measurement, and nobody priced it).

### 3. Even a successful challenge loses its clearance: engine-lane Set-Cookies land in throwaway jars.

**Claim under attack.** 01-proposal H3 predicted outcome (a): "JS runs → PoW/telemetry computed
genuinely → `cUPMDTk` continuation POST → content or `cf_clearance` issued — a fully honest clear";
H5's verdict `ok` requires "`cf_clearance` present in jar".

**Attack.** The continuation POST and every telemetry fetch are JS-driven, i.e. they ride the
engine lanes from #2. In the Python lane their responses' Set-Cookie headers land in
`curl_sync`'s own jar (runtime.py:700-706) — a closure-local session **discarded when `run_scripts`
returns** (the cookie snapshot at :705 flows one way, in). In the Rust lane the injected-script
fetch drops cookies outright (#1); only `host_fetch` reaches the persistent NetworkEngine jar
(runtime.rs:470-495). So the lane can genuinely solve the precursor and then **lose the
`cf_clearance` cookie it just minted** — the `ok` verdict's own observable ("present in jar") is
unreachable through the Python engine path. The jar-merge seam this requires (engine-lane response
cookies → session jar, with attributes preserved) is exactly topic 04's merge-lattice territory
(see #7's sequencing constraint).

**Evidence.** runtime.py:685-712 (jar construction + closure), :190-260 (drain), :713+ (do_request);
Rust runtime.rs:470-495 (host_fetch uses `self.0.client` = NetworkEngine client — the one
persistent path); datadome.rs:427-433 (`ok` = `att.passed || att.cookie_set`).

**Severity: MAJOR.**

### 4. The injected script element never fires `load` — the shell's URL restore never runs; the halt-list missed it.

**Claim under attack.** 02-research Discovery D6: the shell "rewrites the URL via
`history.replaceState(null, null, "/questions?__cf_chl_rt_tk=…")` and restores it on script load…
a primitive the engine already has… satisfied today."

**Attack.** The restore is registered as `a.onload = function() {history.replaceState(null, null,
ogU)}` (verified in `/tmp/cf-full.html`). Both drains only eval the fetched code — Python
runtime.py:213-239, Rust runtime.rs:1040-1055 — and **neither dispatches a `load` event on the
injected element**; the detector queue captures only `{src, text, type}` (minidom.js:259-273), so
the `onload` property is not even visible to the host. `replaceState` itself is real, but the
*restore* half of the primitive is not: the page's URL stays on the `__cf_chl_rt_tk` variant, and
any orchestrate logic that compares `location` against the bootstrap's `cOgUQuery`/`cOgUHash`
bookkeeping observes a divergent state. The research's primitive inventory checked the API exists
and missed the event contract around it — precisely the class of silent divergence its own
halt-list method exists to catch.

**Evidence.** `/tmp/cf-full.html` (onload registration), minidom.js:259-273, runtime.py:213-239,
runtime.rs:1040-1055.

**Severity: MAJOR** (halt-list-adjacent; cheap fix — fire `load`/`error` on the element after
drain — but it must be on the list before the first live run or the run's halt data is polluted).

### 5. The ledger-caps answer is right but unsized: a global raise is a heap regression; the safe design is a per-origin capture allowlist.

**Claim under attack.** 02-research H1 correction 3: "the sealed-bytes cap is 262,144 B
(`runtime.py:956-961`) < 628,503 B orchestrate. H1's step-4 archive needs a dedicated full-body
fetch path, not the ledger alone." (Correct — but it stops there.)

**Attack.** Two things the research left unsized: (a) **both lanes** have the same cap — Rust
`SEALED_MAX_BYTES_DEFAULT = 262_144` (telemetry.rs:80; NetworkRecord.response_body gated by
`capture_bodies`/`body_max_bytes`, telemetry.rs:289-290) while the NetworkEngine fetch cap is
10 MB (network.rs:65) — so in the Rust lane the orchestrate **fetches fine** and only the sealed
record truncates; the Python lane additionally truncates the ordinary `response_body` field at
50 KB (runtime.py:946-949). (b) Raising the sealed cap globally is **unsafe**: 628,503 B → base64
≈ 838 KB per record; heavy pages log 100-300 resource records per navigation (the ledger appends
per fetch/XHR), so a 1 MB sealed cap costs 84-251 MB per navigation held in `info` and re-serialized
into snapshots/checkpoints — the exact heap-pressure regression class
`docs/DOSH-HEAP-PRESSURE-PIPELINE-PLAN.md` was written to prevent. The safe design is a
per-origin full-body capture allowlist (`/cdn-cgi/challenge-platform/`) or a hash-keyed artifact
store beside the ledger — the lane spec should name it, not just "a dedicated path."

**Evidence.** runtime.py:940-961, telemetry.rs:80, :289-290, network.rs:65, :646-648.

**Severity: MINOR** (the research already routed around it; this pins the design so the implementer
doesn't take the naive global raise).

### 6. "cf-mitigated from the response headers" has no implemented backing anywhere — the harness's most load-bearing observable needs a new classifier and a signature change on both lanes.

**Claim under attack.** 02-research H5: "each Cloudflare observable is backed by implemented
detection code (`captcha.rs:91-96`, `attestation.rs:85-92`, **cf-mitigated from the response
headers**, cookie jar)."

**Attack.** Grep `cf-mitigated` across the repo: **zero** hits in our code (the only match is
vendored yt_dlp). Every existing detection surface is **body-marker only**: `captcha.rs:91-96`
(HTML contains `cf-turnstile`/`challenges.cloudflare.com`/`_cf_chl_opt`), `attestation.rs:73-92`
`detect_wall(html, url)` — the function does not even receive headers. The honest hook-site
enumeration the harness must build (none exists today):
- **Python:** response headers are available at `FetchResult.headers`/`Page.headers`
  (types.py:251) and in the ledger record (runtime.py:948); the natural classification site is the
  read path's existing 403 auto-retry block (read.py:224-235, where `_try_resolve_datadome` already
  sits at read.py:29/:226) — the Turnstile hook belongs beside it. Extending
  `attestation.py:113 detect_wall(html, url)` with header state changes its signature and ripples
  to attestation.py:184, :351.
- **Rust:** `FetchResult.headers` is in scope at `process_fetch_result` (session.rs:649;
  fetch.rs:24); `attestation.rs:73 detect_wall(html, url)` same signature problem, callers at
  attestation.rs:181, :429. Note also that both `detect_wall`s are **pull-based** (inspect/handshake
  commands) — neither lane classifies walls at navigation time today, which is what a state
  machine needs.
- **Cookies:** the only existing classification is a name list — `WAF_TOKEN_NAMES`
  (profile.py:26-42) contains `cf_clearance`, `__cf_bm`, `cf_chl_2`, `cf_chl_rc_m` but **lacks
  `__cflb`** and the issuance-time `cf_chl_*` names the research itself observed. Cookie-delta
  observation is new code on both lanes (jar sites: Python session client jar; Rust
  network.rs:136 + seam sync session.rs:398-530).

**Evidence.** grep cf-mitigated (0 hits); captcha.rs:91-96 (read in full); attestation.rs:73-92;
read.py:29-80, :218-235; profile.py:26-42; types.py:251.

**Severity: MAJOR** — the quoted sentence is false as written, and the real hook surface (new
classifier + two signature changes + navigation-time wiring) is the harness's true cost, which
moves H1 from the proposal's "LOW, ~200-400 lines" to LOW-for-transport-only, MEDIUM-with-in-VM
(see #2: in-VM needs the proxy plumbing first).

### 7. Topic-04 sequencing is unpriced: the vault on today's seams is a security regression, and pre-topic-04 cookie observations are not reproducible post-topic-04.

**Claim under attack.** 02-research H5 parameter honesty: "vault (origin, IP, JA4)-keying is a
build item — today's vault is name-based" — treating keying as an isolated line item.

**Attack.** Today's seams are not merely un-keyed, they are **leaky** — and the lane plans to build
cookie observation and clearance persistence directly on them: the Rust seam drain re-adds JS
cookies against the *current* page URL (session.rs:464-488) and `host_get_cookie` returns all seam
cookies unfiltered (runtime.rs:371-382) — topic 04 brief items 1: host-only cookies re-scope
cross-origin; the Python checkpoint/restore collapses the jar to name→value (shell.py:392-406) —
topic 04 brief item 4: **expiry is lost**. Concrete failures: (a) a vault persisting `cf_clearance`
through these seams can replay it to the **wrong origin** — an SOP exfiltration regression, not
just a failed clear; (b) the vault's own T_exp measurement needs the Set-Cookie `expires` attribute
at issuance, which the Python checkpoint path drops today; (c) topic 04's origin-scoping will
*change* `document.cookie` visibility mid-challenge, so H1's in-VM cookie observations captured
pre-topic-04 are not reproducible post-topic-04. **Sequencing constraint for the lane spec:** build
the harness's cookie reads behind a thin adapter targeting topic 04's record format (origin,
host_only, path, secure, expiry); build the vault's persistence strictly after topic 04 lands; if
the two land together, re-run the cookie-delta portion of the probe corpus once after.

**Evidence.** topic 04 brief items 1+4 (session.rs:298-313, :468-488, runtime.rs:371-382,
shell.py:392-406 — cited there and spot-verified here: session.rs:464-488 read);
attestation.rs:33-41 (name-based `CLEARANCE_COOKIE_NAMES` read).

**Severity: MAJOR** (cross-topic dependency; cheap to honor if stated, a security bug if not).

### 8. H4's engine-side d_max ignores topic 07's proposed T_eval=5s, the single-eval/chunked distinction, and the fact that the 45s cap is config-only today.

**Claim under attack.** 02-research §M3.5: "engine default budget 10s ⇒ the engine-side cap is
d ≤ log₂(r·10/ln20) = 23.99 bits at 10⁷ — above the assumed server window, so the engine does not
falsely kill real PoW."

**Attack.** Three corrections, none fatal to the direction: (i) Topic 07 (this wave) proposes
T_eval = 5s per-eval (07-proposal Math: "Default budget derivation (B = 45s, T_eval = 5s)") — under
it, a synchronous PoW inside one eval gets d_max = log₂(10⁷·5/2.9957) = **24.0 bits**, a bit less
than the research's 23.99-at-10s figure assumes stable. (ii) The single-eval and chunked cases have
different bounds and the research conflates them: a WASM loop inside one eval is bounded by the
per-eval watchdog (10s today / 5s post-07); a PoW chunked across timer callbacks is bounded
per-pass by the same watchdog while the **sum** is bounded today only by the sweep harness's 45s
*config* cap (bench-heavy-sites-v8-20261107.md:8; 07-proposal fact 2: the navigation sum is ~163
evals × per-eval budget and is currently unbounded in the engine). Post-topic-07 the chunked case
is bounded by B=45s minus the rest of the navigation — fetch (~1-3s), bootstrap + orchestrate
eval/parse, telemetry round-trips, continuation POST — call D_eff ≈ 30-40s ⇒ d_max ≈ log₂(10⁷·D_eff/2.9957) ≈ **26.6-27.0 bits**. (iii) The honest headline the research should state
explicitly: the engine-side caps (24-27 bits) sit **above** every plausible server window, so the
engine is permissive and the binding constraints are Turnstile's own (d, deadline) — **UNVERIFIED,
UA3 stands** — and our single-core rate against a k-worker reference client (research's own H4
correction 2: Workers single-threaded per AGENTS.md:257 ⇒ effectively log₂(k) bits tighter). If the
server enforces ~0.5s, d_max = 20.67 bits regardless of our budgets; if the difficulty is adaptive
(E[T] = T_ref·k·r_ref/r), a 4-worker reference at T_ref=0.5s gives us E[T]=2s — fine against a 10s
eval, a coin-flip against a 5s eval (P=91.8%), dead against a 0.5s server window.

**Evidence.** config.py:157-165 (WR_JS_TIME_LIMIT_MS=10000), runtime.rs:796-801
(WR_NAV_TIMEOUT_MS=10s, armed at construction), runtime.py:92-96 (MAX_SCRIPTS=120,
MAX_TIMER_PASSES=25), 07-proposal facts 1-3 + Math (B=45s, T_eval=5s, T_admit=10s, uninterruptible
host calls), AGENTS.md:257 (single-threaded Workers).

**Severity: MINOR** (arithmetic intact; the budget story must be restated per-eval vs navigation
and per today vs post-topic-07).

### 9. H4 mode (ii)'s native executor would be uninterruptible by every existing bound — the watchdog finding implies a hazard the lane spec must close.

**Claim under attack.** 01-proposal H4: "the PoW is exposed at a documentable protocol surface →
a native executor (Rust SHA-256 …) performs the real search"; 02-research D5 correctly establishes
fuel is cooperative-only and the wall watchdog is the live bound.

**Attack.** D5's own facts make the native executor dangerous: the wall watchdog kills only when
control returns to JS (topic 07 fact 3: host calls run synchronously inside the eval;
`terminate_execution` is not honored mid-host-call), and the NetworkEngine client has **no
timeout** (network.rs:159-163). A host-callable hash loop with a wrong or absent difficulty bound
therefore hangs the eval **past** the per-eval watchdog, **past** topic 07's B=45s, at OS-TCP/CPU
mercy — the exact "uninterruptible term" disease topic 07 exists to kill, and the session lock
(mcp.rs:221 `Arc<Mutex<Session>>`) amplifies it to a whole-session stall. Mandatory lane-spec
constraint: the native executor carries its own hard iteration cap (n_max = r·D_hard) and wall
deadline, disclosed in the caps manifest; a PoW overrun must surface as `budget_exhausted`, never
as a hang. The research's D5 corrected the *fuel* myth but did not carry the consequence into H4's
own mode-(ii) design.

**Evidence.** network.rs:159-163 (no timeout), topic 07 01-proposal fact 3, mcp.rs:221 (session
mutex), 02-research D5.

**Severity: MAJOR** (trivial to satisfy, fatal to omit).

### 10. The vault's stickiness precondition is owned by nobody: topic 01 wires proxies but has no sticky-window item; the v1 verdict must be needs_new_ip-with-cold-jar, and "rotate egress IP" is unimplementable today.

**Claim under attack.** 02-research H5: "stickiness is a NEW requirement with zero current
support; E[L]'s constraint is therefore a hard prerequisite to put in topic 01's pool spec,
exactly as the proposal argues" — with the tightened bound T_rot ≥ 4.66·T_exp (§M4.4).

**Attack.** Verified: topic 01's proposal wires proxy support (wreq `Proxy::all` / reqwest
`proxy()`; 01-proposal H4(3), 2-3 days) but contains **zero** stickiness/affinity design (grep
`sticky` in 01-proposal: 0 hits). The current pool rotates per `create()` and pins `session.proxy`
for the session's life (session.py:2953-2971) with TTL eviction at 1800s (session.py:2945) — i.e.,
T_rot ≈ session lifetime, and 1800s < the ≥4.66·T_exp window for any plausible T_exp ≥ ~6.5 min
(T_exp itself UNVERIFIED, UA4 — no `cf_clearance` has ever been captured). Enumerating what must
exist before the vault is more than write-only: (1) topic 01 H4's proxy wiring in the Rust lane
(today: none — audit item 4); (2) a **sticky-window pool policy** that no topic currently carries —
this must be promoted into topic 01's pool spec explicitly (T_rot ≥ 4.66·T_exp once T_exp is
measured); (3) egress-IP **observability**: the vault keys on egress IP but the observable today
is the proxy URL, not the exit IP — residential providers rotate exit IPs server-side, so
stickiness needs provider-side session IDs: an **external dependency** the lane must state, not
assume; (4) topic 04's full cookie records for expiry capture (#7). **The v1 honest verdict
without all four:** the vault is write-only — mint (if ever), record `(origin, proxy-url, JA4
build, expiry)`, **refuse cross-key replay** (each forced rotation ⇒ `needs_new_ip`), and the
verdict's `what_next` must say the rotation costs the warmed jar: transplanting the jar to a new
egress IP is the cross-IP replay the spec's §5.1 model guarantees to fail, so rotation = fresh jar
= honest identity cold-start (per H2, s_id on the 30% dimension rises). Note also that the
remediation text the DataDome precedent ships ("rotate egress IP", datadome.rs:413-414) is
**unimplementable today**: no proxies in the Rust lane at all, and in the Python lane only by
destroying the session (which the vault must not auto-do mid-task without a verdict).

**Evidence.** session.py:2940-2985 (read), topic 01 01-proposal H4 (read), topic 04 brief,
attestation.rs:33-41, datadome.rs:403-417, 02-research §M4.4.

**Severity: MAJOR** (not a kill: the lane ships honestly without the vault's replay utility — but
the v1 claim must be downgraded, and the stickiness work item assigned).

### 11. Timeline: no milestone plan exists; the dependency-ordered sum shows the cheap kill-switch must run first, and H1's "LOW" is conditional.

**Claim under attack.** 01-proposal H1 "Effort LOW (~200-400 lines)", H3 "Effort HIGH (multi-week
lane)"; 02-research offers verdicts but no dependency-ordered plan (the brief's stage list is
ordering, not sizing).

**Attack/derivation.** Summing the work with the dependencies my findings add:

- **M0 (wk 1) — KILL-SWITCH:** add the D8 CryptoKey-clone parity test (research's own directive;
the one missing artifact), then replay the archived challenge (serve `/tmp/cf-full.html` +
`/tmp/orch.js` from a local mock; `session.goto` through the owned transport) and capture the first
halt-list. **This is the first milestone that can falsify the whole lane cheaply**: if the
orchestrate hard-requires an unimplementable primitive (GPU-attested values, real WebAuthn
attestation, …), stage 2 dies — the lane degrades to honest detection + `needs_human`/
`needs_new_ip` verdicts (still worth shipping for the 6/16 blocked sites), and H4/H5 die with it.
Cost ≈ 1 week, zero new infrastructure — the artifacts are already on disk and the engine exists.
Failure is a *success of the method* (the proposal's own H4 framing).
- **M1 (wk 1-2):** transport-only harness: state machine + the new `cf-mitigated` classifier
  (hook beside read.py:224-235; `detect_wall` signature change, #6) + probe corpus + the
  per-origin full-body artifact-capture path (#5). Depends on nothing. ~300-500 LoC + probe runs.
- **M2 (wk 2):** engine-lane plumbing — proxy threading into `sync`/`curl_sync` (#2), engine-lane
  Set-Cookie harvest into the session jar (#3), injected-script `load`/`error` events (#4); Rust:
  reroute `fetch_script_source` through NetworkEngine + un-gate challenge origins (#1). Depends on
  nothing; **blocks** every in-VM milestone. Unpriced by the research.
- **M3 (wk 2-3):** `turnstile.rs` verdict module mirroring `datadome.rs:379-443` + attestation
  wiring + synthetic-state tests. Ships execution-disabled (today's contract already returns
  `solvable=false` for `cloudflare:turnstile` at attestation.rs:85-92 — the honest floor). Depends:
  M1.
- **M4 (wk 3+, open-ended):** halt-list iteration from M0+M2 findings (`userAgentData`,
  `crossOriginIsolated`, script `load` events, single-threaded Workers, `performance.now`
  precision — research's own enumeration + my #4). This is the proposal's "multi-week" and it is
  genuinely open-ended: the halt-list is enumerable only by running.
- **M5 (post-M4):** PoW decode + executor with the self-bounded deadline from #9. Depends on M4's
  artifact decode (UA3 remains open until then).
- **M6 (blocked externally):** vault + sidecar — needs topic 01 proxies **plus the stickiness item
  topic 01 does not yet carry (#10)**, topic 04 records (#7), topic 12 sidecar. v1: write-only
  vault + refuse-replay + `needs_new_ip`-with-cold-jar.

Honest totals: M0-M3 ≈ **3 weeks** to a shippable honest-detection lane; M4 open-ended (2-6+ wks);
M5 1-2 wks; M6 blocked on three other topics. The proposal's H1-"LOW" is true only for M1's
transport-only steps; the in-VM step is M2-gated.

**Severity: MINOR** (planning gap, now closed).

---

## What survives

I tried to break each of the following and could not — they stand as verified:

- **The QuickJS ban / V8-only lane fact** (02-research D4): runtime.py:25,54-65 bans QuickJS;
  the minidom WASM interpreter (i64-as-i32) is unreachable dead code in the live build. The
  lane-spec ban on interpreter-for-challenge-code is sound.
- **The verdict-tree template**: I read `datadome.rs:379-443` in full — the five-state contract
  (`no_document`/`clean`/`needs_new_ip`/`ok`/`needs_human`) with bounded retries (1-4) is real,
  honest, and each Turnstile observable maps onto it modulo the research's own cType caveat.
- **The injected-script detector itself works** (the AGENTS.md story): minidom.js:249-273 hooks
  both `appendChild` and `insertBefore` (the historical lowercase-`nodeName` bug is fixed);
  the bootstrap's `createElement`+`appendChild` will enqueue the orchestrate in both lanes. What
  breaks is downstream (fetch gate, cookies, proxy, `load` events) — not the detector.
- **The inline bootstrap's first-order primitives**: the `nonce` attribute is extracted
  (tree.py:112) and the CSP nonce check passes against the **real** response headers (read.py:222
  threads `result.headers`; both CSP headers verified in `/tmp/cf-head.txt`); `btoa`/`atob` exist
  (minidom.js:8202, 8214); `history.replaceState` is real (the *restore* is what's missing — #4);
  `document.getElementsByTagName('head')[0]` resolves. The bootstrap should eval.
- **The 628,503 B orchestrate is fetchable and runnable at the size level**: MAX_SCRIPT_BYTES =
  4 MB (runtime.py:93) > 628 KB; heap cap 512 MB (config.py:168-174); V8 parse of 628 KB minified
  JS is tens of ms — the parent's "parse time, memory" concern is a non-issue; the real fetch-lane
  cap problems are the sealed-record truncations (#5), not the fetch itself (NetworkEngine
  max_bytes = 10 MB, network.rs:65).
- **The ESM-transform mutation hazard does not fire on this artifact**: I grepped `/tmp/orch.js`
  for `"import "` / `"export "` (the Python injected lane's module-heuristic triggers,
  runtime.py:223, :241): **0 hits**. Latent risk for future builds (disclose), not a blocker now.
- **The watchdog facts**: per-eval wall watchdog armed by default on both lanes (config.py:157-165;
  runtime.rs:796-801 — I read the arming code), fuel cooperative-only with
  `native_fuel_patch_linked: false` (shell.rs:2028-2049, research D5) — a real WASM PoW is bounded
  by wall clock, not falsely fuel-trapped.
- **The PoW math** (E[N]=2^d, Var, d_max = log₂(rD/ln(1/(1−q)))) and the **E[L] half-life +
  4.66·T_exp utilization bound** — re-derived; arithmetic correct (mod #8's budget restatement).
- **The single-document precursor claim**: I re-read `/tmp/cf-full.html` — no iframe, no widget
  markers; the Rust lane's lack of separate frame contexts does not block the precursor stage.
- **The ledger substrate exists** (sealed b64, runtime.py:956-961) and the research's own
  correction already routed around its truncation — my #5 only pins the safe design.

---

## Scoring inputs

- **Evidence: 7/10** — the research verified its claims with unusual precision (I re-verified
  datadome.rs:379-443, captcha.rs:91-96, attestation.rs:33-41/:495-503, the ledger caps, the
  QuickJS ban, session.py rotation — all accurate), but it stopped at the module boundary: the
  execution-vehicle plumbing (fetch gate, cookie-less fresh client, proxy-less engine lanes, no
  script `load`) went unexamined, and one H5 sentence claims implemented `cf-mitigated` detection
  that does not exist.
- **Feasibility: 6/10** — the lane is feasible and its honest v1 (detection + verdicts) is
  genuinely cheap, but "buildable today" is false in the Rust lane (#1) and conditional in the
  Python lane (#2/#3); the first-order costs are plumbing the research didn't count (M2), a new
  classifier surface (#6), and an open-ended halt-list; the vault is blocked on three other
  topics (#7/#10).
- **Impact: 8/10** — unlocks the 6/16 blocked sweep class, templates the WAF-lane pattern for
  DataDome main-frame/Akamai, and its verdict contract composes with the tested handshake (topic
  12 sidecar).
- **Novelty/Honesty: 9/10** — "execute the genuine challenge JS and disclose the caps" is the
  honest design the industry norm (telemetry spoofing) rejects; UA discipline held through both
  prior stages; the kill-switch framing (halt-list-as-deliverable) strengthens the method.
- **Risk-fit: 6/10** — unaddressed: the split-egress privacy leak (#2), the vault-on-leaky-seam
  security regression vector (#7), the uninterruptible native executor (#9), the vault assigned
  to a prerequisite nobody owns (#10). All fixable with constraints stated in this critique; none
  priced in v1.

---

## Verification trail

**§V1 — Code read this pass (all file:line my own reads/greps):**
- `dosh-browser-core/src/runtime.rs`: :26-27 (MAX_SCRIPTS=120, MAX_TIMER_PASSES=25), :916-1010
  (`fetch_script_source` in full — env gate :982-989, fresh client :1003-1008, 4 MB cap), :1027-1055
  (`drain_injected_scripts`), :1061-1160 (`run_scripts` — extract → fetch → eval → dispatch → drain),
  :470-495 (`host_fetch` uses `self.0.client` = NetworkEngine client), :796-801
  (WR_NAV_TIMEOUT_MS 10s arming), :812-817 (host registrations).
- `dosh-browser-core/src/fetch.rs` (in full): :24 (headers HashMap), :43-70
  (`navigate_headers` incl. nav-shaped sec-fetch on ALL requests — topic 01 H4's adjacent defect),
  :103-130 (`fetch()` — no Set-Cookie processing; jar lives in the Client).
- `dosh-browser-core/src/network.rs`: :130-175 (NetworkEngine — `cookie_provider(Arc<Jar>)`
  :160-163, **no timeout**), :65 (max_bytes 10 MB), :646-648 (sealed truncation).
- `dosh-browser-core/src/session.rs`: :633-700 (goto → process_fetch_result; headers in scope,
  unclassified; `mark_runtime_loaded` outside the success branch — topic 07's finding), :398-530
  (cookie sync region), :464-488 (seam drain — topic 04 target).
- `dosh-browser-core/src/datadome.rs`: :1-30 (module contract), :379-443 (verdict tree, full).
- `dosh-browser-core/src/captcha.rs` (in full): :91-96 (turnstile body markers), inspection-only.
- `dosh-browser-core/src/attestation.rs`: :30-41 (JA4 constants, CLEARANCE_COOKIE_NAMES),
  :72-110 (detect_wall body-only; turnstile `solvable=false` at :85-92), :493-505
  (handshake yield).
- `dosh-browser-core/src/telemetry.rs`: :80 (SEALED_MAX_BYTES_DEFAULT=262_144), :289-290
  (capture_bodies/body_max_bytes).
- `webresearch/engine/runtime.py`: :92-96 (caps), :190-260 (`_drain_injected_scripts` — no CSP
  check, no load event, curl_sync fetch), :374-386 (run_scripts signature), :685-712 (sync +
  curl_sync construction — **no proxy**), :713-716 (do_request), :940-961 (ledger sealed cap
  262,144 B; response_body 50 KB), :1175-1280 (initial script loop: CSP :1208/:1243-1246, cookie'd
  `client.get`, MAX_SCRIPT_BYTES :1241), :1479-1490 (session `_detect_wall` = login/OTP only).
- `webresearch/engine/tree.py`: :93-119 (extract_scripts; nonce kept :112).
- `webresearch/engine/csp.py`: :124-164 (script_source_allowed; nonce path :142-146; external
  host-match :147-161 — nonce not threaded for external).
- `webresearch/engine/minidom.js`: :245-273 (injected-script queue, {src,text,type} only),
  :8202/:8214 (btoa/atob).
- `webresearch/session.py`: :2940-2985 (pool: per-create round-robin, TTL 1800s, no stickiness).
- `webresearch/read.py`: :20-80 + :218-235 (DataDome auto-retry hook — the integration template).
- `webresearch/profile.py`: :26-42 (WAF_TOKEN_NAMES — no `__cflb`).
- `webresearch/fetch.py`: :85-116 (client_kwargs proxy), :206-215 (make_client tags `_wr_proxy`),
  :218-250 (impersonated session).
- `webresearch/config.py`: :157-174 (WR_JS_TIME_LIMIT_MS=10000; WR_JS_MEMORY_LIMIT_MB=512).
- grep `cf-mitigated` repo-wide: 0 hits in our code (vendored yt_dlp only); grep `datadome::solve`:
  0 call sites (advice text only at attestation.rs:379).

**§V2 — Artifacts re-inspected (kept from proposal §V2 / research §T2, still on disk):**
`/tmp/cf-full.html` (5,774 B — single nonce'd inline bootstrap; orchestrate injected via
createElement+appendChild with `a.onload` URL-restore; no iframe/widget markers; meta refresh 360),
`/tmp/cf-head.txt` (two `content-security-policy` headers; `cf-mitigated: challenge`;
`server-timing: chlray`; `__cflb` ~23 h; `__cf_bm` 30 min), `/tmp/orch.js` (628,503 B; 0 hits for
`"import "`/`"export "`), `/tmp/orch-head.txt` (fresh `__cf_bm` on the orchestrate response).

**§V3 — Cross-topic reads:** topic 04 brief (cookie seam rewrite targets), topic 07 brief +
01-proposal (B=45s/T_eval=5s/T_admit=10s derivation; per-eval armed both lanes; uninterruptible
host calls; 163-eval navigation sum; sweep 45s = config cap), topic 01 01-proposal (wreq/proxy
wiring H4; **no stickiness item** — grep verified), topic 08 brief (proc-gate/transport-auth scope
only — no session-affinity model; the parent's "topic 08 session model" cross-reference finds no
stickiness support there either, strengthening attack #10).

**§V4 — Math status:** #8's d_max restatements re-derived from the research's own formula
(ln 20 = 2.9957): D=0.5/5/10/35/45 s at r=10⁷ ⇒ 20.67/24.00/25.00/26.80/27.16 bits; chunked-vs-
single-eval distinction stated; adaptive form E[T] = T_ref·k·r_ref/r worked for k=4, T_ref=0.5s,
r_ref=r ⇒ E[T]=2s, P(T≤5s)=91.8%. No new math asserted beyond these; all UA flags (θ, T_exp, PoW
format/d, cf_clearance binding) remain honestly open in the source documents.
