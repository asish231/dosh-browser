# final.md — 09-parallel-tab-execution: the parallel session pool (ACCEPTED)

**Verdict:** ACCEPT at round 3 (10-scores-v3: E9 F9 I9 N9.5 R9, avg 9.1). Scope: turn the single-session browser into a bounded, honest cross-session fleet — ≤120 concurrent isolates on an 8 GiB host under one shared 4 GiB pointer-compression cage — with admission, permits, politeness, reaping, and verdicts that never lie. Design source: the complete chain (04-scores → 05-revision → 06-research-v2 → 07-critics-v2 → 08-scores-v2 → 09-revision-final); every load-bearing code fact re-verified by the round-3 scorer against the working tree. No engine changes; every mechanism lands on a verified seam. Honesty rules throughout: no fake success, every wait bounded or verdict-shaped, every approximation labeled with its replacement path.

**Architecture verdicts (unchanged across three rounds):** registry-based cross-session pool (SessionPool-as-donor REJECTED — unfenced evict-shutdown, poison-pancing mutexes, per-session scope that cannot express a process-wide invariant); intra-session tab sharding DEFERRED (registry sessions are already parallel via per-slot `Arc<tokio::Mutex<Session>>`); IsolateGroup/multi-cage DECIDED NEGATIVE for this horizon; fork-based RL episode pool gated on topic 04 (v1 delivers mode 8's substrate only); Python lane = orchestration only.

---

## 1. The pool architecture (on the registry)

Sessions live in the session registry (per-session locks, CRUD, attach counters — `registry.rs`); the stateless REST path holds the only process-wide default-session lock (`server.rs:126`) and is not the pool's lane. The pool is four process-wide mechanisms composed over it:

1. **The admission ledger** (§2) — the cage invariant, enforced at the single isolate-spawn site.
2. **P_nav navigation permits** (§3) — the CPU knee and the liveness contract.
3. **The politeness stack** (§7-8) — shared-GCRA per origin, mode-gated defaults, the persona rule.
4. **The reaper** (§5) — lease-fenced idle reclamation with the in-flight guard.

The `parallel`/batch verb fans jobs out over registry slots; per-job results carry the job's own verdict (P9 batch honesty — a 120-job batch with injected unreachable targets reports exactly the injected failures, no phantom successes), the job's `throttle_wait_ms` meter, and its permit `queue_ms` or `nav_permit_exhausted` verdict. Pre-wrapper, the verb's fan-out is capped at W/e ≈ 8-13 concurrent in-flight evals (the blocking-recv census, §4); the cap lifts when the wrapper lands.

## 2. The admission gate: reserve-at-admit, two writers, one cage invariant

**The invariant:** Σ committed V8 heap over live isolates ≤ **H_pool = 3,120 MiB** (76.2% of the single shared 4 GiB pointer-compression cage). The cage caps *committed* heap (`total_heap_bytes`, per-isolate attributable via the all-pub report chain `get_heap_report` actor.rs:545-551 → `Runtime.engine` runtime.rs:741 → `Session.runtimes` session.rs:206); RSS is NOT attributable per-session and is a process-level watch only (§6).

**The ledger (the round-3 shape — the sampler-only-writer v2 was vacuous under create-waves):**

```
AdmissionLedger = Mutex<{ sampled_Σ: u64, reserved: Map<runtime_id, u64> }>
```

- **Reserve-at-admit** at the single production spawn site (`runtime.rs:785` `DoshActor::spawn` — verified the one non-test call site; all runtime mints flow through it via `get_or_create_runtime` and `Session::fork`). Admit iff `sampled_Σ + Σ reserved + grant_new ≤ H_pool`, then insert the reservation **in the same critical section** — the check-then-spawn runs under the create-rate mutex, a serialization point over a value that mutates at admission. `grant_new = 26 MiB` (the ladder-**granted** allowance, `committed ≤ granted`; the bench's `granted_bytes: 27262976` = exactly 26.0 MiB). Envelope-strict reservations are rejected with the arithmetic shown (⌊3,120/80⌋ = 39 at cap 16; ⌊3,120/96⌋ = 32 at cap 32 — envelope strictness kills the 120 design point); the design publishes granted-reservations + the disclosed growth residual.
- **Retire-on-sample:** one background writer task with 8-16 concurrent pollers drives the sampler; each poller `try_lock`s a slot's session mutex and **skips busy sessions** (an executing isolate's last report is stale-safe — V8 does not commit heap without execution). The sweep replaces each isolate's reservation with its actual `total_heap_bytes` (the sequential worst case is 120 × 10 s = 1,200 s — the exact cost shape that killed poll-per-admission; concurrent polling bounds the sweep at ~150 s worst / seconds typical). Over-reservation causes only false refusals — the safe direction — retired at sample time. Effective staleness = T + sweep; that is the number the disclosure carries.
- **Rollback:** a failed spawn retires its reservation, or false refusals leak monotonically.
- **The synchronous re-sample is dead** (not a branch): it re-imports the 1,200 s cost shape through the wave head and never touches the growth residual.
- **Why the gate location is robust:** the gate's unit is the process-wide ledger of live isolates — it counts isolates where they are born. Today the code has no tab-open path at all (sessions are born with one tab, `session.rs:242/:247`; zero production `tabs.push` sites; `window.open` is `__WR_POPUPS` telemetry only, minidom.js:9565-9570) — the 360-isolate counterexample is latent, not live — and the spawn-site gate closes the latent hazard by construction whenever popup-following lands. `__WR_POPUPS` is an unbounded per-context vec; it gets the same sweep/cap treatment as the deleted postMessage harvest in the same diff.
- **The spawn-cap change, itemized as a change:** today's spawn cap is 128 MiB (`128 * 1024 * 1024` at runtime.rs:785 ⇒ ladder envelope 192 MiB); the design's 16-32 MiB caps are a deliberate change, priced in the effort sum.
- **Residual, disclosed:** between samples each live isolate can legally grow toward its ladder envelope (`limit + max(64 MiB, limit/2)`, lib.rs — 80-96 MiB at caps 16-32), so the growth residual is 120 × 54 = 6,480 MiB ≈ 6.6× the 976 MiB headroom. It is backstopped by the honest per-isolate OOM path, never by headroom: a synchronized GC storm at N=120 can exhaust the cage, and jobs MUST see an honest per-isolate OOM naming cage exhaustion — the near-heap callback that does not raise the limit is a process-fatal SIGTRAP (lib.rs:358-366, verbatim), not our honest error, which is exactly why the gate refuses at admission instead of riding V8's cliff.

## 3. P_nav permits and the liveness contract

**The count:** P_nav = ⌊C/ρ̂⌋ = **20** active-navigation permits at C=8 cores, ρ̂=0.4 (unmeasured, disclosed; re-derives at the measured value). The verdict bound agrees: A_max = C·B/W_p99 = 360/10 = 36 ≥ 20, and at A=20 the per-nav allowance is 18 CPU-s > the 10 CPU-s watchdog cap ⇒ no admitted navigation can be congestion-verdicted. Above P_nav, budget verdicts conflate congestion with pathology — disclosed in `caps`.

**The verdict shape (mirrors 07's refused-mint rule 5; a silent queue is 07's hang-disease in 09's own gate):** permits are acquired BEFORE the budget mints, so the queue is the one unbounded wait in the composed system — and it gets a full contract:

- **Bounded queue wait** Q_max = 45 s (one full B; knob `WR_NAV_PERMIT_QUEUE_MS`); on expiry the command returns `Ok` with `nav_verdict: nav_permit_exhausted { retry_after_ms, queue_depth, active_permits, knob: "WR_NAV_PERMITS" }` and a view line.
- **Bounded queue depth** 4×P_nav = 80 (knob `WR_NAV_PERMIT_QUEUE_MAX`); beyond it, an immediate `nav_permit_exhausted` — no unbounded queue growth, ever.
- **`retry_after_ms`** = queue position × (EWMA of recently admitted nav walls)/P_nav; fallback B/20 ≈ 2.25 s per position when no EWMA exists, disclosed as an estimate. An MCP loop can distinguish wait vs escalate.
- **Tier composition:** both of 07's mint tiers consume permits (the permit sits at the mint seam); the queue is pre-mint, so "queued burns zero budget" composes cleanly with 07's mint-at-entry. The induced tier's 10 s navs are short holders; the freeze lane is exempt by construction (§3c).
- **Per-job surfacing:** results carry `queue_ms` (waited) or the verdict; `caps` carries P_nav, live queue depth, and the conflation disclosure; the oversubscription test asserts 120-job fan-out ⇒ ≤20 active, honest `retry_after_ms` on queued/refused jobs, **zero congestion-caused `budget_exhausted`**.

**The release contract — three arms, exhaustive by construction (the round-3 BLOCKER fix):**

- **(a) RAII Drop guards.** `acquire()` returns `NavPermitGuard { pool: Arc<PermitPool>, generation: u64 }`; `Drop` releases iff the generation matches (idempotent, force-release-safe). Every exit is covered by construction — normal return, `Err`, watchdog kill (the eval completes with a termination error), panic/unwind, task abort. The pre-fix contract ("released at completion or budget_exhausted") missed all of these; it is struck.
- **(b) Freeze entry/release-on-park.** Under topic 12's handshake freeze, a nav parks mid-flight: parked time charges zero budget (07's pause rule) — so the permit is released at park (one Drop call; idempotent by generation), the nav ledger is parked and survives the freeze, and at resume the nav **re-acquires through the bounded permit queue** before any further admission. The rule is symmetric across the seam: parked time charges zero budget (07) and holds zero permits (09) — permit-hold tracks active, chargeable work only. The handshake lane is thereby exempted from the permit gate by construction.
- **(c) Forced-reclaim tier.** The in-flight watchdog (§5) fires at 2× the command's declared wall bound; reclaim = epoch bump + fenced honest error to the stuck command ("session force-reclaimed: command exceeded 2× declared bound with in-flight marker held") + generation-bumped force-release of the held permit and marker (the stuck guard's eventual Drop is a no-op by generation). The stuck *thread* itself is unwound only by the transport deadline (07's M5); until it lands, the tier keeps the pool's accounting honest and the interim cost is disclosed (a stalled fetch occupies one blocking-pool thread — default 512 — until the deadline exists).

**Seam timeouts (adopted verbatim from 07's final.md §12 — owner: 07, sequenced at its M5):** one transport-layer per-request deadline at the NetworkEngine/fetch seam — client-level 30 s-class default, per-request override plumbing (T_doc, h-tiers, frame-doc `min(T_doc, R)`, 11's image lane), honest per-phase timeout error types (`doc_fetch_timeout`, `frame_doc_timeout`, `subresource_timeout`), the deadline capping the whole pipeline (robots, GCRA, singleflight waits included — excluding politeness would re-open the hang through the politeness door). 09's generalization: **every `host_fetch` dispatch arm** is covered by construction (img, XHR, `host_load_module`, ws, beacons) — no future arm can dodge the seam. Without this, the watchdog's only weapon (`terminate_execution()`, watchdog.rs:150-151) does nothing while the actor thread is blocked in the per-fetch `block_on` (runtime.rs:529-535) — the fetch has no deadline (network.rs:160-163) and the reply `rx.recv()` has none (actor.rs), so twenty adversarial accept-and-stall sockets would leak all 20 permits permanently. Dependency edge: 07's M5 before 09's permits ship, or the permits ship with arm (c) and the interim cost disclosed.

**The fleet-scale bait defense (cross-topic, owner named):** 07's per-session cooldown duty at C=600 s is 144.9/(144.9+600) = 19.45%; at N=120 same-origin-baited sessions that is 23.4 permits = 117% of P_nav — the pool oversubscribes before any honest navigation, and the terminal path alone burns 120×3×48.3 = 17,388 permit-s ≈ 14.5 minutes of fully-consumed pool. Pool survival requires per-session duty ≤ 1/6 ⇒ **C ≥ 724.5 s at fleet scale** — 07's C=600 is ~20% short at N=120. Resolution: the derivation is handed to **07 (owner of C)** as a parent-level addendum; 09 ships the pool-side guard regardless — a per-session permit-seconds budget (a permit-seconds GCRA: no session consumes more than P_nav/N of permit-seconds per window), so the pool is safe even at C=600 and the bait class cannot crowd out honest navigations.

## 4. The blocking-recv wrapper (the class-2 head)

The census, verified: **40 caller-facing `.recv()` sites** in actor.rs — 39 handle methods (:230 `eval` … :634 `sync_parena`, including `get_heap_report` :551, `get_heap_stats` :541, `dispatch_command`/`dispatch_owned` :521/:531, the parena family :581-:634, `poll_telemetry_ring` :571) plus the `init_rx.recv()` spawn boot-block (:674) — zero `recv_timeout`; the mailbox is one unbounded FIFO, so even an instant `GetHeapReport` queues behind a 10 s eval. `SetTimeLimit` bounds the actor-side eval wall, not the caller's wait; no timeout knob substitutes (it pins the worker for the timeout duration). Pre-wrapper, in-flight handle calls are bounded by W = ncpu workers and a worker is blocked for the eval's **full wall** (CPU + in-eval host calls: fetches and their GCRA sleeps run on the actor thread, runtime.rs:529-535) — "10 concurrent 10 s evals freeze all sessions" is mechanism, not metaphor, and P_nav = 20 is only reachable as parallelism after this wrapper.

**The shape:** `Handle::try_current()` → `block_in_place(|| rx.recv())` on tokio workers, plain `recv` elsewhere (actor threads, the sampler's std thread) — exactly the three verified in-repo `block_in_place` sites' pattern. ~40 mechanical one-line swaps + a ~10-line helper ≈ 50-120 lines. **All 40, no defensible subset** — a partial wrap keeps the freeze on precisely the design's own paths (an unwrapped sampler `get_heap_report` is a blocking call on a tokio worker). The protocol change (oneshot reply channels) is named and rejected for v1 (it moves the blast radius into every sync caller); it is the path only if a priority mailbox is ever needed. Post-wrapper, in-flight evals are bounded by P_nav, workers are freed, and the CPU becomes the binding server as designed. **Sequence: the wrapper lands at the head of class 2, before the verb's first uncapped fan-out.**

## 5. The reaper: lease + in-flight guard + watchdog

- **Idle definition:** reapable iff lease-free AND `attachments == 0` AND no in-flight command. TTL idle > **1800 s** default (parity with both siblings); scan cadence 60 s, O(N). The lease is granted **at create** (closing the create→attach window where a pool supervisor's create-storm meets an idle-predicate reaper).
- **Per-command-class lease renewal (the round-3 fix — a flat 120 s license double-grant stalls):** renewal at command start carries the command's *resolved* bound — `wait` 2×min(30, arg) = 60 s (clamp at shell.rs:1538); `goto` 2×48.3 ≈ 100 s post-07 (pre-07: unbounded in k, disclosed — the in-flight counter is the live-command guard); the **video class 2× its resolved timeout** (default `video.rs:37` `DEFAULT_TIMEOUT: u64 = 600` ⇒ renewal at **1,200 s** — the crate's longest *reachable* command wall, wired at the shell `video` arm; the 180 s `video_transcript` bound is the same class with zero production callers today); the global 120 s survives only as the default for commands with no declared bound.
- **The in-flight guard is RAII, not the lease:** `InFlightGuard { counter: Arc<AtomicUsize>, generation: u64 }`, Drop decrement generation-gated and idempotent, covering all five exits — normal completion, watchdog kill, panic/unwind (not poison-sensitive — the P3 poison class can no longer leak the marker), fenced-error (the guard holds an `Arc`, so the decrement survives slot removal), and stuck-via-watchdog. The increment is inside the registry's `inner.lock()` critical section — the idle decision and the dispatch's increment cannot interleave. Without this, a leaked marker ≥ 1 ANDs the idle predicate false forever: the reaper-born-dead state, identical to the detach-underflow wrap (registry.rs:126-134, non-atomic check-then-decrement).
- **The in-flight watchdog** presumes crash at 2× the command's declared bound (global backstop 2×600 = 1,200 s — it must exceed every legitimate wall; a 360 s watchdog would falsely reclaim a live 600 s video download); reclaim = epoch bump + fenced error (§3c). A crashed marker made sessions immortal in the v2; the watchdog converts "never reaped" into "reaped at 2× bound with a fenced error," never silent.
- **Eviction semantics:** reclaim = epoch bump + honest fenced error to stale holders (the `act` fence pattern); slot drop → `runtimes` drop → actor handles drop → actor thread exits at next mailbox recv. **No S15 import:** every eviction path (idle, TTL, any future overflow) checks the lease — loom's cap-pressure path evicts without an attached-clients check and is the audited defect class. The reaper snapshots slot Arcs and releases the registry map lock before probing actors (`get_heap_report` is a blocking round-trip). Checkpoint-on-evict deferred and stated.

## 6. The moat contract (the published sentence)

> "Up to **120 concurrent sessions on an 8 GiB host**, where 120 is the design point, not a promise: a process-wide admission gate at the single isolate-spawn site (`runtime.rs:785`) refuses the first runtime whose admission pushes Σ committed V8 heap past **3,120 MiB** (76.2% of the single shared 4 GiB pointer-compression cage, 23.8% headroom) with the live Σ named — granted-reserve 26 MiB at admission (the ladder-**granted** allowance, `committed ≤ granted`; retired on sample against actual `total_heap_bytes`). The firing point is workload-dependent: the **~33rd** admission under full ladder-envelope growth (96 MiB envelope at a 32 MiB cap), the **121st** at the 26 MiB granted-allowance proxy, at/beyond the **~261st** at observed committed (8-12 MiB). The invariant's unit is the **per-tab isolate** (one runtime per session today; the tab-keyed map is a latent hazard the spawn-site gate closes by construction — no production tab-open path exists). **Σ RSS ≤ 7.5 GiB is a process-level watch, not an admission gate** (no per-session RSS attribution exists; it binds *before* the cage for arena-heavy pages — 120 × 100 MB spilled Parens = 12 GiB — and is asserted at soak ticks). No per-isolate cap can guarantee the cage (120 × the 64 MiB GC floor = 7.5 GiB > 4 GiB): a synchronized GC storm at N=120 can exhaust the cage, which jobs MUST see as an honest per-isolate OOM naming cage exhaustion, never as silent success; the 23.8% headroom absorbs ⌊976/26⌋ = **37 unaccounted admissions — it is not wave or storm coverage** (the growth residual is 120 × 54 MiB = 6,480 MiB ≈ 6.6× headroom)."

Throughput, politeness-conditional with the precondition in the same sentence: *~1.5M episodes/day (17.3 ep/s at ρ̂=0.4, direct lane) for cross-origin-diverse episodes — k ≤ ~2 same-origin fetches per episode; same-origin-heavy episodes at the 1 req/s crawl default collapse to ~0.4 ep/s ≈ 37k/day at k=45 (k-linear in same-origin fetch count), and the pre-wrapper knee drops from [53×, 106×] to ~9× at k=45.* The docs contract publishes per politeness-setting with the k-distribution stated as unmeasured; mode-8 operator-owned disclosed targets are the named exemption lane. The capability map's drift ("thousands of parallel episodes" is undeliverable on 8 GB — 3,000 light isolates ≈ 23.4 GiB of RAM before any cage discussion) is corrected in the same diff.

## 7. The GCRA fix: loop-and-recheck, key-opaque limiter, composed key

The shared limiter's `acquire()` must loop-and-recheck (the ported Python twin's 8 lines) — as written, a herd of throttled workers wakes and passes simultaneously, violating inter-arrival spacing (the anti-detection hazard, sharper than a burst). The canonicalizer moves OUT of the limiter to the sole production call site — the v2's endorsed draft kept `split(':')` inside `check()` (rate_limiter.rs:83), collapsing the composed key `"2001:db8::1|example.com"` to `"2001"` — the IPv6 re-import, shipped by the code block. The corrected draft, which is the design:

```rust
// rate_limiter.rs — the limiter becomes key-opaque; the canonicalizer is DELETED from it
pub async fn check(&self, key: &str) -> Result<(), Duration> {
    let mut inner = self.inner.lock().await;
    let now = Instant::now();
    if now.duration_since(inner.last_sweep) >= inner.sweep_interval { inner.sweep(now); }
    let tat = inner.hosts.get(key).copied().unwrap_or(now);      // opaque key: no split, no lowercase
    if tat > now + inner.tau { return Err((tat - inner.tau).duration_since(now)); }
    let new_tat = tat.max(now) + inner.interval;                 // Ok is the only TAT-advancing path
    inner.hosts.insert(key.to_string(), new_tat);
    Ok(())
}
pub async fn acquire(&self, key: &str) -> Duration {
    let mut waited = Duration::ZERO;
    loop {
        match self.check(key).await {
            Ok(()) => return waited,
            Err(w) => { sleep(w).await; waited += w; }           // loop-and-recheck: no unconditional grant
        }
    }
}

// network.rs:358-361 — the ONE canonicalization + composition site (sole production call path)
if self.config.enable_rate_limiting {
    let canonical_origin = parsed_url.host_str().unwrap_or("").to_lowercase();
    // full lowercased host, NO split(':') — host_str() never carries ports
    let egress = self.egress_ip();   // NEW ~5-line accessor: constant today (zero proxy support
                                     // in the Rust fetch stack); topic 01's pool is the future writer
    self.rate_limiter.acquire(&format!("{egress}|{canonical_origin}")).await;
}
```

Invariants I1-I5 (no unconditional grants; TAT monotone exactly I per admission; spacing; no debt reset; bounded wait) are unchanged — only the interface moved. The dead `hosts_ms`/`reserve`/`sweep_ms` path is deleted in the same diff (one keying layer, at the call site, none inside the limiter). The multi-spelling hammer test pins the **caller's** canonicalization — where the bug lived — including the composed-key/IPv6-egress case topic 01's proxy pool will actually exercise.

## 8. Politeness defaults (mode-gated) + the disclosure surfaces

Today's defaults are the hole: 20 req/s sustained per origin (interval 50 ms, burst 5), robots OFF in both lanes, Crawl-delay parsed with zero enforcement call sites, no 429/Retry-After anywhere in the Rust lane — while the capability map's `:147` row promises "429 detection, backoff, retry-after parsing." Mode-gated defaults:

- **Mode 1 (interactive/tool):** browser-shaped defaults stay (a real Chrome bursts; a human browser does not fetch robots.txt) — with the docs invariant: **"N sessions = ONE browser's aggregate rate per origin; parallelism never multiplies per-origin rate."**
- **Mode 2 (autonomous crawl — the mode this topic unlocks):** `I = 1,000 ms`, `b = 1` (1 req/s per origin; RFC 9309 deliberately contains no rate directive — the site's own signals are Crawl-delay and 429/Retry-After, both currently ignored), robots ON, `I_host = max(Crawl-delay, 1 s)` — requiring the per-host interval map the limiter structurally lacks — and 429/`Retry-After` parsed into the same per-host map (the map's own promise, currently unbuilt; priced in the effort sum).
- **Mode 8 (RL/eval):** 1 req/s per origin unless the operator's environment spec explicitly discloses a higher rate against operator-owned targets.

**Budget composition (07's contract, adopted verbatim; the "pause the budget clock" branch and its misattribution are struck from the record):** politeness waits **charge** the owning ledger (inside `doc_ms`/`host_wait_ms`); `throttle_wait_ms` is a cross-phase diagnostic column, never an identity term (≤ doc+host_wait; the hint names politeness iff ≥ 10% of wall — a pre-registered fiat); the crawl-mode doc sentence "budget verdicts include politeness time" is unconditional (07's final.md §7 — 09's invariant rides it); a politeness-caused timeout names politeness. A 45-request same-origin page at the crawl default still reports `budget_exhausted` — an honest, politeness-named exhaustion, not a verdict lie and not an unbounded lock. 09's soak asserts the meters **07 ships** (07 owns the ledger and `throttle_wait_ms`).

**The honest cost statement:** at 1 req/s, a 5,000-page single-origin crawl is politeness-bound at ≥ 83 min regardless of N — the shared per-origin bucket serializes; parallelism buys throughput only across distinct origins (5,000 pages over ≥ 250 origins ≈ 4.8 min at the CPU knee).

**The disclosure surfaces (three, named; "the docs" is not an artifact):** (i) the **`caps` manifest** (shell.rs:68 help, :1581 dispatch) gains the politeness knobs {mode, I, b, robots, crawl-delay map size, 429-backoff state}; (ii) **docs/AGENTIC-NATIVE-CAPABILITY-MAP.md:147** rewritten to the delivered truth; (iii) **README.md gains a "Politeness defaults" section** (387 lines today, zero politeness text — grep-verified; the section is new, named so the disclosure ships with the diff): the mode-gated defaults, the 20× mode-2 change, and the 83-min cost statement.

## 9. Persona composition + the Python-lane ceiling

**Persona rule (default mode, derived from topic 06):** shared persona + shared per-origin GCRA + one egress IP + one TLS shape = **"one user with many tabs"** — the coherent, honest default; identical canvas/UA/GPU across sessions exactly as one real Chrome with N tabs. Divergent personas per session from one egress IP = N distinct device fingerprints behind one IP with one TLS ClientHello shape and one shared rate bucket — the bot-farm signature; presenting that fleet as N independent users is a lie unless disclosed and given **per-persona egress IPs** (topic 01's proxy pool — the reason the limiter key is `(egress_ip, canonical_origin)`). Design rule: a persona owns one egress (or a disclosed set); same-persona sessions may share egress; different-persona sessions must not share egress without disclosure. Mode-8 honesty term: fork's shared cookie jar is cross-episode auth bleed for RL — contaminated rewards reported as clean results; the topic-04 integrity gate is written into mode-8 docs as experiment-integrity, not a bug reference.

**Python lane (published):** GIL held across native evals (zero `allow_threads`), event loop blocked by inline engine calls (only offload: stdin readline) — parallel Python = asyncio I/O-wait overlap only; compute serializes process-wide; ceiling ≈ 1 core (μ ≈ 1.4-2 p/s parameterized, the structural part code-proven). The Python lane keeps its own shared fetch GCRA (engine singleton); orchestration only — the fleet is a Rust-lane capability.

## 10. Cross-topic ownership (who owns what)

| Item | Owner / contract |
|---|---|
| Transport-timeout consolidation (M5) | **07 owns**; 09 adopts verbatim + generalizes to every `host_fetch` arm; 09's permits ship after 07's M5 or with the forced-reclaim tier + disclosed interim cost |
| The budget clock under politeness | **07 owns** (charge+disclose, `throttle_wait_ms`, the unconditional doc sentence); 09's soak asserts 07's meters |
| Fleet-scale C ≥ 724.5 s (bait duty at N=120) | **07 owns C** (parent-level addendum from this topic); 09's permit-seconds cap defends the pool regardless |
| Permits + the queue verdict + release-on-freeze | **09 owns**; 12's handshake lane exempt by construction (park ⇒ release, resume ⇒ re-acquire) |
| The egress component of the limiter key | 09 ships the constant accessor; **01's pool** is the future writer |
| The `parallel` verb's step-API lane (mode 8) | 09 delivers the substrate; the step-API gates on **topic 04** |
| Persona seeding | **06's** per-profile seeding on the pre-boot seam; 09's default is the shared-persona mode |
| Image-lane deadlines | **11** consumes 07's per-request plumbing |

## 11. Test matrix

1. **Multi-spelling GCRA hammer:** cycle `Example.com`/`example.com`/`example.com:443`/`[::1]`/`[2001:db8::1]` through the shared limiter; assert ONE TAT bucket per canonical origin, ≤ policy aggregate rate, AND inter-arrival spacing (single-spelling passes while the key bug ships); the composed-key/IPv6-egress case pins the CALLER's canonicalization.
2. **CAS attach race:** N=8 concurrent `attach(exclusive=true)` at a seeded barrier ⇒ exactly one Ok (today's check-then-act yields 0-8).
3. **Cage canary:** retainer pages grow Σ committed past H_pool; gate on ⇒ pool-full refusal with Σ named, BEFORE cage failure; gate off ⇒ honest per-isolate OOM naming cage exhaustion, never silent success.
4. **Admission wave:** a 120-admission cold-start wave ⇒ the ledger counts reservations at admission (no blind wave); failed spawn retires its reservation; sampler retires over-reservations.
5. **Permit liveness:** accept-and-stall sockets ⇒ permits reclaimed at the watchdog bound (fenced error, honest pool count), not leaked; panic injection ⇒ guard Drop decrements; freeze/resume ⇒ release + re-acquire through the bounded queue.
6. **Oversubscription verdicts:** 120 simultaneous `goto`s ⇒ ≤ 20 active; queued/refused jobs carry honest `retry_after_ms`; zero congestion-caused `budget_exhausted`; queue depth bound enforced.
7. **P9 batch honesty:** a 120-job batch with injected unreachable targets reports exactly the injected failures, no phantom successes.
8. **Reaper:** 24 h registry-len stability; a >TTL command keeps in-flight = 1 ⇒ not reapable; a crashed marker is reaped at 2× bound with a fenced error; every eviction path checks the lease (no S15).
9. **PostMessage deletion pin:** three assertions — retention pin, vacuity pin, dead-consumer structural pin.
10. **P7 fence-on-traverse** under concurrent epoch churn; **LRU-eviction honesty** with the protection-window disclosure.
11. **Soak (16 sessions):** Σ `total_heap_bytes` ≤ prediction at every tick; RSS ≈ 236-400 MB; the 24 h leak check; poison injection surfaces honest errors.

## 12. Effort, sequence, disclosed approximations

**~1,300-1,900 core lines + ~400-800 test lines** (the v2's 900-1,200 was internally inconsistent — its own itemization summed to 1,130-1,390): wrapper ~50-120 (40 sites + helper); CAS/lease/reaper ~150-250 (lease-at-create + per-class renewal + InFlightGuard + watchdog + TTL scan + fenced reclaim); cage ledger ~150-250 (reserve-at-admit + retire-on-sample + concurrent sampler + rollback + refusal plumbing); politeness/persona/budget ~150-250 (mode gating + crawl-delay enforcement sites + robots-ON + 429/Retry-After parsing into the per-host map + `throttle_wait_ms` sub-meter + persona docs); P3 poison-visibility (41 `if let Ok` sites in session.rs); the `parallel` verb; the spawn-cap change 128 → 16-32 MiB; P_nav semaphore + verdict shape + permit-seconds cap + release-on-freeze. Negative lines: postMessage harvest deletion, the dead TAT map, `__WR_POPUPS` capping.

**Sequence:** (1) the clock contradiction is resolved in this artifact (07's charge+disclose adopted; one rule on the record); (2) 07's M1 (ledger + mint seam) before 09's permits hook it; (3) 07's M5 (transport consolidation) before the permits ship, or the permits ship with the forced-reclaim tier + disclosed interim cost; (4) the wrapper at the **head of class 2**, before the verb's first uncapped fan-out (until it lands, fan-out capped at W/e ≈ 8-13).

**Disclosed approximations, each with its replacement path:** ρ̂ = 0.4 and the eval-wall fraction e are unmeasured (the harness's CPU columns replace them; P_nav re-derives at the measured value); the same-origin fetch-count distribution k is unmeasured (the politeness-conditional headline carries the k-parameterization until measured); the IPv6 `host_str()` serialization derivation is unprobed (the hammer test probes it); the 26 MiB grant is an interim proxy (retired on sample); `retry_after_ms` is an EWMA estimate with a disclosed fallback; W = ncpu and the 8-core/8 GiB moat figures are spec-box numbers (the bench box is 10-core/16 GB); the 600 s video default is operator-overridable (the renewal carries the resolved value). The soak, the canary, the permits, and the `parallel` verb do not exist yet — this document specifies mechanisms, arithmetic, policy, and drafted code, with every number surviving its own one-grep check.
