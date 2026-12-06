# DOSH Research — Topic Index

Seeded from `docs/AUDIT-FULL-2026-11-29.md`, `docs/AUDIT-SECURITY-2026-11-29.md`, `docs/AUDIT-CAPABILITY-GAPS-2026-11-29.md`. Priority follows the audit's tiering. Status updated by the parent after every stage.

| ID | Topic | Priority | Status | R1 | R2 | R3 |
|---|---|---|---|---|---|---|
| 01 | tls-fingerprint-parity | P0 (Tier 2) | **✅ ACCEPTED — final.md** | 6.8 | 7.43 | **9.00** |
| 02 | css-cascade-engine | P0 (Tier 2) | **✅ ACCEPTED — final.md** | 7.27 | 7.43 | **9.20** |
| 03 | pixel-raster-pipeline | P0 (Tier 2) | **✅ ACCEPTED — final.md** | 7.47 | 7.2 | **9.00** |
| 05 | cloudflare-turnstile-lane | P1 (Tier 2) | **✅ ACCEPTED — final.md** | 7.13 | 7.73 | **8.40** |
| 06 | persona-coherence | P1 (Tier 3) | **✅ ACCEPTED — final.md** | 7.2 | 7.2 | **9.04** |
| 07 | navigation-wall-budget | P0 (Tier 1) | **✅ ACCEPTED — final.md** | 7.23 | 7.47 | **9.00** |
| 08 | skillion-proc-hardening | P0 (Tier 0) | **✅ ACCEPTED — final.md** | 7.0 | 7.67 | **9.00** |
| 10 | agent-memory-semantic-query | P1 (Tier 4) | **✅ ACCEPTED — final.md** | 7.47 | 7.53 | **8.20** |
| 11 | image-subresource-loading | P1 (Tier 2) | **✅ ACCEPTED — final.md** | 7.0 | 7.57 | **9.00** |
| 12 | human-handshake-sidecar | P1 (Tier 2) | **✅ ACCEPTED — final.md** | 7.07 | 7.37 | **9.20** |
| 01 | tls-fingerprint-parity | P0 (Tier 2) | **✅ ACCEPTED — final.md** | 6.80 | 7.43 | **9.00** |
| 02 | css-cascade-engine | P0 (Tier 2) | **✅ ACCEPTED — final.md** | 7.27 | 7.43 | **9.20** |
| 03 | pixel-raster-pipeline | P0 (Tier 2) | **✅ ACCEPTED — final.md** | 7.47 | 7.20 | **9.00** |
| 04 | cookie-origin-isolation | P0 (Tier 0) | **✅ ACCEPTED — final.md** | 7.13 | 7.27 | **9.20** |
| 06 | persona-coherence | P1 (Tier 3) | **✅ ACCEPTED — final.md** | 7.20 | 7.20 | **9.04** |
| 07 | navigation-wall-budget | P0 (Tier 1) | **✅ ACCEPTED — final.md** | 7.23 | 7.47 | **9.00** |
| 08 | skillion-proc-hardening | P0 (Tier 0) | **✅ ACCEPTED — final.md** | 7.00 | 7.67 | **9.00** |
| 09 | parallel-tab-execution | P1 (Tier 4) | **✅ ACCEPTED — final.md** | 7.13 | 7.10 | **9.10** |
| 10 | agent-memory-semantic-query | P1 (Tier 4) | **✅ ACCEPTED — final.md** | 7.47 | 7.53 | **8.20** |
| 11 | image-subresource-loading | P1 (Tier 2) | **✅ ACCEPTED — final.md** | 7.00 | 7.57 | **9.00** |
| 12 | human-handshake-sidecar | P1 (Tier 2) | **ACCEPTED (final.md)** | 7.07 | 7.37 | verifier done |

## PARENT-OWNED CROSS-TOPIC DIRECTIVES (blocking, from round-2 critiques)
- **[NEW — docs topic needed] The documentation-drift remediation has no owner** (flagged by tls-critic-C2 two rounds running): the fake "live JA4 probe" (spec doc :398, still live), AGENTS.md:181/:243 stale rows, the Apache-2.0 §4 NOTICE deliverable for the wreq dependency, the capability-map's ADD-row PARTIAL marking, the champion-model 67-byte drift, the shell.py:1380 false "no canvas pixels" disclosure, and the `/health` quickjs engine claim — all route to "the docs topic" which does not exist. ACTION for the parent: create topic 13-docs-single-source or fold into the implementation phase's first PR.
- **[12] T12-D1 ownership (assigned by sidecar-critic-B2, round 2):** topic 12 owns the T12-D1 implementation PR (host-lane invocation keys / embedder-private dispatch for `__nativeClick`/`__activateSelector`/`__click`/`__clickPath`/the frame-click lane/`dosh.click`/`__dispatchHost`/`__setCapabilityGate`, both lanes + the stale venv copy), landing BEFORE its acceptance fixture's negative leg. Topics 05 (passive-clear honesty) and 08 (skillion containment) condition on it; topic 08 explicitly declines the engineering.
- **[07↔08] The proc-runner verdict collision (from skillion-critic-C2, round 2):** topic 08 owns the verdict shape at skillion.rs:1421 (`run_id` + `timeout_killed`); topic 07's ledger consumes it. The unified verdict enum spans both finals.
- **[06↔01] The version policy:** persona major = min(V8 152, common TLS ceiling 146) = 146, owned by topic 06, consumed by topic 01. Live stable is 158 (146 is 12 majors behind — the staleness clause must be self-consistent).
- **[12 ← 03] BLOCKING on topic 12's round-2 loop:** topic 12 must carry the corrected screencast numbers (**4,916,624 B full-frame / 1,018,024 B base64; 39.33/8.14 Mbit/s**) — the 120KB/frame claim is a 30.0× error. Status: carried into 12's round-3 graveyard (verified dead by grep).
- **[03 ← C-A8] Lands-NOW items need an implementation owner (pre-research):** (a) shell.py:1380's false "no canvas pixels" disclosure — a live rule-5 violation shipping today, fixable in one line, decoupled from the T1 build; (b) the stale venv minidom.js purge + drift-gate test (448KB vs 648KB, missing the __HOST_TOKEN gate). Neither is owned by a topic's implementation plan — they are tracked here until a PR references this line.
- **[ALL] S20 (iframe sandbox attribute unenforced) is unowned across all 12 topics** (audit docs/AUDIT-SECURITY-2026-11-29.md:73). Nearest owner: topic 03 (T4 iframe compositing design must not composite an unsandboxed embed without disclosing it). Action: topic 03's final.md carries the sandbox contract or defers it explicitly.
- **[06 ← 03-C-A7] The golden-test identity scope:** byte-identity is a WITHIN-persona invariant (cross-persona bytes differ by design). Topic 06's v2 weakened "checked-in fixture persona" to "pin or disable the seed" — topic 06's round-2 must restore the fixture-persona requirement or state why weaker suffices.

## Verdict legend
- Status: QUEUED → RUNNING (stage) → DONE / GRAVEYARDED
- Score: average of E/F/I/N/R (0–10). ACCEPT ≥ 8.0; REVISE 6.0–7.9 (max 3 rounds); REJECT < 6.0.
- Discoveries promoted from any topic are appended here with the source topic noted.
