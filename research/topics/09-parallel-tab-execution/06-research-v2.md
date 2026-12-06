# Research pass — 09-parallel-tab-execution (v2)

S2 PROVE pass (round 2) over `05-revision.md`'s v2 hypotheses. My mandate was to disprove or
stress each one and to independently re-verify the reviser's own new claims — the six angles:
the GCRA loop port, the cage invariant, P_nav, the reaper lease, the moat sentence's numbers,
and the Python ceiling / Rust concurrency story. Every load-bearing code claim was re-read
this pass at its cited site (trail at the end); the benchmark corpus was recounted by hand a
second time. **Result: all five v2 verdicts survive, but four of the reviser's own new claims
needed correction** — the μ_block attribution (the worker blocks for the eval *wall*, not the
eval CPU), the moat sentence's "observed worst-case committed 26 MiB" label (it is the
ladder-*granted* allowance, verbatim in the benchmark), the admission gate's unit (the
invariant is per-isolate, the specified gate is per-session, and runtimes are per-*tab*), and
the lease's in-flight signal (as written it is the lease itself, which dies exactly when a
long command needs it). None of the four kills a hypothesis; all four must land in the design
doc or it publishes wrong numbers in the honest direction's clothing.

## Verdict table

| # | Hypothesis (v2) | Verdict | One-line why |
|---|---|---|---|
| H1 | Cross-session pool: GCRA fix bundle + Σ-committed cage invariant + P_nav + lease-fenced reaper + mode-gated politeness/persona | **PROVEN** (with 4 amendments) | Every mechanism verified at its cited site (acquire never loops :107-123; Python twin correct :67-78; `total_heap_bytes` exists actor.rs:24 and equals committed lib.rs:1871-1874; ladder verbatim lib.rs:195-202; wait clamp 30 s shell.rs:1538; registry races real :116/:122/:126-134; key is `host_str()` O(1) network.rs:307-309) — but the port composes with the `(egress_ip, origin)` key only as *opaque* caller-canonicalized keys, the admission check as specified is O(n) blocking per admission and gates sessions while the invariant counts isolates, μ_block's attribution is the optimistic end, and "in-flight tracked by per-command lease renewal" is a self-defeating signal shape. |
| H2 | Intra-session per-tab sharding: DEFERRED | **UNCERTAIN** | Unchanged from v1: the deferral is sound (registry sessions already parallel via per-slot locks, mcp.rs:259+), the demand fraction f remains unmeasured, and the wait re-scope remains a dispatch-signature refactor (the poll body holds `&mut Session`, shell.rs:1541-1567). |
| H3 | Weave IsolateGroup / multi-cage: DECIDED NEGATIVE | **PROVEN** (negative) | Re-verified verbatim: default group + pointer compression ⇒ "total heap usage of isolates in a group cannot exceed 4 GB, not counting array buffers and other off-heap storage" (`v8-isolate.h:204-212`); `kPtrComprCageReservationSize = 1<<32` (`v8-internal.h:167`); no fork-build dependency: `ActorCommand` has `SetTimeLimit` (actor.rs:78) and no memory arm, spawn caps are construction-time. |
| H4 | Fork-based RL episode pool (step-API), gated on topic 04 | **PROVEN** (gated) | Fork path re-read fresh: `fork_parena()` session.rs:1445, whole-engine clone (cookie-jar share P5) at :1448, `load_document` re-parse at :1472, `mark_runtime_loaded` :1473 — the substrate and the topic-04 integrity gate are exactly as stated. |
| H5 | Python-lane parity: orchestration only, ~1-core compute ceiling, shared GCRA already exists | **PROVEN** | Code-verified this pass: GIL held across native evals (py lib.rs:87-89 inline `eval_raw` under `Python<'_>`, zero `allow_threads`), event loop blocked except stdin (only `to_thread` at shell.py:1831), Python fetch GCRA shared via the engine singleton (network.py:64 ctor, :87 lowercase hostname, :175 acquire, :300 singleton) — v1's "no Python fetch GCRA" was indeed false and the correction stands. |

## Per-hypothesis evidence

### H1 (v2) — the pool bundle

**(a) Shared-GCRA fix bundle — the defect is real, the port is right, the key has a port-shape
condition.**
- `rate_limiter.rs:107-123` re-read in full: `acquire()` wraps a `loop` that never loops — the
  Ok arm returns at `:110`, the Err arm sleeps once (`:112`), then **grants unconditionally**
  by re-inserting under the **raw** host key: `inner.hosts.get(host)` at `:116` (not the
  canonicalized key `check()` computes at `:83`), `tat.max(now) + interval` at `:117`,
  `hosts.insert(host.to_string(), …)` at `:118`, `return wait_dur` at `:119`. The comment at
  `:113` ("Re-check after sleeping to guarantee compliance") is false — there is no re-check.
- The herd, re-derived (Math §A): every throttled worker wakes at the *same absolute deadline*
  (TAT − τ), and all are admitted in the same instant. Under v1's mean-rate-only test this is
  invisible; under the inter-arrival assertion it is a hard fail. The blocker stands.
- `check()`'s Err path returns before the insert (`:95-98` Err, insert at `:101` on Ok only) —
  a throttled request does not advance the TAT — so the Python twin is the only correct shape:
  `rate_limiter.py:67-78` (`waited_total = 0.0; while True: wait_time = await self.check(host);
  if wait_time is None or wait_time <= 0: return waited_total; await asyncio.sleep(wait_time);
  waited_total += wait_time`). The 8-line Rust port as drafted in 05-revision is faithful.
- **Key cost, derived (task angle a):** the sole production call site passes
  `parsed_url.host_str()` (network.rs:302 `Url::parse` → `:307-309` → `acquire(host)` at
  `:361`). The URL is parsed on this path regardless (robots/CORS/SSRF gates need it), so the
  canonical-origin component costs O(1) — a field access plus a lowercase. **No DNS-resolved
  IP is available pre-fetch here, and none is needed**: the egress component is the *client's*
  egress (what the site sees), not the target's resolved address; reqwest resolves internally
  and does not expose it on this path. Today the Rust lane has no proxy support at all (grep
  `proxy` in network.rs/fetch.rs: zero hits), so egress = the local interface = a constant, and
  the tuple key degenerates to per-origin at zero marginal cost. When topic 01's proxy pool
  lands, the egress component is the proxy's IP from pool config — again O(1), no I/O.
