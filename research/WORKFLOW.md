# DOSH Research Program — Workflow Architecture

**Version:** 1.1 (upgradeable mid-flight — changes logged in §8)
**Purpose:** Loop-deep research on every issue found by the 2026-11-29 audit, run by agent swarms, with proposals → proofs → adversarial critique → scoring → revision loops, all artifacts as durable markdown.

---

## 1. Directory contract

```
research/
  WORKFLOW.md          ← this file (the loop architecture)
  STATUS.md            ← LIVE dashboard (updated every wave)
  TOPICS.md            ← topic index: priority, status, scores, verdicts
  topics/
    NN-short-name/
      00-brief.md      ← problem statement + audit evidence base (immutable seed)
      01-proposal.md   ← proposer: internal reasoning first, then ≥3 hypotheses
      02-research.md   ← researcher: prove/disprove each hypothesis w/ code + spec + math evidence
      03-critic-A.md   ← critic A (adversarial: counterexamples, edge cases)
      03-critic-B.md   ← critic B (feasibility: complexity, hidden costs, repo integration)
      03-critic-C.md   ← critic C (spec/rules: W3C/RFC honesty, no-Chromium, security)
      04-scores.md     ← scoring pass (rubric §5) + verdict + revision directives
      05-revision.md   ← revision analysis (v2 hypotheses; loop back to 02)
      ...
      final.md         ← ACCEPTED solution (score ≥ 8.0): design doc ready to implement
      graveyard.md     ← rejected hypotheses + cause of death (never deleted)
```

## 2. The loop (per topic)

```
        ┌─────────────────────────────────────────────────────┐
        ▼                                                     │
  [S1 PROPOSE]  proposer child → 01-proposal.md               │
        ▼                                                     │
  [S2 PROVE]    researcher child → 02-research.md              │
        ▼                                                     │
  [S3 CRITIQUE] 3 critic children (parallel) → 03-critic-{A,B,C}.md
        ▼                                                     │
  [S4 SCORE]    parent reconciles → 04-scores.md              │
        ▼                                                     │
   score ≥ 8.0 ──yes──▶ [S6 ACCEPT] final.md + TOPICS.md ✓    │
        │no                                                 │
  [S5 REVISE]   reviser child reads all artifacts → 05-revision.md ──┘
```

- Loop cap: **3 revision rounds** per topic per wave; a topic scoring < 8.0 after round 3 goes to `graveyard.md` with full post-mortem and is re-seeded in a later wave with a fresh hypothesis class (never silently dropped).
- Discoveries: any agent may record a finding that invalidates or supersedes the current hypothesis class in its file under `## Discovery`. The parent promotes discoveries to new topics in TOPICS.md ("if you find something even better, continue with it").

## 3. Stage roles (child-agent briefs)

- **PROPOSER** — Writes `01-proposal.md`. MANDATORY structure:
  1. `## Internal reasoning` — think first: what does the audit evidence actually imply, what are the trade-off dimensions, what would a naive solution get wrong, what does THIS repo's architecture reward?
  2. `## Hypotheses` — ≥3 (H1, H2, H3…) each with: mechanism, predicted outcome, feasibility estimate, what evidence would prove/disprove it, math where applicable (derivations, complexity bounds, entropy calculations — worked, not asserted).
  3. `## Rejection candidates` — hypotheses the proposer itself suspects are weak, and why they still deserve testing.
- **RESEARCHER** — Writes `02-research.md`. For each hypothesis: verdict `PROVEN | DISPROVEN | UNCERTAIN` with evidence from (a) the actual repo code (grep + targeted reads, file:line), (b) specs/standards where relevant (W3C CSS/WHATWG/RFC), (c) worked math where applicable. MUST attempt to disprove, not confirm. Records code under `## Discovery`.
- **CRITIC A (adversarial)** — Attack the research: find counterexamples, edge cases, unstated assumptions, cases where the proposal breaks real sites. Every attack must cite `02-research.md` or the codebase.
- **CRITIC B (feasibility)** — Attack the engineering: complexity, hidden costs, integration risks in THIS repo (which files change, what tests exist, what breaks), maintenance load, perf.
- **CRITIC C (spec/rules)** — Attack conformance: W3C/WHATWG/RFC correctness, project rules (no Chromium/CDP anywhere, honesty rules — no fake success, no spoofed trusted events), security side-effects.
- **REVISER** — Reads 01+02+03+04; writes `05-revision.md` with v2 hypotheses that answer every critic, re-enters loop at S2.

## 4. Evidence rules

1. No claim without evidence: `file:line`, spec section, or worked math.
2. Code truth wins over docs (the audit proved docs drift).
3. Grep-first reading strategy; never read a >100KB file linearly (child-budget discipline).
4. Read-only on the repo EXCEPT the topic's own research folder.
5. Math must be derived, never asserted ("prove it" — show the derivation, define terms, state assumptions).

## 5. Scoring rubric (0–10 each, threshold: average ≥ 8.0)

| Dimension | Question |
|---|---|
| Evidence (E) | Are claims backed by file:line/spec/derivation? Would an implementer trust it? |
| Feasibility (F) | Can THIS repo implement it without breaking contracts? Is the complexity honestly bounded? |
| Impact (I) | Does it move the audit's Tier-0/1/2 goals? How many site classes / task classes unlock? |
| Novelty/Honesty (N) | Is it actually better than the obvious approach? Does it preserve the project's honesty rules? |
| Risk-fit (R) | Regression risk, security side-effects, lane-divergence risk addressed? |

Verdicts: `ACCEPT` (avg ≥ 8.0) → `final.md`; `REVISE` (6.0–7.9) → revision loop; `REJECT` (< 6.0) → graveyard with post-mortem.

## 6. Wave plan (topics seeded from the audit)

- **Wave 1:** 01-tls-fingerprint-parity, 02-css-cascade-engine, 03-pixel-raster-pipeline
- **Wave 2:** 04-cookie-origin-isolation, 05-cloudflare-turnstile-lane, 06-persona-coherence, 07-navigation-wall-budget
- **Wave 3:** 08-skillion-proc-hardening, 09-parallel-tab-execution, 10-agent-memory-semantic-query, 11-image-subresource-loading, 12-human-handshake-sidecar
- **Wave 4+:** discoveries from any topic + leftovers + implementation-readiness checks.

## 7. Live status

`STATUS.md` is updated by the parent after every stage transition and at every wave boundary. Format: timestamped state table per topic (stage, scores, verdict, next action).

## 8. Upgrade log

- v1.0 — initial architecture (5 stages, 3 critics, 8.0 threshold).
- v1.1 — added: loop cap (3 rounds → graveyard+reseed), Discovery promotion policy, math-must-be-derived rule.
