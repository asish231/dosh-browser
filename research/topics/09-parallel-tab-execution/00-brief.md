# Brief 09 — Parallel Tab Execution & Multi-Session Orchestration

## Problem
The capability map (`docs/AGENTIC-NATIVE-CAPABILITY-MAP.md` §3–6) names parallel tab execution as a P2 differentiator: "agents are bottlenecked by sequential page loads" — and the project claims "120 concurrent sessions on 8 GB" as a moat (unbuilt; `docs/` audit found no implementation). Multi-session orchestration, batch processing, and the State-Weave actor/session-pool design (`doshgentv8/DOSH-STATE-WEAVE-PLAN.md`: "No code written yet for the Weave" — actors, session pool, watchdog re-entrancy guard, mksnapshot ≤2ms boot, fork ≤1ms, multi-cage IsolateGroup) are all future work.

## Evidence base
- Rust: single `Session` per server state today (`server.rs:121` shared default session); `SessionRegistry` create/get/list/attach/detach/remove exists (`registry.rs`); leases + fencing tokens + GCRA governance exist (Phase 5).
- Runtime: V8 isolate per tab (`get_or_create_runtime` keyed by tab_id, `session.rs:298-313`); fork exists but shares the cookie jar (topic 04) and `Session::fork` produced an empty runtime historically (fixed per audit-remediation).
- Watchdog: single-threaded runtimes per isolate; `wall_limit` per runtime exists.
- Known hazards from the audit: `wait` holds the session-wide lock (`shell.py:499`); poisoned-lock divergence; `post_messages` unbounded; checkpoint memory clones.
- Benchmarks: single-page p50 ~0.5s, p95 ~3.5s (V8 lane) — the sequential bottleneck is real for multi-page research tasks.

## What the research must answer
1. **Concurrency architecture:** where does parallelism live? (a) multiple `Session`s (one isolate each) on a tokio multi-thread runtime — what's the per-isolate memory cost (derive from the 48MB total / measured heap numbers in benchmarks) and the 8GB → N-sessions bound (work the arithmetic honestly, including OS overhead and ledger memory); (b) tabs WITHIN one session stay sequential (single-isolate) by design?; (c) the Weave's IsolateGroup/multi-cage story — what does it actually buy vs plain N-isolates (cite the V8 API surface honestly — verify what rusty_v8 152.2.0 exposes: does IsolateGroup exist in the linked crate? grep the vendored source/headers).
2. **Little's law + throughput math (required, worked):** given per-page latency L (p50/p95 from benchmarks) and worker count N, derive research-task throughput for the sequential vs N-parallel cases; find the N where network bandwidth (or proxy pool size — ties to topic 01) becomes the binding constraint; derive the memory cliff N where heap budget (say 6GB usable) breaks — show the formula and plug real numbers.
3. **Coordination model:** the agent-facing API surface (batch commands? a `parallel` verb? session pools with leases?) — design the lease/fencing composition for parallel workers hitting the SAME site (GCRA per-origin across sessions must compose: derive cross-session GCRA state sharing).
4. **Hazard list:** enumerate the audit's concurrency bugs that MUST be fixed first (session lock, poisoned locks, post_messages growth, epoch fencing) and derive why each is a precondition (a race-proof: exhibit the interleaving that corrupts state if the bug remains).
5. **Python lane parity:** async session pool over the existing TTL/LRU (`session.py:2962-2977` eviction only on create — fix precondition).
6. **Test plan:** deterministic interleaving tests (tokio #[tokio::test] with seeded barriers), a 16-session soak test with memory assertions, and the throughput benchmark harness.

## Success looks like
The architecture decision (N-isolates vs IsolateGroup, per-session vs per-tab), the worked throughput/memory math with real numbers, the precondition-fix list (file:line), the API contract, and the soak/benchmark plan.
