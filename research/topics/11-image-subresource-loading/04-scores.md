# Scores — 11-image-subresource-loading (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A | B | C | Avg |
|---|---|---|---|---|
| Evidence | 7 | 7 | 8 | 7.33 |
| Feasibility | 7 | 5 | 8 | 6.67 |
| Impact | 8 | 8 | 8 | 8.00 |
| Novelty/Honesty | 7 | 6 | 7 | 6.67 |
| Risk-fit | 7 | 5 | 7 | 6.33 |
| **Critic total** | **7.2** | **6.2** | **7.6** | — |

**Overall: 7.0 → REVISE** (threshold 8.0; round-1 of 3).

## What survives
- The gating fix as the new headline deliverable (adjudicated by A: the brief's own success criterion is unachievable within image-lane scope alone); the eager-batched + lazy-on-IO hybrid (B's first-hand read shows the IO approximation is disclosure-grade); the header-only dims path (verified in the registry cache: zune-jpeg `decode_headers()`, `ImageReader::into_dimensions()`); the spec-conformant load-after-error resolution; the srcset mixed-descriptor disproof (spec-correct per C's WHATWG verification).

## Revision directives (v2 MUST address all — BLOCKERs first)

1. **[BLOCKER — A1] The gating fix is the headline deliverable.** 10 ungated Python entry points; the cloud-metadata exhibit end-to-end (JS `fetch()` reads `169.254.169.254` → 800KB → `sendBeacon` exfiltrates, all ungated while Rust blocks at network.rs:322-325); `ip_filter`'s sole consumer is the dead engine. v2 restructures the topic: Phase 0 = the Python gating fix (route all engine-lane fetches through sync-composable gates — SSRF/trackers/CSP verified composable by B), with the image lane as Phase 1 on top.
2. **[BLOCKER — A2] The predicate self-contradiction is formal.** H5's clause 3 de-classifies its own pinned test case (img-initiated + JSON ct evaluates to not-API); the carve-out is provably redundant (`initiator_type` is single-valued). v2 adopts the simple form (drop the third clause — passes all three tests) AND fixes the new universal bug: `NetworkRecord::default()` sets `initiator_type:"fetch"` (telemetry.rs:230) — **every Rust transport record is classified an "API" in net.apis today**; the fix adds explicit initiator typing at every record construction site.
3. **[MAJOR — B2] The timing model was wrong: sync `host_fetch` against the 10s watchdog.** The Rust arm blocks the JS thread (`block_in_place`, runtime.rs:527-529); 60 sequential round-trips ≈ 3-9s typical, 12-24s worst — against the per-eval watchdog (default 10000ms armed on every context) that would kill the page load mid-queue. v2: eager dispatch is BATCHED per drain pass (one drain-pass host-call budget, cross-ref topic 07); the honest latency statement replaces "2.75s GCRA pacing".
4. **[MAJOR — B3] The styles.py mirror is inapt and drops rate limiting.** `load_stylesheets` is an async pre-parse batch; `host_fetch_image` is a sync per-call V8 callable; Python's async-only `RateLimiter` is wired solely in the dead engine — "mirroring" ships an UNPACED Python image lane against a paced Rust one (a non-browser traffic tell). v2: a sync-composable pacer (or batch-level pacing) in both lanes; robots matches the navigation policy (no lane consults robots by default today — A verified `enable_robots: false` — images must match navigation, diverging from the proposal's hardcode).
5. **[MAJOR — B1] The DOM surface is ~650–900 LOC, not ~250** — and the parser bypasses `setAttribute` (parsed attrs land directly in `this.attributes`, minidom.js:996-1020), so the "attribute-setting enqueues" mechanism silently misses PARSED markup. v2: the enqueue hooks the parser's attribute path too; the full surface (accessors, `new Image`, `decode()`, `document.images`, `decoding` attr — designed nowhere per A) is priced.
6. **[MAJOR — B4] The dims data flow is impossible as written** — Python's host has no Rust access; Pillow (a declared dep with lazy header-only dims) cannot open WebP on this build (verified live) and has no AVIF — the byte-offset parsers are NOT redundant (WebP for Python; AVIF for both). v2: per-lane dims paths; tier-2 `drawImage` from fetched images is Rust-only as scoped, disclosed.
7. **[MAJOR — B5/A6] The 10MB bound is unenforceable as written.** Rust truncates memory POST-HOC after full transport (network.rs:605-611; worst ≈18MB/page); Python's `do_request` is uncapped entirely; ~1.5GB/fetch DoS on the Python lane (A's derivation). v2: transport-layer streaming truncation (Content-Length precheck + byte-counted read) in both lanes — priced.
8. **[MAJOR — A4] The srcset evaluator misses the repo's own fixture.** `testhtml/test1.html` (9,263 lines — cited by NEITHER the proposal nor the research): 20 `<picture>` elements using ONLY MQ4 range syntax `(width > 640px)` — the design names only max-/min-width; the type-matrix would reject webp sources on today's `features=["jpeg","png"]`. Worked divergence: correct=1600w, as-written=800w. v2: MQ4 range syntax + the type-matrix from the actual crate features; the fixture becomes the regression test. (Note: A honestly reported its own premise — sizes unparsed — was NOT confirmed; sizes IS parsed.)
9. **[MAJOR — C2] Tracker pixels: the design claims the conformance win and then blocks exactly those pixels.** The Rust surrogate arm returns `200 + application/javascript` bytes for BLOCKED tracker hosts (network.rs:327-343) — a GA pixel gets a SUCCESSFUL ledger record in Rust while Python blocks (H1's own disprove-test fails in the primary lane). Adjudicated per the anti-bot spec's passive-conformance stance: **fetch-and-discard with ledger entity attribution is the persona-coherent default** (stock Chrome-152 has no uBlock; MV3 can't run one); blocking is rule-consistent but must be a symmetric knob + caps-disclosed persona deviation (`WR_IMG_BEACONS` is backwards-only today).
10. **[MAJOR — C4] Cookie partitioning for cross-origin images.** The inherited path flattens the page jar into `curl_sync` (runtime.py:700-706) and stores Set-Cookie domain-less (:930/:936); `PartitionedCookieJar` has ZERO callers; Rust has one global jar. v2: partition-or-block for cross-origin images (topic 04's seam dependency) — the persona (a Chrome-152-class client) expects partitioned third-party cookies.
11. **[MAJOR — C8] The DPR seam is half-consumed.** DPR correctly pinned to the persona, but viewport W stays hardcoded 1280 — the fetched image set observably encodes BOTH (topic 06 couples them as one mode bundle: "cannot desync"). v2: both inputs from `__WR_PERSONA`.
12. **[MAJOR — C5/C6] Caps entries + the srcset example fixed.** Topic 03's T3 tier consumes these entries — v2 specifies them ('images load with dims', 'images skipped: budget', webp/avif dims-only, cookie posture, srcset approximations, the T3 tier statement) against the real caps schema (shell.rs:1712-1735, shell.py:1282-1330); the research's own M2 example ("DPR 1 ⇒ a.jpg") contradicts the rule it pinned (spec says b.jpg) — fixed in v2; the proposal's prove-test still asserting the disproven fallback — dropped.
13. **[MINOR — A5/B6] `decoding`/`decode()` designed nowhere (brief-required); the test precondition is Rust-side-missing** (the audit's own red tests prove no Rust loopback exemption exists — sequencing: test-infra exemption → host_fetch gate fix → image lane); the Python lane has no image pacing at all (cross-lane divergence flagged).

## Verdict
**REVISE — round 1 of 3.** The lane is tractable (B: "a v2 can plausibly clear 8.0") but v1 mispriced the surface (~3×), mis-modeled the timing (sync fetches vs the watchdog), and under-scoped the gating fix that must now lead. The universal Rust initiator-typing bug and the tracker-surrogate arm contradiction are new audit-ledger items.

*Scores reconciled by the parent from 03-critic-{A,B,C}.md. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