- **Port-shape check (task angle a): does the fix compose with the
  `(egress_ip, canonical_origin)` key without a second keying layer?** Yes — **iff the
  canonicalization moves to the key-composition site and the limiter becomes key-opaque.**
  The drafted loop calls `self.check(key)`, and `check()` today canonicalizes with
  `host.split(':').next().to_lowercase()` (`:83`). A composed key such as
  `"2001:db8::1|example.com"` under that canonicalizer collapses to `"2001"` — the IPv6 bug
  re-enters through the *egress* component this time, and any future `reserve()` wiring
  (until directive 16 deletes it, canonicalizing at `:61`) forms a divergent second keying
  layer. The honest shape: compose `(egress, canonical_origin)` once at network.rs:361,
  lowercase both components there, and make `check`/`acquire` treat the key as opaque (or
  apply "full lowercased host, no split on ':'" to the *raw host* before composition — which
  is safe because `host_str()` never carries ports, so the split only ever broke IPv6).
  One keying layer at the call site, none inside the limiter; the multi-spelling hammer test
  (directive 10 row 1) then pins the *caller's* canonicalization, which is where the bug lived.
- **IPv6 collapse, re-derived (not probed; no build was run — WHATWG serialization):**
  `Url::parse("http://[::1]:8080/").host_str()` = `"[::1]"` (brackets per WHATWG IPv6 host
  serialization); `"[::1]".split(':').next()` = `"["` — every IPv6 origin collapses into ONE
  TAT bucket (cross-origin over-throttling, a policy violation against the user), while the
  Err arm's raw-key read `"[::1]"` misses the `"["` entry and `unwrap_or(now)` (`:116`) mints
  a fresh bucket with the TAT debt reset (under-throttling). Both directions verified as
  derivations, matching the reviser's honesty note.
- **Injection sites verified:** registry `create()` is the single registry-side session path
  (registry.rs:65-72 → `Session::new` → `NetworkEngine::default()` at session.rs:243, whose
  `new` builds a fresh `RateLimiter` per engine, network.rs:180-183); `AppState::new` builds
  the default session the same way (server.rs:41-48) — so the reviser's "inject at
  `AppState::new` too (the default session keeps a private limiter today, a +1-engine
  politeness exception)" is correct and required: without it, the stateless REST lane sits
  outside the shared politeness story. `pub rate_limiter` field and Arc-shared clone
  (rate_limiter.rs:13-17) verified in v1 and unchanged on disk.
- **Structural gap confirmed:** `RateLimiterInner` carries ONE global `interval` field
  (rate_limiter.rs:20, 22) — no per-host map exists, so directive 7's `I_host = max(Crawl-delay, 1s)`
  needs new state, exactly as the reviser says. `crawl_delay` has zero enforcement call sites
  outside robots.rs (grep: empty). `enable_robots: false` in both lanes (network.rs:62;
  network.py:51).

**(b) Admission invariant — right field, right ceiling, wrong gate shape as written.**
- `ActorHeapReport` carries `total_heap_bytes` (actor.rs:24; full field list :22-36 — used :23,
  external :29, parena :31-33), served by `get_heap_report()` (actor.rs:544-551) — a blocking
  actor round-trip (channel → send → `rx.recv()`), queueable behind an in-flight eval bounded
  by `WR_NAV_TIMEOUT_MS` default 10 s (runtime.rs:793-800).
- The field is the cage quantity: `total_heap_size()` returns
  `get_heap_statistics().total_heap_size()` (lib.rs:1871-1874) = committed; `used_heap_size()`
  adds `external_memory()` (lib.rs:1866-1869), which the cage verbatim excludes
  (v8-isolate.h:204-212). The ladder envelope is verbatim `limit + max(64 MiB, limit/2)`
  (lib.rs:195-202). The reviser's field choice is correct and its justification holds.
