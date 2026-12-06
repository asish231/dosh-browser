# Scores — 05-cloudflare-turnstile-lane (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A | B | C | Avg |
|---|---|---|---|---|
| Evidence | 6 | 7 | 7 | 6.67 |
| Feasibility | 7 | 6 | 7 | 6.67 |
| Impact | 8 | 8 | 8 | 8.00 |
| Novelty/Honesty | 7 | 9 | 7 | 7.67 |
| Risk-fit | 6 | 6 | 7 | 6.33 |
| **Critic total** | **6.8** | **7.2** | **7.4** | — |

**Overall: 7.13 → REVISE** (threshold 8.0; round-1 of 3).

## What survives (carries to v2 unchanged)
- **Rules boundary cleared (C):** running the genuine orchestrate JS in doshgentv8 IS the spec's own §6 architecture (passive-conformance phase; JS-only precursor; edge-issued token). No Chromium, no spoofed input events. The lane crosses no project-rule line.
- The V8-only fact (QuickJS banned), the datadome verdict-tree template, the injected-script detector, the bootstrap's first-order primitives (nonce→CSP passes against real headers, btoa, replaceState), the PoW/E[L] math, and the single-document precursor claim.
- The M0 kill-switch idea (critic B): replay already-archived artifacts in-engine; if the orchestrate hard-requires an unimplementable primitive, the lane degrades to honest detection + verdicts — a cheap falsification gate.

## Revision directives (v2 MUST address all — BLOCKERs first)

1. **[BLOCKER — B1] The orchestrate can't be fetched on the Rust lane.** The bootstrap injects via `createElement`+`appendChild` → `drain_injected_scripts` → `fetch_script_source` — which is (a) env-gated OFF by default (`WR_FETCH_EXTERNAL_SCRIPTS`, runtime.rs:982-989), (b) a fresh **cookie-less** client (:1003-1008), (c) bypassing NetworkEngine (no SSRF/ledger). v2 designs the orchestrate-fetch path through NetworkEngine with session cookies and the full gate pipeline, and states the default-on policy honestly.
2. **[BLOCKER — B2] Python subresources egress from the wrong IP.** The engine's JS-driven fetch clients (`sync`/`curl_sync`, runtime.py:687-706) are built WITHOUT the session proxy — the orchestrate/telemetry/continuation traffic leaves from the host's real IP while the page egressed via proxy. Split-IP handshake = invalid measurements + privacy leak. v2 routes ALL engine-lane fetches through the session proxy (this is also a NEW BUG for the audit ledger).
3. **[BLOCKER — A1] The CryptoKey-clone primitive FAILS today.** `CryptoKey._raw` is non-enumerable (minidom.js:8448-49); the W5 codec's for-in encode drops it (:9175-9180); decode never re-attaches (:9250-9262) → every `crypto.subtle` method throws on a clone. H3's "verified at code level" is false. v2 fixes the codec (class-preservation path or enumerable `_raw`) + ships the parity test as the acceptance criterion — noting the same codec carries the postMessage path where Turnstile historically hangs.
4. **[BLOCKER — B3/C6] Clearance persistence is a write-only vault today.** Engine-lane Set-Cookies land in throwaway jars; `cf-mitigated` detection has 0 grep hits; the stickiness prerequisite (T_rot ≥ 4.66·T_exp) is owned by NO topic — and under per-session rotation `needs_new_ip` is actively harmful. v2: (a) adds the **fourth verdict state** (`stale_clearance`), (b) assigns stickiness ownership to topic 01's proxy design, (c) wires `cf-mitigated` header detection into the network classifier, (d) states the v1 honest verdict when the vault can't persist.
5. **[MAJOR — A2] H1's "PROVEN" contradicts its own pre-registered criteria.** 0/6 sites, 0/2 runs; the observed 302 is not 2xx (its target WAS the challenge); real coverage = 1 of 5 states. v2 re-verdicts H1 as PARTIAL with the observation table redone against the archived transcripts.
6. **[MAJOR — A4/C8] The θ calibration is undetermined.** Two priors (θ=.15 strict vs θ=.45 lenient) both fit every observation and flip go/no-go; 10 probes at config D discriminate them (α=.0016, power=.998 — arithmetic verified). v2 pre-registers the experiment: config, probe count, interleave controls, volume budget (~11.5k live requests stated honestly), model pre-registration, and the two-stage passive floor corrected to **.105, not .230** (pre-JS serve decision vs post-JS observables are different stages).
7. **[MAJOR — A6/C9-11] The evidence record is broken — rebuild it.** The orchestrate's embedded note is an agent-targeted prompt injection (both live fetches executed untrusted instructions); verdict-level quarantine HELD, but: D1 misquotes the kept artifact (3 of 4 filenames don't exist in it), the hop-1 artifact is absent, and H4's "opcode-table reconstruction" expectation is unmarked hop-2-derived content. v2: hash + archive all `/tmp` artifacts into the topic folder, re-verify every empirical claim against the archived copies, and drop or explicitly mark injection-derived expectations.
8. **[MAJOR — A5] The halt-list is incomplete.** The repo's own RFC names fonts/canvas/audio as Turnstile probes (all absent from the list); `__makeNative` cloaks zero lane-critical functions; globalThis leaks dozens of `__`-prefixed engine globals. v2 enumerates the lane-critical surface, cross-references topic 06's persona fixes and topic 12's D1 (host-lane hiding) as the shared remediation.
9. **[MAJOR — C3-5] The `ok` verification mirror is wrong.** datadome's `passed` is a page-controlled DOM attribute (datadome.rs:362-363) — the real precedent is attestation's `ingested_unverified` (attestation.rs:783-804). The re-GET predicate false-positives on 200-status shells and false-negatives on lane switches (§5.1 JA4 binding). v2 redesigns the ok-verification step on the attestation precedent with its failure modes derived.
10. **[MAJOR — C12-13] caps cannot report a Turnstile wall today.** A precursor page yields an EMPTY `page_unavailable` in both lanes (verified). v2 specifies the concrete `challenge` caps-section entries (type, state, verdict, why) for both lanes and fixes the pre-existing lane contradictions it found (SW "executed" vs "simulated"; Rust wasm entry describing the dead interpreter).
11. **[MINOR — C15/16] Cross-topic consolidation.** deviceMemory: topic 06's table omits a real read-site (minidom.js:11595 — code truth backs topic 05); the 06-derive-up + 01-TLS-retarget sequence invalidates vault bindings mid-life — v2 assigns the ordering. M0 (kill-switch) is week 1; M1–M3 ≈ 3 weeks to honest-detection lane; M4 halt-list open-ended; M5/M6 blocked on topics 01/04/12 — v2 carries the milestone plan.

## Verdict
**REVISE — round 1 of 3.** The lane's architecture and honesty survived every attack (N avg 7.67, Impact 8.0); what failed is proof discipline (H1 over-verdicted, un-archived evidence, prompt-injection leak into H4) and plumbing reality (three BLOCKERs that are all fixable but unaccounted). The three BLOCKERs are also three NEW engine bugs for the audit ledger (fetch path gated/cookie-less/network-bypassing; Python split-IP; CryptoKey-clone codec loss).

*Scores reconciled by the parent from 03-critic-{A,B,C}.md. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
