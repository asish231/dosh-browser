# Scores — 06-persona-coherence (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A | B | C | Avg |
|---|---|---|---|---|
| Evidence | 7 | 8 | 8 | 7.67 |
| Feasibility | 7 | 5 | 7 | 6.33 |
| Impact | 8 | 8 | 9 | 8.33 |
| Novelty/Honesty | 8 | 8 | 7 | 7.67 |
| Risk-fit | 6 | 6 | 6 | 6.00 |
| **Critic total** | **7.2** | **7.0** | **7.4** | — |

**Overall: 7.2 → REVISE** (threshold 8.0; round-1 of 3).

## Parent adjudications (disputes settled by code)
- **Critic A's "QuickJS is not banned in code truth" is REFUTED**: `runtime.py:54-60` refuses loudly ("QuickJS is banned on this build: there is deliberately NO QuickJS fallback"; `js_engine()` raises ValueError on `WR_JS_ENGINE=quickjs`). The venv still HAS quickjs installed and some tests still run on it (raster-critic-b proved R3 passes on the banned engine) — that residue is real and routes to the test-migration work, but the default-lane claim is wrong.

## What survives
- The zero-support theorem core (6 K-class rows verified; `deviceMemory:8` correctly excluded — modal value, spec caps at 8 GiB); the seam; the joint-plausibility sampling direction; the derive-up invariant (registry-cache anchor re-verified); the per-profile seeded-noise concept; the support-before-entropy ordering.

## Revision directives (v2 MUST address all — BLOCKERs first)

