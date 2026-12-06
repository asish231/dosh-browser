# Scores — 11-image-subresource-loading (round 2 → verdict)

**Stage:** S4 SCORE, ROUND 2 | Critics A 7.7 / B 7.4 / C 7.6 → **7.57 → REVISE — ROUND 3 (final).**

## What survived
**13/13 round-1 directives ANSWERED-VERIFIED** (C's audit — the program's first perfect round-2 directive audit; ~40 code pins re-verified, every one held); the Phase 0/Phase 1 restructure; the six record sites + zero production `record_runtime_batch` callers (the 100% misclassification is literal — today's Rust `net.apis` on the fixture is exactly [the HTML document]); the no-record surrogate finding; the entity-escape finding; the batched drain-pass model's structure; the test1.html fixture verification to the byte.

## Round-3 directives (final round)

1. **[MAJOR — A1] H5's positive acceptance.** The acceptance is all-negative — nothing pins that a GENUINE API survives the fix (the fixture's own `/maker/api/clickstream/sendNuxtPreHydrationInsight`): an over-broad fix empties `net.apis` silently with a green suite. Pin the survivor; assert net.apis is non-empty post-fix with the expected membership.
2. **[MAJOR — A4/A5] The timing composition against topic 07's SHIPPING design.** Zero mentions of `T_eval`/`WR_NAV_TIMEOUT_MS`: topic 07 is about to change the per-eval cap to `min(5s, R)` — breaking the ≤6s straggler bound wholesale (D=4s/T_timeout∈[5,6]s double-counts the 6s already allocated to page JS in the same pass). Re-derive the drain-pass deadline against 07's actual final.md cap (read it).
3. **[MAJOR — A6/B6] The spill-resume, designed not asserted.** The canonical kill lands between host-return and JS-processing (lost-or-duplicated item); the Rust lane swallows kills via `let _ =` at all four drain callers (A's new pin — verify); the persistent straggler re-transports ~2MB ~4 times against B=8MB with no disposition. Ship the resume invariant with its test.
4. **[MAJOR — A7] N_max=120's honest derivation.** The "clean" wall-leg rests on policy f=0.4 × UNBENCHMARKED T_ka=0.15 (zero benchmark docs measure latency — the value swings 120→36). Measure T_ka in the harness or state the policy bound honestly.
5. **[MAJOR — A8/B3] The dims divergence, one honest rung.** Pillow 13.0.0 opens GIF → dims (1,1) on Python vs dims-unknown on Rust — a divergence inside the v2's own correction; the grid-AVIF guard (~10 LOC); the GIF fixed-offset parse (~6 LOC — the tracker-pixel format). One rung for both lanes.
6. **[MAJOR — C3] The no-record disease treated universally.** Diagnosed universally, treated only for img + error paths: surrogate-served `analytics.js` stays ledger-invisible post-fix. All recordless paths get records (blocked/surrogate/discard dispositions).
7. **[MAJOR — C1/C2] The caps vocabulary completed.** The dims-unknown rung's entry (the topic's own H6 case); the fetched-and-discarded record's disposition VALUE named (the vocabulary is all blocked-shaped — the default path is ambiguous).
8. **[MAJOR — C5] The stale-copy statement corrected.** "Any test run executes the divergent minidom" is FALSE (C's double empirical check: the site-packages husk has no `__init__.py`; the repo regular package shadows it from any cwd — 03's D11 was right). The H0′ drift-gate added to M1; the `__HOST_TOKEN` consequence stated on the paths where it IS reachable.
9. **[MAJOR — C4/B6] The 04 seam goes two-sided.** Zero image acknowledgment in 04's entire round-2 set; the partition flip has no trigger; `request_cookies` ignores `request_url` (the `frame_url=img-URL` convention unstated) — one paragraph in both topics' finals.
10. **[MAJOR — B1] Phase 0 repriced** (~200–280 LOC after the C1 correction; the sync pacer (`time.sleep`) would stall the asyncio loop at 4 of its 10 async call sites — the dead async `RateLimiter` is the right tool there; state the split).
11. **[MAJOR — B2] The third attribute-landing path.** Reflected setters (`img.src = x`, the `new Image()` pattern the v2's own prove-test uses) are unpinned — minidom's id/className precedent (:1042-1044) routes accessors around setAttribute. The enqueue hooks all three paths.
12. **[MAJOR — B7] The heavy-finite collision, engineered.** Disclosed but not engineered: image mass recreates the exact false-kill class B=45 exists to prevent — the ~15-LOC image-side admission stop (R-consult → `skipped:image-budget`) is the honest degradation. Ship it.
13. **[MAJOR — B4] The transport truncation's scope stated** (img-scoped; the ~1.5GB general-lane DoS survives Phase 0 — disclosed as the residual owned by 07's consolidated transport-timeout).
14. **[MAJOR — B8] The pass-leg bound shared with page timers** (the 25-pass budget is not image-only); the killed-mid-storm state's caps wording; the effort re-sum adopted (~1.9–2.7k source + ~1k test LOC); M1's stale-copy fix is an editable-install action, not a file delete.
15. **[MINOR — C6/A-minor] Pin/label hygiene** (shell.rs:1719 vs :1721; runtime.py:702 vs :701; the MV3 absolute; the Chrome-152 label vs 06's M7 flux — align with 06's final).

## Verdict
**REVISE — round 3 of 3 (final).** The facts are the strongest of the round (C: every pin held) and the directive audit is perfect; the remaining work is positive acceptance, the timing composition against 07's shipping design, the kill/resume semantics, and booking. All one-pass fixes.

*Next: 09-revision-final → 10-scores-v3 → ACCEPT (final.md) or graveyard.*
