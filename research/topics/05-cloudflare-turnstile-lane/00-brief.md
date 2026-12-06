# Brief 05 — Cloudflare/Turnstile Native Protocol Lane

## Problem
`docs/SITE-SWEEP-LIMITATIONS.md` Tier 1: "❌ No native solver exists" — Cloudflare-fronted sites (StackOverflow 403 "Just a moment...") are unreachable; the project's own 16-site sweep had 6/16 blocked by bot walls. The proven playbook exists in-repo: reCAPTCHA v2 was solved via the **HTTP protocol lane** (`engine/captcha.py`: anchor → api2/reload protobuf → payload → per-tile classification → userverify), and DataDome via a native Rust detector + Bézier slider (`datadome.rs`, 559 lines, honest verdicts `ok | needs_human | needs_new_ip`). Turnstile has no lane at all.

## Evidence base
- reCAPTCHA v2 protocol solver verified end-to-end live (AKTU ERP login → portal redirect; token presence reported, never echoed).
- DataDome: child-frame slider only; main-frame interstitials still block (`docs/SITE-SWEEP-LIMITATIONS.md` build order lists a protocol-lane rewrite).
- Anti-bot spec: `docs/DOSH-ANTI-BOT-PREVENTION-AND-ATTESTATION-SPEC.md` designs PST (RFC 9577 Private State Tokens), a clearance cookie vault, and the human-handshake checkpoint protocol — but the visible-UI sidecar (topic 12) is missing, so hard challenges still deadlock the agent.
- Honest weight model (ANBC RFC §5): IP/ASN reputation ~35%, warmed identity ~30%, environment fidelity ~25%, TLS ~10% — TLS parity alone (topic 01) is necessary but not sufficient; this lane must compose with proxies (topic 01) and persona coherence (topic 06).
- Project rule: no external browser — the solver must be protocol-level (fetch/parse/classify/dispatch through the owned transport), like reCAPTCHA v2.

## What the research must answer
1. **Turnstile surface mapping:** what are the actual wire artifacts today — the challenge page (JS-only interstitial), `/cdn-cgi/challenge-platform/` script flows, the `cf-chl-*` cookies (`cf_clearance` semantics — expiry, IP binding), the managed/invisible/interactive modes? What is empirically observable vs what must be inferred? Design the observation harness first: fetch a Cloudflare-protected page through the owned transport, capture the ledger, and map the challenge handshake states. HONESTY: the research must separate (a) passive conformance (right TLS/persona/headers → no challenge at all), (b) solvable-by-protocol (proof-of-work + telemetry replay class), (c) human-required (interactive Turnstile) → yields `human_handshake_required` verdict + sidecar handoff (topic 12).
2. **Proof-of-work lane:** Turnstile's JS does PoW; research what's known about the PoW format from public research material (research_repos/ has reference material — cite what's actually there, verify claims, don't fabricate), and whether a native PoW executor in the engine lane is honest/inventable. If the in-VM channel declines (like reCAPTCHA's botguard widget did), what's the protocol fallback?
3. **`cf_clearance` lifecycle:** the vault design (attestation.rs already has a clearance-cookie vault) — IP binding means proxy stability is a precondition; derive the invalidation model (when does clearance die?).
4. **Verdict contract:** the reCAPTCHA-style honest verdicts (`ok | needs_human | needs_new_ip` — prove each is derivable from observable state, not guessed).
5. **Math/derivation required:** PoW difficulty/expected-time arithmetic (if the format is confirmable — derive expected attempts given difficulty d, else mark UNCERTAIN honestly); expected passive-clear rate as a function of (TLS parity, IP class, persona coherence) — build the probability model from the ANBC weight table and show the composition, stating assumptions explicitly.

## Success looks like
A staged lane design: (0) observation harness + ledger states, (1) passive-conformance composition with topics 01/06, (2) PoW executor feasibility (or honest infeasibility → graveyard entry with evidence), (3) clearance vault integration, (4) verdict contract + sidecar handoff — each stage with its own honest caps-manifest disclosure and test plan. Research that cannot confirm a mechanism must say so and route around it, never fake it.
