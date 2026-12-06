# Scores — 05-cloudflare-turnstile-lane (round 2 → verdict)

**Stage:** S4 SCORE, ROUND 2 | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules) round-2 critiques.

## Dimension table

| Dimension | A | B | C | Avg |
|---|---|---|---|---|
| Evidence | 8 | 7 | 8.5 | 7.83 |
| Feasibility | 8.5 | 7 | 8.5 | 8.00 |
| Impact | 8 | 8 | 8 | 8.00 |
| Novelty/Honesty | 8 | 7 | 7.5 | 7.50 |
| Risk-fit | 7.5 | 6 | 7.5 | 7.00 |
| **Critic total** | **8.0** | **7.2** | **8.0** | — |

**Overall: 7.73 → REVISE — ROUND 3 (final round before graveyard).** This is the strongest round-2 result in the program (A and C both at the accept line; the average is pulled by B's vault BLOCKER). All five MAJORs are one-round fixables gating experiments that haven't run yet.

## What survived round-2 attack (decisively)
- **11/11 round-1 directives ANSWERED-VERIFIED** (C's audit; every archive hash recomputed 7/7; every code site re-read).
- **M0 needs no plumbing — now triple-verified** (root-relative src confirmed in the archived shell; both lanes' drains confirmed at their sites; the load-event divergence honest for the bootstrap's cosmetic callback only).
- The codec-broken chain (with the scoped ~40-80 LoC fix breaking none of the 7 pinned tests); the ok-conjunct observability; the six-state shape; the archive/injection discipline; all three math corrections reproduce exactly on independent computation; the conflation check passes (the v2 never claims mock-pass == live-clearance).

## Round-3 directives (narrow — the last round)

1. **[BLOCKER — B4] Give the clearance vault a home.** `vault_status` has no home in any milestone; the v1 "mint-and-record" contradicts M6's placement; topic 04's record format has no egress-IP/JA4 field so the vault key can't live in the "thin adapter"; stale reasons are only partially observable (server-side exit-IP rotation is invisible). Round 3: design the vault store (its own table in the session store; key (origin, egress_ip, ja4_build, expiry) — C verified the keying carries these), assign it a milestone (M4.5), state the unobservable-rotation stale contract honestly, and land the topic-04 field-composition statement in BOTH topics' final artifacts.
2. **[MAJOR — C3] Verdict-table deflation.** 4 of 7 verdicts (H3/H4/H5/H6-v2) are flat PROVEN while their pre-registered prove criteria are unmet (no in-engine run, no PoW extraction, no vault write, no caps section exists) — the exact round-1 A2 pattern recurring at the label layer. Round 3: re-verdict them PARTIAL-PROVEN with the criteria restated as the milestone's exit condition.
3. **[MAJOR — C2] The reviser's §R4 honesty trail was false on arrival** (it claimed "math re-derived independently" for values not derivable from any documented calibration). Round 3: the verification trail states only what was actually re-derived; the researcher's in-round corrections get attributed to the researcher.
4. **[MAJOR — C4/B9] The calibration politeness envelope.** 9,240 live probes against six third-party fronts stated in volume but never in nature: quantified per-site caps (1 req/s — ~6.5 min/site at stated volumes), own-property-first staging for ALL protocol mechanics (only θ needs third parties), generated-traffic disclosure, abort reframed as target-protection, and the explicit unsigned-traffic statement.
5. **[MAJOR — A1/A2/A4] M0 harness rules.** The no-progress detector (the load-event stall is unobservable by error-based capture); the mock-sanity precondition (a 404ing mock is a silent no-op); the no-third-party-egress assertion needs deriving, not asserting (the orchestrate prelude seeds absolute third-party origins and the CSP allows challenges.cloudflare.com — the allowlist must default-deny in M0); the mock-artifact taxonomy (pre-register the class for mock-caused aborts).
6. **[MAJOR — C6] The crossOriginIsolated drift with topic 06** (05 says derive from COOP/COEP headers; 06 mandates honest false + halt-list residual — opposite values for a probe-critical field, and 05's one-liner would create a true∧no-SAB inconsistency). Round 3: adopt 06's honest-false position (06 owns the field); strike the derive-from-headers one-liner.
7. **[MINOR — C7/A6/A8] Vault wire-projection staleness** (binding enforced at mint/lookup only; the wire projection is origin-only — post-replay rotation serves mismatched clearance until the next verdict: disclose or fix); the ρ-exclusion folded into H3-v2's definition with a post-closure bucket; the D8(e) DataCloneError claim cited or dropped; the fix-then-replay order reconsidered (replay-first forfeits a free confirmation of the predicted codec halt — the kill-switch gets MORE evidence replaying the BROKEN codec first).

## Verdict
**REVISE — round 3 of 3 (final).** The architecture, evidence culture, and M0 design are accept-grade (two critics at 8.0); what remains is the vault store (the BLOCKER), label honesty (verdict deflation + the false trail), the probe protocol's ethics envelope, and one cross-topic field reconciliation. All are bounded text-and-schema fixes; none requires new experiments. If round 3 lands them, this topic ACCEPTs.

*Next: 08-revision-v2 (round-3 reviser) → 09-scores-v3 → ACCEPT (final.md) or graveyard.*