1. **[BLOCKER — B1] The persona has no producer.** No `profile_id`/`persona_key` store exists (profile.py is name-string + cookies/storage tables only); the Rust lane — the primary product — has ZERO profile concept (session.rs, 2,818 lines, no profile refs); the default no-profile path (session.py:257) is undefined. v2 designs the persona store (both lanes) + the no-profile default's honest behavior.
2. **[BLOCKER — A10] The noise-seed formula contradicts its own reproducibility claim.** `HMAC(persona_key, "canvas-noise/v1")` with no profile_id → the 18 noise bits are fleet-constant phantom entropy → 63% collision odds at n=1000 — the fleet self-triggers the cluster detector. v2 re-derives the seed hierarchy (profile-scoped, persona-versioned) per critic A's five directives.
3. **[BLOCKER — C1] The persona is page-readable as specified.** "No `__WR_*` enumerable post-boot" passes on an implementation that leaves `__WR_PERSONA` readable (enumerable ≠ readable); the canvas-noise seed crossing to the JS-side R1 raster is unspecified (schema ships a `seedId`, not the seed). v2: inject pre-boot → capture into IIFE closure → delete the global (the `__HOST_TOKEN` pattern).
4. **[MAJOR — A1] The table grows to 47 Class-A rows + 4 structural classes.** Nine more engine-literal families (Python's full unrequested high-entropy client-hint set incl. `sec-ch-ua-platform-version "14.0.0"`, Accept-Language across both lanes' search clients, the wrong-shaped `mimeTypes` array, Intl fallbacks, sec-fetch context claims, attestation.rs CHROME_124 parity constants, the whole `global.chrome` object) + structural classes the table cannot hold: documented exemptions (robots.txt self-ID), test pins (5 viewport-1280 assertions BREAK under persona sampling without a checked-in fixture persona), look-alikes that must NOT be swept (recorded fixtures, HLS resolutions, CIDR tests, LLM-API headers), missing surfaces (`pdfViewerEnabled`, `navigator.connection`).
5. **[MAJOR — A2] Two NEW zero-support axes.** Unrequested high-entropy hints (spec-impossible — real Chrome requires Accept-CH opt-in) and `chrome.loadTimes`/`csi` present under a Chrome-124 UA (removed from real Chrome BEFORE 124 — and it fabricates timing data next to an explicitly honest code path).
6. **[MAJOR — A3/C5] The bound math is invalid in two places.** The ε-smoothed `Λ ≥ 1/ε⁶` smuggles back the independence the section removed (min-P gives `Λ ≥ 1/ε = 10³`); the 19.6-bit budget double-counts tz∩locale (honest ≈18.5 bits) and "82× improvement" is actually **23.3×**; the LR=2^t per-request story is garbled (the truth is Λ=∞ under H1's own framework).
7. **[MAJOR — A7/8/C3] The dither invariant must be bounded-delta, and coordinate-keyed.** `D(D(T)) ≠ D(T)` for any non-identity dither (even involutions fail) — the round-trip claim is provably false; the content-keyed variant additionally breaks under re-raster. v2: coordinate-keyed spatial ordered-dither (what real GPU dithering looks like) + a bounded-delta invariant + topic-03's golden byte-identity survives via a checked-in fixture persona.
8. **[MAJOR — B2] The seam mechanics.** `__WR_PERSONA` must ride the proven early block (`runtime.py:427-433`, the `__WR_STORAGE_SEED` precedent) — NOT `:1029-1032` (~590 lines after the minidom eval); the reuse path (`reusing_ctx`) skips injection entirely — a persona-bleed hazard.
9. **[MAJOR — B3] Migration atomicity.** Staged major jumps ship 28-major wire-vs-JS divergence (worse than today's 4); the reCAPTCHA lane's `_RC_UA` pin needs re-verification gating (not naive deletion); curl_cffi is optional and UNINSTALLED (fetch.py:24-28, attestation.py:168) — the Python TLS lane may be unable to follow the persona major; v2 carries the migration atomicity contract + cross-ref topic 01's version policy (consolidated: persona = min(V8 152, TLS ceiling 146) = 146, owned by this topic, consumed by 01).
10. **[MAJOR — B4] The version-derive mechanism does not exist.** No build.rs; the `v8` crate is not re-exported by doshgentv8-core; the fork switch (→Chrome 159, stable ≈2027-02) would claim an UNSTABLE major if ungated. v2: per-build version, gated on claimed-major stability, jump disclosed.
11. **[MAJOR — B5] Persistence.** Session-scoped personas flip on loom eviction (topic 10's S15: eviction restore is dead code) — the fix is profile-dir persistence, never stated.
12. **[MAJOR — B6/C2] The capability boundary rows.** `enumerateDevices` lists no videoinput while `getUserMedia` serves video tracks (camera=granted requires reshaping three surfaces jointly); the three-clause no-forgery boundary (assert / assert-only-if-behaviorally-backed / never-assert) derived — `hardwareConcurrency`-from-persona vs the DECIDED single-threaded Workers, and getUserMedia granted+relabeled vs black-frame streams both sit ON the boundary: v2 decides each with the behavioral-backing rule.
13. **[MAJOR — C4] Cross-topic consumer surfaces.** `matchMedia` returns `matches:false` for every query (:5354-56) — contradicting the DPR claim (a one-grep consumer both passes missed); topic 05's `crossOriginIsolated`/`userAgentData` items need owner rows here; the consolidated rule with topic 12 (values removed, capabilities gated-then-privatized, presentation cloaked only over real behavior); topic 02's viewport handoff → the consolidated viewport contract (fixed viewport ⇒ resize never fires, disclosed; only a host action may trigger one).
14. **[MAJOR — C5] The disclosure contract must include the agent.** A persona entry in caps (persona: synthetic, seed policy, profile-id disclosed — the agent must KNOW its DPR is synthetic or it makes bad screenshot decisions); the device.py doctrine split adjudicated (agent-facing `/v1/device` keeps real facts; page-facing `_device_block` takes the persona — its own docstring already breaks the doctrine).
15. **[MINOR — A9] The QuickJS residue.** The default-lane ban claim is refuted by code (runtime.py:54-60), but the test suite still runs on the banned engine (R3 empirically) — v2 conditions the shim path on the deprecation and routes the test migration to the implementation plan.

## Verdict
**REVISE — round 1 of 3.** The reframe (support-before-entropy) and the theorem's core hold; the failures are producibility (no producer — a BLOCKER), seed/visibility correctness (two BLOCKERs), bound-math hygiene, and cross-topic contracts (version policy consolidated at 146 with topic 01).

*Scores reconciled by the parent from 03-critic-{A,B,C}.md. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