- **But the enforcement as specified has two flaws** (Counterexamples #2–#4): "sampled at every
  admission decision" is an O(n) *blocking* poll of all live isolates per admission — at 120
  concurrent admissions that is up to 14,400 actor round trips per admission wave, each
  queueable behind 10 s of eval, and each poll is itself a blocking call on a tokio worker
  (the hazard class directive 3 exists to remove); and the gate's unit is the *session*
  ("121st session refused") while the invariant's unit is the *isolate* — runtimes are
  minted per tab (session.rs:298-313), so multi-tab sessions create isolates a session-level
  gate never sees. The O(1)-per-admission, contention-free shape: a process-wide
  `Mutex<AdmissionLedger>` (create-rate, not hot-path) holding a cached Σ `total_heap_bytes`
  refreshed by ONE background sampler (the only writer; readers load an atomic), plus the
  per-isolate spawn cap at the single runtime spawn site (runtime.rs:785) so the gate counts
  isolates where they are born. The reviser's own stress item 4 (push vs poll) defers this
  choice; my derivation makes poll-per-admission the rejectable option.

**(c) Executor + P_nav — the numbers agree, the attribution needs one correction.**
- The blocking surface is real: `DoshActorHandle::eval` = channel → send → `rx.recv()`
  (actor.rs:221-232); 20 `rx.recv()` sites in the handle block alone (:230 … :437); the
  actor runs on a dedicated `std::thread` (actor.rs:647-681) with an **unbounded**
  `std::sync::mpsc::channel()` (`:650` — the module doc at `:7-8` still says "bounded MPSC",
  confirmed doc drift), and `spawn` blocks its caller through isolate boot (`init_rx.recv()`
  :676-679). `#[tokio::main]` at dosh.rs:98 with no `worker_threads` override anywhere in
  dosh-browser-core (grep) ⇒ W = ncpu workers, process-wide.
- The three `block_in_place` sites exist — runtime.rs:529 (host_fetch bridge), runtime.rs:719
  (`run_async_host_call_inner`), step.rs:137 (`drive_async`) — so critic B's absolute "zero
  `block_in_place`" grep was wrong and the reviser's correction is verified. But none of
  them offloads a handle call: they wrap *async host calls inside eval on the actor thread*
  (runtime.rs:527-535: `Handle::try_current()` → `block_in_place` → else a **one-off
  current-thread runtime** per fetch) or a sync shell arm from a worker (step.rs:126-137,
  which exists precisely so the nested `block_on` doesn't deadlock the worker). The
  substantive finding (actor `rx.recv()`s pin tokio workers) survives uncorrected.
- P_nav = ⌊C/ρ̂⌋ = 20, the 3.0 CPU-s allowance, and the verdict bound 36 all re-derive
  cleanly and agree at the margin (Math §C). The correction: the reviser's "true eval-phase
  server is μ_block = W/(ρL) ≈ 17.3 p/s … numerically equal to v1's μ_cpu only because W
  defaults to ncpu" is wrong in its attribution — see Math §C: the worker is blocked for the
  eval **wall**, not the eval CPU, so μ_block = W/(e·L) with e ∈ [ρ, ~1]; equality holds only
  at the CPU-only end. This makes the `spawn_blocking` wrapper (class 2) **load-bearing for
  P_nav = 20 to be reachable as parallelism**, not a hygiene item — see Math §F.

**(d) Lease + reaper — the clamp is real, the TTL needs the right bound, the in-flight signal
needs to be independent of the lease.**
- The 30 s clamp is real: `timeout_secs … .clamp(0.0, 30.0)` at shell.rs:1538 (25 ms sleep at
  :1569). The create→attach window is real: `create()` inserts a slot with `attachments == 0`
  and no lease (registry.rs:65-72); `attach` with `id: None`/unknown *creates*
  (registry.rs:96-101), so a pool supervisor's create-storm is exactly where an
  idle-predicate reaper would kill; lease-at-create closes it — the reviser's fix is right.
- The registry races are real, re-verified: the exclusive check (`:116` load) and
  `fetch_add` (`:122`) sit **outside** the registry mutex (`get()` at :74 releases inner
  before returning the Arc); detach's `load`-then-`fetch_sub` (:128-133) can double-subtract
  from prev=1 and wrap `AtomicU64` to u64::MAX — blinding exclusive attach forever AND the
  reaper's `attachments == 0` predicate — the reaper is born dead for any session that ever
  double-detached. CAS on both sides, as specified.
- The TTL derivation needs one amendment (Math §D): 30 s is the max *wait* wall, not the max
  *command* wall — a navigation runs k evals at up to 10 s each (watchdog stacking) and,
  once directive 7's crawl defaults land, up to m politeness seconds *inside* evals; topic
  07's B = 45 s is the future bound, today it is unbounded for large m. 120 s survives the
  honest bound (≥ 2×45 = 90) but the published justification must cite max-command-wall, not
  the clamp. And the lease itself must not be the in-flight signal (Counterexample #6).

**(e) Politeness/persona/budget composition.** Verified: defaults I=50 ms/b=5 ⇒ 20 req/s
sustained per origin (network.rs:57-62); `enable_robots: false` both lanes; crawl-delay dead
(no enforcement call sites); no 429/Retry-After in the Rust lane (grep: only the
rate_limiter.rs:4 doc comment). The budget-clock interaction (directive 9) is correct and I
can strengthen it with a mechanism fact the reviser stated but I verified at the code level:
the GCRA `acquire` sleep sits on the fetch path (network.rs:358-361) which runs **inside the
eval on the actor thread** (runtime.rs:527-535 — the fetch future, including its throttle
sleep, executes on the actor's one-off current-thread runtime while the calling worker blocks
in `rx.recv()`), so politeness wait is inside the eval wall *and* the navigation budget —
pausing the budget clock during GCRA sleeps is necessary, not optional, once 1 req/s defaults
land (a 45 same-origin-request page consumes its whole B=45 s "waiting" at 1 req/s).

**(f)/(g) Sequencing and the verb.** Verified: the stateless REST path holds the process-wide
default-session lock (server.rs:121, :126) while registry sessions take per-slot locks
(mcp.rs:259, 302, 318, 332, 338, 346, 356, 371, 378, 385, 392, 399 — more sites than the
reviser listed, all per-session); so "fan out over registry sessions only" is the only
parallel substrate today, and P1/P2 are correctly re-scoped to intra-session class 3.

### H2 (v2) — intra-session sharding (deferred)

The wait poll body holds `&mut Session` through html clone, `extract_actions(…,500)`, the
blocking per-poll eval, `serialize()`, and the drain (shell.rs:1541-1567) — the re-scope is a
dispatch-signature refactor, not a slice. No new evidence changes v1's UNCERTAIN: the demand
fraction f is unmeasured; the class-3 placement (including the per-poll O(page) copy work) is
right; the documented sequential-tabs contract stands.

### H3 (v2) — IsolateGroup / multi-cage (decided negative)

Re-verified from the crate on disk: `v8-isolate.h:204-212` — "By default, all isolates are
placed in the same group… with pointer compression enabled, total heap usage of isolates in
a group cannot exceed 4 GB, not counting array buffers and other off-heap storage" (verbatim);
`kPtrComprCageReservationSize = size_t{1} << 32` (v8-internal.h:167). The no-fork-build
claim verified: `ActorCommand` has `SetTimeLimit` (actor.rs:78) and no memory arm; the actor
boots via `DoshEngine::new_with_limit` (actor.rs:660), so spawn-time caps + Σ committed +
honest OOM are indeed the only enforceable path, all on the stock crate. Parked Phase F
remains right: the cage binds at 157 heavy isolates (4096/26 = 157.5 → 157; 158×26 = 4,108 >
4,096), above 120, below "thousands" (RAM kills thousands first at 23.4 GiB).

### H4 (v2) — fork-based RL episode pool (gated on topic 04)

Re-read fresh this pass (session.rs:1437-1474): `rt.fork_parena()` :1445; the whole-engine
clone — the P5 cookie-jar share — at :1448; `new_rt.load_document(&html, &url)?` :1472 (the
re-parse that makes the branch's DOM live); `mark_runtime_loaded` :1473. The topic-04
experiment-integrity framing is correct: a shared `Arc<Jar>` across episodes is
cross-episode auth bleed — contaminated rewards reported as clean, not a hygiene footnote.

### H5 (v2) — Python parity (orchestration only)

- GIL: `fn eval(&mut self, py: Python<'_>, …)` calls `self.engine.eval_raw(code)` inline
  (doshgentv8/py/src/lib.rs:87-89); zero `allow_threads` in py/src (grep: empty) — the GIL is
  held across every native eval; two Python sessions can never overlap evals in-process.
  Code-proven, not parameterized.
- Event loop: the only `to_thread`/`run_in_executor` in webresearch is the stdin readline
  (shell.py:1831) — every engine call blocks the loop. "~1 core, I/O-wait overlap only" is
  the honest published story, exactly as revised.
- The v1 factual error is confirmed corrected: Python HAS shared fetch GCRA — `RateLimiter`
  constructed in the Python `NetworkEngine` (network.py:64), enforced on the fetch path
  (`await self.rate_limiter.acquire(hostname)`, network.py:175), keys production-clean
  (`hostname = (parsed.hostname or "").lower()`, network.py:87), one shared
  `DEFAULT_NETWORK_ENGINE` singleton (network.py:300). Python needs only the dead-`reserve`
  deletion + reaper + cap raise (session.py cap 64 < 120, v1-verified at :2941-2947).
  Python's `check` uses the raw key internally (rate_limiter.py:58, 64) — safe only because
  the caller lowercases; the same key-opacity discipline as the Rust fix should apply.

## Math re-derivations

### A. GCRA: the herd, the fixed loop's invariants, the key (task angle a)

**Herd (why the blocker is real).** Fresh bucket, one shared limiter, M concurrent workers,
one origin, I = 50 ms, b = 5 ⇒ τ = 4I. Admissions 1–5 pass instantly (burst), each advancing
TAT by I; TAT is then t₀ = now + 5I. Worker 6 calls check at time t: reads the same
stationary TAT (the Err path does not insert, rate_limiter.rs:95-98), computes wait =
(TAT − τ) − t. Every worker that calls before the deadline computes wait =
(TAT − τ) − t_call — the *same absolute wake instant* (t_call + wait = TAT − τ). All M−b
sleepers wake together; `acquire()`'s Err arm grants each unconditionally (:116-118) — a
simultaneous burst of M−5 against a 1/I spacing policy, invisible to any mean-rate test
(mean aggregate ≈ 1/I) and maximally visible to inter-arrival timing, the fingerprint lane.
Note the raw-key insert still advances the TAT by I per herd member *sequentially under the
mutex* — the map state is not degenerate; the **admissions** are the burst. The test must
assert spacing, not mean (directive 10 row 1's upgrade is correct and load-bearing).

**Fixed-loop invariants** (the ported `acquire`, with the raw-key grant block deleted):

1. **I1 — no unconditional grants.** Every return from `acquire` is preceded by a
   `check(key)` Ok, and Ok is the *only* TAT-advancing path.
2. **I2 — TAT monotone, exactly I per admission.** new_TAT = max(old_TAT, now) + I ≥
   old_TAT + I; each admission under key k pushes the next waiter's deadline out by I.
3. **I3 — spacing.** Once the bucket is beyond burst, inter-admission gaps ≥ I − ε (ε =
   sleep/clock granularity); max simultaneous admissions ≤ b. At the herd's common wake
   instant, the first check-Ok advances TAT by I, so the next herd member's re-check errs by
   I and re-sleeps: the herd degenerates to serial admissions spaced I apart.
4. **I4 — no debt reset.** The sleeping worker inherits the *current* TAT on every re-check;
   the `unwrap_or(now)` raw-key insert (rate_limiter.rs:116-118) is deleted, so no fresh
   bucket, no discarded debt.
5. **I5 — bounded wait, not FIFO.** A waiter is admitted within ≤ M rounds worst case (each
   round admits at least the first mutex winner), so wait ≤ τ + M·I; ordering is
   scheduler-dependent, which is acceptable for politeness (the spacing assertion is the
   contract, not fairness). If jittered deadlines are ever needed for fairness, add them
   here — the reviser's own stress item 2 anticipates this.

**Key cost per request.** canonical_origin = `parsed_url.host_str()` (network.rs:307-309)
from the URL already parsed at :302 — O(1), no allocation beyond a lowercase. The
DNS-resolved target IP is **not** available on this path (reqwest resolves internally) and
is semantically the wrong component — sites throttle by the *client's* egress. Today egress
= the local interface, a constant (no proxy support in the Rust lane, grep: zero hits);
with topic 01's pool, egress = the proxy's IP from config — O(1), no I/O. So the
`(egress_ip, canonical_origin)` key costs O(1) per request and requires **no DNS work**;
the only real cost is the port-shape condition: canonicalize at composition, keep the
limiter key-opaque (a limiter-side `split(':')` collapses an IPv6 egress `"2001:db8::1"` to
`"2001"`, re-importing the bug through the new component).

### B. Cage invariant arithmetic + the admission check's cost (task angle b)

- **Ceiling:** 4,096 MiB cage (v8-internal.h:167); 120 × 26 MiB = **3,120 MiB** ✓;
  3,120/4,096 = **76.17% → 76.2%** ✓; headroom 976/4,096 = **23.83% → 23.8%** ✓. The 121st
  admission's envelope pushes Σ to 3,146 > 3,120 ⇒ refused with Σ named ✓ (trivially
  consistent).
- **The 26 MiB's provenance (task angle e, and the moat sentence's label error):** the only
  26 MiB in the corpus is `granted_bytes: 27262976` = exactly 26.0 MiB
  (27,262,976/1,048,576), which the benchmark's own text labels as **granted GC headroom
  after the near-heap callback fired** — "the near-heap callback FIRED on this real page and
  the ladder granted GC headroom" (bench-heavy-sites-v8-20261107.md:104-111). v1's
  decomposition put observed *committed* at 8–12 MiB heavy. The moat sentence's
  "Observed worst-case committed is 26 MiB/isolate" is therefore a **mislabel**: 26 is the
  granted allowance (an upper-bound proxy for committed), not an observed committed value.
  Direction: conservative — if even the allowance fits 120×, committed (~1,440 MiB at
  12 MiB/isolate) fits with 3× more room — so "120 fits" survives; the published sentence
  must say "granted allowance 26 MiB (committed ≤ granted)".
- **Admission check cost — O(1) or O(n)?** The design as written ("measured per admission
  and per soak tick as Σ `ActorHeapReport.total_heap_bytes`", directive 10 "sampled at every
  admission decision") is **O(n) per admission with blocking round trips**: n ≤ 120 live
  isolates × `get_heap_report()` (actor.rs:544-551), each queueable behind an in-flight
  eval bounded at 10 s (runtime.rs:793-800). Worst-case single-admission tail: n × 10 s =
  1,200 s; at 120 concurrent admissions: 120 × 120 = 14,400 round trips per wave — and each
  poll is itself a blocking call pinning a tokio worker (the exact hazard class directive 3
  removes). **Which is implementable without a global lock contention point:** a running
  *exact* Σ is not maintainable — V8 does not notify on heap growth (only the near-heap
  callback at pressure), so an exact counter needs no existing hook; and gating on Σ
  *envelopes* is arithmetically excluded (the reviser proved 120 × the 64 MiB GC floor =
  7,680 MiB > 4,096; envelope-budgeting refuses at N ≤ 51). The honest O(1) shape: **a
  cached Σ in an `AtomicU64`, refreshed by ONE background sampler task** (the sole writer;
  admissions load the atomic — no lock, no round trip), guarded by a tiny
  `Mutex<AdmissionState>` at session/runtime-creation frequency (create-rate, not
  hot-path — no contention at 120 concurrent admissions because each admission's critical
  section is nanoseconds). The staleness window (sampler period T) is exactly the reviser's
  disclosed storm residual: between samples each live isolate can legally grow toward its
  envelope, and the gate + monitor framing (not a hard runtime wall) already discloses it.
  This amends, not replaces, directive 2/10: same invariant, same field, one ledger
  indirection.

### C. P_nav, the CPU-s allowance, and the verdict bound (task angle c)

- **P_nav.** A active navigations, each demanding ρL CPU-s per page (ρ̂ = 0.4 assumed,
  unmeasured, disclosed). Worker demand on C cores: A·ρ̂ ≤ C ⇒ A ≤ C/ρ̂ = 8/0.4 = **20** ✓.
  Above 20, walls stretch (A·ρ̂L/C > L) — the CPU saturates. P_nav = 20 is the throughput
  knee, correctly parameterized and labeled.
- **3.0 CPU-s allowance at A = 120 (no gate).** Total CPU-s inside topic 07's B = 45 s
  window = C·B = 360; shared by A = 120 simultaneous navigations ⇒ **3.0 CPU-s each** ✓
  (45×8/120). The healthy corpus survives: max healthy wall 3.5 s ⇒ W ≤ ρ̂·3.5 = 1.4 CPU-s
  < 3.0 (completes, stretched ≈ A·W/C = 120×1.4/8 = 21 s ≤ 45 s). The dishonest-verdict
  population is W > 3.0 CPU-s: the watchdog-capped class (up to 10 CPU-s ⇒ wall ≈ 150 s ≫
  45 s) reports `budget_exhausted` **caused by congestion, not pathology** — the conflation
  the permit gate exists to prevent ✓.
- **Verdict bound agrees.** A_max_verdict = C·B/W_p99 = 45×8/10 = **36** at the per-eval
  watchdog cap W_p99 = 10 CPU-s ✓. **Both derivations agree at the margin:** P_nav = 20 ≤
  36 ✓, and at A = 20 the per-navigation allowance is C·B/A = 360/20 = 18 CPU-s > 10 ⇒ no
  admitted navigation can be congestion-verdicted even at the watchdog cap. The permit count
  sits at the tighter (throughput) bound, which is the honest choice; the disclosure rule
  ("above P_nav, budget verdicts conflate") is correctly specified.
- **The worker-model correction (this pass's main finding for angle c/f).** The reviser
  writes μ_block = W/(ρL) = 17.3 p/s, "numerically equal to v1's μ_cpu only because W
  defaults to ncpu." That is the *optimistic end* of the wrong variable: a worker blocked in
  `rx.recv()` is blocked for the **entire eval wall** — the actor's CPU *plus* every host
  call the eval makes (subresource fetches and their GCRA sleeps execute on the actor
  thread, runtime.rs:527-535), because the handle reply arrives only when the eval
  completes. So μ_block = W/(e·L) where e = eval-wall fraction of L, e ∈ [ρ̂, ~1]:
  e = 0.4 (CPU-only) ⇒ 17.3 p/s; e = 0.8 (fetch-heavy pages, the common real case) ⇒
  **8.6 p/s**. Consequences, worked at Z = 5 s, L = 1.1588: pre-wrapper knee
  N* = μ_block·(L+Z) = [53, 106] workers — the RL headline is **[53×, 106×] until the
  `spawn_blocking` wrapper lands**, 106× after (CPU-bound). And pre-wrapper, A_active = 20
  permits demand 20·e = 16 workers at e = 0.8 > W = 8 — the worker pool saturates *inside*
  the permit budget, with the starvation cliff (all workers blocked ⇒ timers, I/O
  dispatch, other sessions' locks all stall — "10 concurrent 10 s evals freeze all
  sessions," verified as mechanism, not metaphor). **So P_nav = 20 is only reachable as
  actual parallelism after the class-2 wrapper**; the number is unchanged (W = C = 8 on the
  spec box), the failure mode is what changes. This sharpens the reviser's stress item 3
  from "measure and see" to "the wrapper is load-bearing for e > ρ̂, i.e., for every page
  that fetches inside evals."

### D. Lease TTL vs the clamp, and the in-flight shape (task angle d)

- **The clamp claim is true:** `wait`'s timeout is `.clamp(0.0, 30.0)` (shell.rs:1538) — the
  max *wait-command* wall is 30 s.
- **But 30 s is not the max *command* wall.** A navigation command runs k evals at ≤ 10 s
  each (watchdog stacking: 12 evals ⇒ 120 s possible today), and once directive 7's crawl
  defaults land, up to m politeness seconds *inside* evals (m same-origin subresource
  requests at I = 1 s ⇒ m s of GCRA sleep on the actor thread, inside the command, inside
  the worker's blocked recv). Topic 07's B = 45 s will bound this; today it is unbounded
  for large m. The honest lease justification: TTL ≥ 2 × max-command-wall = 2 ×
  max(30, 45) = 90 s ⇒ **120 s satisfies it** (margin 1.33×), but the published derivation
  must cite max-command-wall (the clamp *and* the politeness-extended navigation), not the
  clamp alone — the clamp alone would license 60 s, which a 45 s-budget + drift navigation
  could press.
- **Per-command or per-session?** The design's lease is **per-session, renewed per command**
  (granted at create, renewed at command start). A command that runs 40 s under a 120 s
  lease: the renewal at its start leaves ≥ 80 s of cover — **safe** ✓. A reaper tick at
  lease-expiry with a command in flight: guarded **only if** the idle predicate's
  "no in-flight command" is an **independent signal**. As 05-revision literally writes it —
  "in-flight tracked by per-command lease renewal" — the in-flight marker *is* the lease,
  so a command exceeding TTL (watchdog stacking or politeness waits, both legal) loses its
  only marker at exactly the moment the reaper is allowed to act: lease-free (expired),
  attachments may be 0, "no in-flight" reads the same dead lease ⇒ **live-session
  reclaim**. The honest shape, derived: per-session lease (renewed at command *start*,
  covering the command's expected wall with the TTL margin) **plus** a per-session
  in-flight `AtomicUsize` (increment at dispatch, decrement at completion — independent of
  the lease clock) **plus** reclaim = epoch bump + fenced error to stale holders. Then: a
  >TTL command keeps in-flight = 1 ⇒ not reapable; the reclaim-vs-dispatch TOCTOU (reaper
  reads all three idle at t₀; a worker dispatches at t₀+ε) is closed by taking the idle
  decision and the dispatch's counter increment in the same `inner.lock()` critical section
  (the reviser already puts the lease map there for the attach race) — and anything that
  still slips through hits the epoch fence: a fenced "session reclaimed" error, never
  silent corruption. Residual disclosed: a command that raced the reap loses its session
  and reports the fenced error — a liveness wart, not a correctness break.

### E. The moat sentence's numbers, each re-derived (task angle e)

- **Σ committed ≤ 3,120 MiB = 120 × 26 MiB** ✓ — with the 26 MiB label corrected to
  *granted allowance* (Math §B); committed ≤ granted, so the invariant is conservative.
- **23.8% headroom** = 976/4,096 ✓; 76.2% = 3,120/4,096 ✓.
- **Σ RSS ≤ 7.5 GiB:** = 8 GiB host − 512 MiB OS/agent reserve = 7,680 MiB (v1's U).
  Re-derived against the anchors: P ∈ [12, 16] MiB (16 MB search-task peak RSS,
  bench-rust-20261105.md:15; 31 MB cold read :11), M_heavy 14–18 MiB ⇒ 120 sessions ≈
  1.7–2.2 GiB process RSS — 3.4–4.4× under the invariant, which binds only at per-session
  RSS ≈ 7,680/120 = 64 MiB. Two honesty notes the sentence must carry: (i) **RSS is only
  measurable process-wide** — no per-session RSS attribution exists in the code, so as an
  "enforced invariant" it is a soak assertion, not an admission gate (the cage invariant
  IS per-isolate attributable via `get_heap_report`; the RSS one is not); (ii) the RSS
  invariant can bind **before** the cage for arena-heavy pages — the gauntlet drove a
  100 MB spilled Parena per isolate (v1-verified A3), and 120 × 100 MB = 12 GiB RSS with
  *small* JS heaps — so Σ RSS ≤ 7.5 GiB is genuinely load-bearing for parena-heavy
  workloads, exactly where it is least enforceable per-admission. Publish it as the
  process-level monitor it is.
- **"~1.5M episodes/day"** = 17.3 ep/s × 86,400 = 1.495M ✓ (linear-in-time, honest).
- **"Thousands of parallel episodes" undeliverable:** 3,000 light isolates × ~8 MiB = 23.4
  GiB > 8 GiB before any cage discussion ✓ (multi-cage raises the heap ceiling, not RAM).
- **The corpus, recounted by hand a second time** (bench-heavy-sites-v8-20261107.md:29-62):
  n = 24 successes (3 bot walls + cnn 221 s excluded), Σ = 27.81 s, **mean 1.1588 s,
  median 1.0 s, sample SD 0.956 s** — matching the reviser's recount exactly (v1's
  0.836 s mean is dead and stays dead).

### F. Python ceiling and the Rust lane's corrected concurrency story (task angle f)

**Python (~1-core, code-proven).** GIL held across native evals (py lib.rs:87-89, zero
`allow_threads`); event loop blocked by inline engine calls (only offload: stdin readline,
shell.py:1831). Parallel Python = asyncio I/O-wait overlap only; compute serializes
process-wide; ceiling ≈ 1 core (μ ≈ 1.4–2 p/s parameterized, the structural part proven).
P2's lock is per-shell (per-session) — not a cross-session blocker in Python either. The
reviser's story is verified as written.

**Rust lane — the actual eval-parallelism ceiling, derived.**
- Compute server: the actor *threads* (one per live runtime, up to N sessions × tabs),
  served by C cores — unbounded by tokio, exactly the architecture's point.
- Dispatch server: every handle call from async context = a worker blocked in `rx.recv()`
  for the command's **full wall** (eval CPU + in-eval host calls: fetches and their GCRA
  sleeps run on the actor thread, runtime.rs:527-535). W = ncpu (dosh.rs:98, no override).
- **Pre-wrapper ceiling:** in-flight handle calls ≤ W; aggregate μ_block = W/(e·L), e ∈ [ρ̂,
  ~1] ⇒ 8.6–17.3 p/s at W = 8; P_nav = 20 permits can be *admitted* but only ≤ W/e of them
  run concurrently; at e > 0.4 the worker pool saturates inside the permit budget and the
  failure mode is the starvation cliff (liveness, process-wide), not graceful stretching.
  The `block_in_place` sites do NOT raise this ceiling: they exist for the *inverse* nesting
  (async-inside-sync on the actor thread, and sync-shell-arms driving async futures from
  workers, step.rs:126-137) — they never wrap a handle `rx.recv()`.
- **Post-wrapper ceiling (`spawn_blocking`/async handle variants, class 2):** handle calls
  on the blocking pool (default max 512 threads), workers freed; in-flight evals bounded by
  P_nav = 20 permits; the CPU (C/ρ̂ = 20) becomes the binding server as designed; graceful
  queueing replaces starvation. So the corrected published statement is: **the Rust lane's
  eval-parallelism ceiling is W/e today (≈ 8–13 concurrent in-flight evals on the spec box
  for real pages) and P_nav = 20 after the class-2 wrapper** — the wrapper is on the
  critical path to the design's own number, which is where the reviser's sequencing
  (class 2, before the soak) already puts it. The block_in_place correction to critic B
  stands (three sites verified), and critic B's substantive finding stands (the actor
  `rx.recv()`s pin workers) — both halves of the reviser's directive-3 citation check
  out.

## Counterexamples & edge cases

1. **The moat sentence's mislabel (published-claims layer).** "Observed worst-case
   committed is 26 MiB/isolate" — the benchmark's own text (bench:104-111) says
   `granted_bytes: 27262976` is the ladder-*granted* GC headroom after the near-heap
   callback fired, not committed (observed committed ≈ 8–12 MiB heavy per v1's
   decomposition). Conservative direction, so "120 fits" survives — but the sentence that
   the whole honesty layer exists to make trustworthy publishes a wrong quantity name.
   Fix: "granted allowance 26 MiB (committed ≤ granted)".
2. **The gate's unit mismatch (isolate ≠ session).** The invariant sums per-isolate
   `total_heap_bytes`, but runtimes are minted per *tab* (session.rs:298-313), and the
   specified gate refuses the 121st *session*. Counterexample: 120 one-tab sessions
   admitted at Σ ≤ 3,120 MiB; each then opens 2 more tabs (perfectly legal — the
   sequential-tabs contract is about execution order, not runtime count) ⇒ 360 isolates ⇒
   cage pressure the session-level gate never measured. The gate must live at the isolate
   spawn site (the single `DoshActor::spawn` call, runtime.rs:785, with the ledger
   accounting at runtime create/drop), or the one-active-tab-runtime contract must be
   published as part of the invariant sentence.
3. **Admission TOCTOU at concurrent creates.** 120 concurrent `create()` calls each read
   cached Σ ≤ 3,120 and each pass ⇒ up to 240 isolates. The O(1) ledger must be checked
   under a serialization point (create-rate mutex or CAS on the isolate counter) —
   trivial cost, but as specified ("sampled at every admission decision") the
   check-then-spawn is a replay of the registry's own attach race, in the feature whose
   job is to kill that class.
4. **Poll-per-admission is its own starvation hazard.** n live isolates × blocking
   `get_heap_report()` (queueable behind 10 s evals) per admission; at 120 concurrent
   admissions, 14,400 round trips per wave, each poll pinning a worker — the admission
   mechanism would import the exact disease the permits exist to cure. The background
   sampler + atomic cache (Math §B) is not an optimization, it is the only shape that
   does not violate directive 3.
5. **μ_block attribution: the eval wall, not the eval CPU.** The worker blocked in
   `rx.recv()` waits out the actor's host calls too (fetches + GCRA sleeps on the actor
   thread — the one-off current-thread runtime at runtime.rs:530-532 runs them there), so
   e ≥ ρ̂ and the pre-wrapper knee at Z = 5 s is [53, 106], not 106. Any design doc that
   publishes "17.3 p/s eval-phase server" without the e-fraction parameter publishes the
   CPU-only end as if it were the real page behavior.
6. **The lease as its own in-flight marker.** As written, "in-flight tracked by per-command
   lease renewal" means a command exceeding TTL (12 × 10 s watchdog evals, or 125 politeness
   seconds at 1 req/s) is invisible to the reaper at exactly the wrong moment ⇒ live-session
   reclaim; the epoch fence converts it to a fenced error (no corruption — the fence
   covers the mutation window, in-flight evals on cloned handles finish first), but the
   honest shape is the independent in-flight counter (Math §D). Also: the TTL's published
   justification must cite max-command-wall (clamp 30 s **or** politeness-extended
   navigation ≈ B = 45 s), not the clamp alone.
7. **IPv6 re-enters through the egress component.** The tuple key under any limiter-side
   `split(':')` canonicalizer collapses every IPv6 egress IP into one bucket
   (`"2001:db8::1|example.com"` → `"2001"`), silently re-importing the bug directive 1
   fixes, one component over. Canonicalization must live at the composition site; the
   limiter takes opaque keys (also kills the future `reserve` divergence directive 16
   deletes).
8. **The RSS invariant is not an admission gate.** No per-session RSS attribution exists;
   Σ RSS ≤ 7.5 GiB is enforceable only as a process-level soak assertion — and it binds
   *before* the cage for arena-heavy pages (120 × 100 MB spilled Parens = 12 GiB RSS with
   small heaps). Publish it as a monitor with that role stated; do not present two
   "enforced invariants" when one is a gate and one is a watch.
9. **Reclaim-vs-dispatch race (must be tested, not argued).** Reaper reads idle at t₀;
   worker dispatches at t₀+ε; reclaim at t₀+2ε. The `inner.lock()` critical section closes
   it if the in-flight counter increments there; the epoch fence is the backstop. Directive
   10's test matrix should include this interleaving explicitly (it currently includes the
   attach race but not the dispatch side of the reclaim race).
10. **Per-fetch one-off runtime on the actor thread (perf, new).** With no tokio context on
    the std actor thread, `Handle::try_current()` fails and the host_fetch bridge builds a
    fresh current-thread runtime **per fetch** (runtime.rs:530-532) — runtime + I/O driver
    construction on every in-eval fetch, on the critical path of every subresource. Not a
    correctness bug; a real per-fetch cost the soak's CPU columns will attribute to "eval"
    and confuse the ρ̂ measurement with. Worth a seam-level `Handle` capture at actor spawn.

## Discovery

1. **The host-call bridge's dual-environment fallback is a per-fetch runtime factory on the
   actor path.** runtime.rs:527-535: `Handle::try_current()` → `block_in_place` when a
   runtime context exists, else `Builder::new_current_thread().enable_all().build()` +
   `block_on` — and the actor is a plain `std::thread` (actor.rs:676-681) with no inherited
   context, so every actor-side host_fetch takes the fallback. Consequences: (i) a
   per-fetch runtime build on the page critical path; (ii) it proves mechanically that
   GCRA sleeps and fetch waits run *inside* the eval wall (directive 9's budget-pause rule
   is mandatory, and the e-fraction correction in Math §C/F is real, not speculative).
2. **The actor module doc still claims "bounded MPSC channels" (actor.rs:7-8) while the
   mailbox is `std::sync::mpsc::channel()` — unbounded (actor.rs:650).** Fresh
   confirmation of the reviser's graveyard entry; the doc comment should die with
   directive 16's cleanup.
3. **The three `block_in_place` sites are verified (runtime.rs:529, :719, step.rs:137) —
   critic B's absolute grep was wrong, its finding right.** The sites wrap the *inverse*
   nesting (async host calls inside sync eval contexts); none offloads a handle
   `rx.recv()`. The corrected Rust concurrency story is in Math §F: pre-wrapper ceiling
   W/e, post-wrapper ceiling P_nav.
4. **The moat sentence's 26 MiB is the granted allowance, not observed committed**
   (bench-heavy-sites-v8-20261107.md:104-111 verbatim) — a label error in the exact
   sentence the honesty layer publishes; conservative direction; fix before final.md.
5. **The cage gate's unit is the isolate, the specified admission's unit is the session,
   and runtimes are per-tab** (session.rs:298-313; single spawn site runtime.rs:785) — the
   gate belongs at runtime creation, or the one-active-tab contract belongs in the moat
   sentence. Found while re-deriving Math §B; not flagged by any critic or the reviser.
6. **mcp.rs has twelve per-slot lock sites** (:259, :302, :318, :332, :338, :346, :356,
   :371, :378, :385, :392, :399) — more than the reviser's list; strengthens (does not
   change) the "registry sessions parallel today" claim.
7. **The bench corpus recount matches the reviser exactly** (n=24, Σ=27.81 s, mean
   1.1588 s, median 1.0 s, SD 0.956 s — recomputed independently from
   bench-heavy-sites-v8-20261107.md:29-62). The v2 knee numbers inherit a verified input.
8. **No proxy support exists anywhere in the Rust fetch stack** (grep of network.rs /
   fetch.rs: zero) — so the `(egress_ip, origin)` key's egress component is a constant
   today, the key costs O(1) per request with no DNS work, and topic 01's pool is the only
   future writer of that component. The reviser's "degenerate to per-origin, free
   generalization" is confirmed rather than assumed.

## Verification trail

All checks this pass, file:line, read in 30–120-line windows (no >100 KB file read linearly):

1. `dosh-browser-core/src/rate_limiter.rs` — full file (215 lines): Arc-clone :13-17; ONE
   global interval :20/:22; dual TAT maps :25/:27; τ :40-41; `reserve` canonicalizes :61;
   `check` canonicalizes :83, Err-without-insert :95-98, Ok insert :101; `acquire` :107-123
   (Ok return :110, single sleep :112, false comment :113, RAW-key get + `unwrap_or(now)`
   :116, raw-key insert :117-118, unconditional return :119); `sweep_ms` :139-144; tests
   :171-196 (`test_acquire_sleeps_and_proceeds` passes under the buggy code — the sleep
   alone satisfies it).
2. `webresearch/engine/rate_limiter.py` — full file (79 lines): correct loop :67-78; `check`
   raw-keyed :51-64 (safe only because the caller lowercases, network.py:87); dead
   `reserve` canonicalizes :36.
3. `dosh-browser-core/src/network.rs` — :57-62 defaults (I=50/b=5, `enable_robots: false`);
   :158/:180-183 fresh per-engine `RateLimiter`; :302 `Url::parse`, :307-309 `host_str()`,
   :358-361 GCRA gate (sole acquire call site — repo grep); proxy grep: zero.
4. `dosh-browser-core/src/registry.rs` — :65-72 create (no lease); :74-84 get (releases
   inner); :88-127 attach (exclusive check :116 outside the lock, `fetch_add` :122,
   unknown-id attach creates :96-101); :127-135 detach (load-then-`fetch_sub` :128-133 —
   underflow wrap verified as mechanism).
5. `dosh-browser-core/src/session.rs` — :243 per-session `NetworkEngine::default()`;
   :296-313 `get_or_create_runtime` per-tab spawn path; :1437-1474 `Session::fork`
   (fork_parena :1445, network.clone :1448, load_document :1472, mark_runtime_loaded :1473).
6. `dosh-browser-core/src/runtime.rs` — :505-535 host_fetch bridge (`block_in_place` :529,
   one-off current-thread runtime :530-532); :710-725 `run_async_host_call_inner`
   (`block_in_place` :719); :785 `DoshActor::spawn(seam, 128 MiB)`; :793-800
   `WR_NAV_TIMEOUT_MS` default 10_000.
7. `dosh-browser-core/src/step.rs` — :126-150 `drive_async` (`block_in_place` :137 on a
   multi-thread worker; scoped helper thread otherwise).
8. `doshgentv8/core/src/actor.rs` — :7-8 doc "bounded MPSC" (drift); :22-36 `ActorHeapReport`
   (`total_heap_bytes` :24); :78 `SetTimeLimit` (no memory command — enum read :41-130 in
   v1/reviser, grep re-confirmed); :221-232 blocking eval handle; :230…:437 twenty
   `rx.recv()` handle sites; :544-551 blocking `get_heap_report`; :647-681 spawn (std
   thread, unbounded `channel()` :650, `init_rx.recv()` boot-block :676-679).
9. `doshgentv8/core/src/lib.rs` — :195-202 `pressure_hard_limit = limit + max(64 MiB,
   limit/2)` (verbatim); :1866-1869 `used_heap_size` = used + external; :1871-1874
   `total_heap_size` = committed; :1889-1907 shrink pass (20% live, 2-streak).
10. `dosh-browser-core/src/shell.rs` — :1531-1572 wait arm (clamp :1538, per-poll html clone
    + extract_actions(500) + blocking eval + serialize :1541-1567, 25 ms sleep :1569).
11. `dosh-browser-core/src/server.rs` — :26-33 AppState; :41-48 default `Session::new`
    (private limiter — the +1-engine exception is real); :121 `dispatch::invoke(state.
    session.clone())`; :126 process-wide default-session lock. `dosh.rs:98` `#[tokio::main]`;
    `worker_threads` grep: zero. `mcp.rs` per-slot locks :259,302,318,332,338,346,356,371,
    378,385,392,399.
12. `doshgentv8/py/src/lib.rs` — :87-89 inline `eval_raw` under `Python<'_>`;
    `allow_threads` grep in py/src: zero. `webresearch/shell.py:1831` the only `to_thread`.
13. `webresearch/network.py` — :51 `enable_robots: False`; :64 limiter ctor; :87 lowercase
    port-free hostname; :175 fetch-path acquire; :300 `DEFAULT_NETWORK_ENGINE` singleton.
    `webresearch/loom.py:286-296` `evict_expired` checks `attached_clients == 0` (the good
    sibling; the pressured `_evict_lru_locked` defect was verified in v1 and the reviser).
14. v8 152.2.0 crate on disk — `v8/include/v8-isolate.h:200-215` (default-group + 4 GB
    group cap comment, verbatim); `v8/include/v8-internal.h:165-169`
    (`kPtrComprCageReservationSize = 1<<32`).
15. Benchmarks — `bench-heavy-sites-v8-20261107.md:29-62` (24-row recount: Σ=27.81 s,
    mean 1.1588, median 1.0, SD 0.956), `:104-111` (`granted_bytes: 27262976` = 26.0 MiB,
    "the ladder granted GC headroom"); `bench-rust-20261105.md:11,15` (31 MB read / 16 MB
    search peak RSS).
16. Greps: `block_in_place` (exactly three sites, verified); `acquire(` in network.rs (sole
    :361); `crawl_delay` outside robots.rs (zero); `proxy` in the Rust fetch stack (zero);
    `rx.recv()` count in actor.rs (39 file-wide; 20 in the handle block); `allow_threads`
    (zero); `to_thread|run_in_executor` in webresearch (only shell.py:1831).

**Honesty notes on this pass.** The IPv6 `host_str()` bracket serialization, the WHATWG
lowercasing, and the port-stripping are derived from spec behavior + the code path, not a
runtime probe (no build was run — same caveat the reviser carries). ρ̂ = 0.4 and the new
e-fraction parameter are both unmeasured; every μ_block/knee number here is parameterized
and labeled. tokio `block_in_place` semantics on non-worker threads were not exercised —
the derivation relies only on what the code visibly does (`Handle::try_current()` gating,
which is on disk). The 16/120-session soak, the canary, the permits, and the parallel verb
still do not exist; this pass verifies mechanisms, arithmetic, and the v2 claims' own
consistency, not end-to-end behavior. All four of my corrections are to claims the reviser
*added* this round; every v1 correction the reviser issued was re-verified and held.
