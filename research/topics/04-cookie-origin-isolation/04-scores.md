# Scores — 04-cookie-origin-isolation (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A | B | C | Avg |
|---|---|---|---|---|
| Evidence | 6 | 8 | 7 | 7.00 |
| Feasibility | 7 | 7 | 7 | 7.00 |
| Impact | 9 | 8 | 8 | 8.33 |
| Novelty/Honesty | 7 | 7 | 6 | 6.67 |
| Risk-fit | 6 | 7 | 6 | 6.33 |
| **Critic total** | **7.0** | **7.6** | **6.8** | — |

**Overall: 7.13 → REVISE** (threshold 8.0; round-1 of 3).

## What survives
- The C2 cross-origin injection interleaving (critic A reconstructed it exactly and sharpened it: the read leak needs NO drain at all — B's inline scripts read A's residue from the reused runtime); the wildcard monoid proof; the tombstone-dissolution lattice; the 9-site enumeration (independent grep matched exactly); the single choke point; the red anchor (re-run: FAILED at session.rs:2687); the minimal pre-H1 fix (traced through the vendored cookie_store source — it works); the tab.headers deletion (3 writes, 0 readers, no test pins it); and H2's zero fork callers.

## Revision directives (v2 MUST address all — BLOCKERs first)

1. **[BLOCKER — C1] Three projections, not two.** The js-projection (HttpOnly excluded) blinds every agent-evidence consumer: `verify_logged_in` checks exactly the name hints sites mark HttpOnly (login.rs:442-467), cf_clearance detection (attestation.rs:173), checkpoint/handshake saves (shell.rs:1149, attestation.rs:464), datadome.rs:363. v2: wire / js / **agent-evidence** projections with the consumers mapped.
2. **[BLOCKER — C2] The live HttpOnly bug + the setter.** `document.cookie` returns HttpOnly values TODAY (verified end-to-end); H1 as drafted leaves the setter non-conforming (JS can create/overwrite HttpOnly — `attrs_string` preserves the attr). v2 ships the §5.6 overwrite protection + red tests for both (H5 currently has zero).
3. **[MAJOR — A1] H1's write path regresses a vector.** Naive H1 accepts declared domains — letting any page plant cookies for any origin (today cookie_store's `DomainMismatch` rejects it); the key omits `host_only` (HostOnly vs Suffix records collide — falsified by the research's own M5/N1 exhibit). v2: the write path carries the host_only flag; foreign-domain JS writes stay rejected.
4. **[MAJOR — A2/B-arith] The ordering math was unsound.** cookie_store's maps are HashMaps (`preserve_order` off — Cargo.lock verified): "last-pair wins" is a per-process coin flip; today's wire order is RANDOM. §5.4 ordering must be IMPOSED by the new store (creation-time + path-length), not assumed inherited.
5. **[MAJOR — A3] profile.py convergence is unsafe.** Every `host_only` record restores as a subdomain-matching cookie (replays to `sub.good.example` — §5.3 violation); the research validated profile.py only with `domain_specified=True`. v2: fix profile.py's restore or reject the convergence.
6. **[MAJOR — A4/C5] The PSL boundary honestly drawn.** partition.py is DEAD code; trackers.py:17-43 already ships an embedded PSL subset (the precedent contradicts "cannot embed"); cookie_store's PSL machinery is compiled in but reqwest's Jar structurally blocks it — H1's swap is the enabler. v2: the minimal safe rule (deny public-suffix Domain attributes) in both lanes + the honest v1 partition statement (top-level isolation only; the "PSL safety net" claim fails on third-party lanes; AGENTS.md's "✅ DONE" partitioning overclaim routed to the docs topic).
7. **[MAJOR — B1] H4's response-side partition tagging has no mechanism.** reqwest's `ResponseFuture::poll` fires `set_cookies` unconditionally with only (headers, url); the request-side hook is all-or-nothing and already fires on JS-controlled Cookie headers today. v2 specifies the task-local mechanism (the only workable one) or drops response-side partitioning from v1 honestly.
8. **[MAJOR — B2] The real baseline is 10 reds, and the only wire-path cookie integration test (sdk.rs:565) is red on an SSRF config bug** — the provider swap would land with no live wire guard. v2 sequences: SSRF-loopback exemption (audit's known fix) → green wire test → swap.
9. **[MAJOR — B3] Two more blast-radius sites.** Rust `state.diff` (shell.rs:1288-89) silently returns empty cookie diffs under the full-record schema (`unwrap_or_default`, pinned by one test); Python attestation.py:454/461 is an ELEVENTH empty-domain wildcard writer. The schema decision is on the atomic swap's critical path, not a follow-up.
10. **[MAJOR — B4/C-cross] The Loom chain is verified end-to-end and untested.** Eviction (TTL 1800s, max_live=8) → `[{name,value}]` checkpoint → reattach → shell restore → wildcard replay. Zero cookie assertions in test_loom.py; H5 ships no test for the highest-priority Python bug it identifies. v2 mandates the chain test.
11. **[MAJOR — B5] The projection cost is mandated.** `document.cookie` silently goes from Θ(tab seam) to Θ(|Σ|) — the candidate-domain index (≤ labels+1 lookups, proven from §5.1.3) ships with H1 or the design is not shippable at 500-cookie scale.
12. **[MAJOR — A5] `current_cookies` keeps the name-collapse at value-reading consumers** (login verdicts, login.rs:457-461). v2: the agent-evidence projection returns RECORDS (name, domain, path), not a collapsed map — consumers that compare values get the origin-scoped truth.
13. **[MAJOR — A6] The drain's inverse disease.** D₁'s bare re-add for server-set cookies fabricates path-divergent duplicates and strips Secure/HttpOnly — the minimal pre-H1 fix (strip stale Max-Age/Expires, preserve attributes) is smaller than the disease. AND the C2 read leak needs no drain: runtime reuse isolation (per-origin realm state or seam-jar swap on navigation) is in scope.
14. **[MAJOR — C4] SameSite + prefixes.** SameSite: zero enforcement in either lane (grep-verified) — store the flag, defer enforcement, disclose in caps (the derived honest v1). Cookie prefixes (`__Secure-`/`__Host-`): Rust's `cookie_violates_policy` is dead code (zero callers) vs Python live (fetch.py:33-35) — v2 closes the lane divergence.
15. **[MINOR — C3] "One record format" isn't achieved yet** (3 schemas float; Python structurally can't carry creation-time — §5.4 parity is Rust-only, undisclosed); the read-gate/persistence asymmetry (cookies command gated by secret_reveal, checkpoints persist values ungated); the cross-origin audit view (names/attrs only) delivered for topic 08.

## Verdict
**REVISE — round 1 of 3.** The problem is real and worse than the audit said (injection + no-drain read leak + HttpOnly-today); the store-replacement direction survived every attack; the failures are projection completeness (the evidence-blind BLOCKER), write-path regressions, ordering math, and test-baseline reality (10 reds, no wire guard).

*Scores reconciled by the parent from 03-critic-{A,B,C}.md. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
