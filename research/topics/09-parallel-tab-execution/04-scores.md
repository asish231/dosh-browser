# Scores — 09-parallel-tab-execution (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A | B | C | Avg |
|---|---|---|---|---|
| Evidence | 7 | 7 | 9 | 7.67 |
| Feasibility | 6 | 7 | 8 | 7.00 |
| Impact | 8 | 8 | 8 | 8.00 |
| Novelty/Honesty | 6 | 7 | 7 | 6.67 |
| Risk-fit | 6 | 7 | 6.5 | 6.50 |
| **Critic total** | **6.6** | **7.2** | **7.6** | — |

**Overall: 7.13 → REVISE** (threshold 8.0; round-1 of 3).

## What survives
- The architecture verdicts: H3 (IsolateGroup) negative for this horizon; the shared-GCRA mechanism; the cage-math chain; the 106× honesty correction; the ladder-ceiling counterexample; both new defects (attach TOCTOU — verified by A at :106/:116/:122; GCRA canonicalization); and the IsolateGroup registry-cache verification.

## Revision directives (v2 MUST address all — BLOCKERs first)

1. **[BLOCKER — B1/A3] The shared-GCRA `acquire()` must loop-and-recheck.** As written it grants unconditionally after sleep — M throttled workers wake into a simultaneous herd that PASSES mean-rate tests while violating inter-arrival spacing (the anti-detection hazard, sharper than a burst). Port the Python twin's 8-line loop. Also fix the exhibit: the research's HTTP-vs-HTTPS divergence can't reproduce (the `url` crate lowercases and strips ports — both key `"example.com"`); the real divergence is IPv6 (`"[::1]"` → key `"["`). The limiter key becomes **(egress_ip, canonical_origin)** for the proxy-pool case.
2. **[BLOCKER — A1/C1] The admission gate sums the wrong field.** The cage caps *committed* heap (`v8-isolate.h:204-212` verbatim); `used_heap_bytes` counts external memory the cage excludes and misses committed-but-not-live pages (`lib.rs:1866-1869`, shrink-pass gap `:1889-1907`). The research's two corrections are mutually inconsistent: envelope-budgeting refuses at N≈36–42; committed-gating admits 120 with no guarantee — **120 isolates + GC headroom in one cage are arithmetically exclusive**. v2 picks ONE invariant (Σ `total_heap_bytes` ≤ 3,120 MiB, 121st refused with Σ named), publishes it, and ships the cage canary.
3. **[MAJOR — B3/C-A7] The hidden global serializer.** Actor handles are blocking `rx.recv()` with zero `spawn_blocking` — the tokio worker pool is the real eval server; 10 concurrent 10s watchdog evals freeze all sessions process-wide. v2 sizes P_nav ≈ ⌊C/ρ⌋ = **20 active-navigation permits** (throughput and verdict-honesty agree) and the honest per-nav CPU allowance at A=120 (3 CPU-s inside B=45s → congestion-caused budget_exhausted on healthy pages without the permit gate).
4. **[MAJOR — B4] The reaper must be sized and must not import loom's S15.** Idle definition, TTL (loom uses 1800s), lease-at-attach (the create→attach window), expiry vs the 30s wait clamp; evicting attached sessions is exactly the S15 bug class.
5. **[MAJOR — A2] The knee honesty.** SD 0.956s puts the honest band at [47, 425] workers; ρ–L correlation overstates the knee ~35% (cnn is both slowest and CPU-dense); and the mandated proxy-pool derivation was skipped — the proxy lane RAISES the knee to 126 (restoring linear 120×). v2 carries all three.
6. **[MAJOR — C-A2] The moat sentence must be published as derived.** "120 emerges from Σ committed ≤ 3,120 MiB (76.2% of the 4 GiB cage, 23.8% headroom) + Σ RSS ≤ 7.5 GiB, per-isolate cap 16–32 MiB with disclosed ladder envelope cap+max(64, cap/2), GC-storm cage exhaustion surfaced as honest per-isolate OOM, 121st session refused with Σ named." Also fix the map's internal 120-vs-"100+" drift; "thousands of parallel episodes" is undeliverable on 8 GB in any cage config (RAM binds at 23.4 GiB); the honest restatement ≈ "≤120 concurrent, ~1.5M episodes/day"; publish which modes v1 delivers (mode 2 at N=10–20 via the CPU knee; mode 8's substrate only, step-API gated on topic 04).
7. **[MAJOR — C-A3] Politeness defaults.** 20 req/s shared is 20× the 1 req/s per-host crawl norm; `enable_robots: false` by default both lanes; Crawl-delay parsed+tested but ZERO enforcement call sites; no 429/Retry-After despite the map promising it. v2 ships mode-gated defaults (1 req/s + robots ON + per-host crawl-delay override — requiring the per-host interval map the limiter structurally lacks) and the honest cost statement (5,000 single-origin pages ≥ 83 min regardless of N).
8. **[MAJOR — C-A6] Persona composition rule.** Shared persona + shared GCRA + one egress = "one user, many tabs" (coherent default); divergent personas from one IP = a bot-farm signature and a lie unless disclosed + given per-persona egress. Cross-reference topic 06's per-profile seeding.
9. **[MAJOR — C-A7] GCRA sleeps burn navigation budget** — politeness-wait must be metered separately or ≥45-request pages report false pathology (cross-ref topic 07's pause rule).
10. **[MAJOR — C-A9] The soak's measurable is Σ `total_heap_bytes` via `get_heap_report()`** + admission-refusal-before-failure assertions; RSS measures 13× below the cliff and can never detect it. Test matrix +7 rows (multi-spelling GCRA hammer, CAS attach race, ceiling canary, corrected post_messages repro, LRU-eviction honesty, oversubscription verdicts, P9 batch honesty, P7 fence-on-traverse).
11. **[MAJOR — A6/B6] SessionPool-as-donor is REJECTED.** It carries the bugs H1 exists to kill (unfenced evict-shutdown, poison-panic mutexes, per-session scope that cannot express the process-wide Σ-cage invariant). Build on the registry.
12. **[MAJOR — B2] P1 re-scoped.** There are 1+N locks: per-slot `Arc<tokio::Mutex<Session>>` for registry sessions (parallel TODAY) and a process-wide lock only on the stateless REST path (server.rs:126). P1 is intra-session liveness, not pool-blocking — a registry-routed pool gets ~min(N, knee) speedup with P1 unfixed. v2 carries the three-class fix order (liveness → poison-tolerance → honesty).
13. **[MAJOR — B6] The Python-lane honest story.** Evals hold the GIL (no `allow_threads` in the py facade) AND block the event loop (no executor offload) — "parallel" = I/O-wait overlap only, ~1-core compute ceiling. Publish it.
14. **[MAJOR — B5] Fork-build verdict: v1 does NOT wait.** `set_memory_limit` is construction-time-only (honest note at lib.rs:1967); the actor protocol has no memory command — spawn-time caps + Σ committed + honest OOM is the only enforceable path, and none of it needs the fork.
15. **[MINOR — A4/C-A8] Registry races extended:** the tested "tmux-like" semantics let late shared attaches silently join an exclusive lease (breaking the reclaim premise); `detach`'s underflow TOCTOU would permanently blind the TTL reaper — both need CAS + fence.
16. **[MINOR — A5/C-A11] Dead code:** the postMessage harvest has ZERO consumers (deletion, not a capped ring — ship the three-assertion test: retention pin, vacuity pin, dead-consumer structural pin); the dead TAT map (`hosts_ms`/`reserve`) invites future double-limiter divergence — delete.

## Verdict
**REVISE — round 1 of 3.** The architecture verdicts held (H3 negative survives; the registry path is viable today); the failures are the safety invariant (wrong heap field, mutually inconsistent corrections — the BLOCKER), the GCRA loop (a burst amplifier as written), and the honesty layer (the moat sentence, politeness defaults, the Python ceiling).

*Scores reconciled by the parent from 03-critic-{A,B,C}.md. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
