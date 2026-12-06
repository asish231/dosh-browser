# Scores — 10-agent-memory-semantic-query (v1 → verdict)

**Stage:** S4 SCORE | **Parent-reconciled** from critic A (adversarial), B (feasibility), C (spec/rules).

## Dimension table (critic inputs, 0–10)

| Dimension | A | B | C | Avg |
|---|---|---|---|---|
| Evidence | 7 | 8 | 9 | 8.00 |
| Feasibility | 7 | 6 | 8 | 7.00 |
| Impact | 8 | 8 | 8 | 8.00 |
| Novelty/Honesty | 7 | 8 | 8 | 7.67 |
| Risk-fit | 6 | 6 | 8 | 6.67 |
| **Critic total** | **7.0** | **7.2** | **8.2** | — |

**Overall: 7.47 → REVISE** (threshold 8.0; round-1 of 3).

## What survives (carries to v2 unchanged)
- The core recommendation (BM25 over ACD blocks) survived everything critic A threw at it — and the adversarial page *reinforces* BM25-over-substring (substring returns junk only, missing the honest block entirely).
- The INT8-embedding rejection (independently verified 3×: 613 quantized weights, no text pathway).
- The BM25 math itself (re-implemented independently by A, exact to 4dp).
- The 1,616× idle-vs-wake arithmetic and the wake-path's region-scoped cursor requirement.
- The H5 INT8 rejection, the three-surface persistence enumeration, and the pinned-test regression claim (extended to the Rust lane by A).

## Revision directives (v2 MUST address all)

1. **[BLOCKER — B1] Persistence wiring is broken in the production launch path.** `session.py:293-298` creates `DoshShell(self)` with NO database argument — under the loom daemon each session's shell store is still `:memory:`; only the registry's checkpoint ShellStore persists (loom.py:87-91). The "loom daemon OR `WR_SESSION_DB`" disjunction is half-wrong. v2 enumerates the 7 surfaces that must change (schema block, session/loom wiring, cli flag, db-command reach, WAL/busy_timeout, Rust mirror) and refuses/marks `ephemeral` memory honestly (reuse the `persistent_workspace` flag, shell.py:615).
2. **[MAJOR — A1] The adversarial page beats all 4 binding rules.** Junk (keyword-list widget 11.08, stuffed H1 10.11) beats the honest block (3.81) by 2.65–2.91× with all 4 rules applied — the "bounded" claim was true single-term only. v2 adds the derived 5th rule (query-term compression ratio: spam 0.20–0.5 vs honest 0.028, with a length floor) and ships the SEO adversarial fixture as a regression test.
3. **[MAJOR — A2] Stemming hole.** Exact-form tokenization makes honest inflected prose unreachable ("returns"/"refunds are processed") in both modes (honest 0.67 vs junk 6.35). v2 commits to a light stemmer (suffix-s class — from-scratch, no dependency) or documents the honesty limit in the disclosure.
4. **[MAJOR — A5/B2] Hash churn + region keying.** Locator-in-hash verified at a SECOND site (acd.py:399-402) plus a Rust mirror, both missed; nav/footer blocks never exist (SKIP_TAGS filters them pre-hash); `cluster_id` declared but never assigned; K=2 leak is pigeonhole certainty. v2 adopts the locator-free `text_hash` column (S_text=0.90 vs S_content=0.36 at ρ=0.6) with the per-origin + text-hash multiset + document-position band signature critic B derived.
5. **[MAJOR — B3/A6] Six ranked-query sites, not three — and two lanes already diverge.** The proposed "shell.py query command" does not exist (76 commands enumerated); the loom bridge's `browser_query` → `call_tool("query")` errors today. `browser_query` is dual-lane with its own Rust test, two dispatch surfaces, a duplicated tool declaration — a Python-only `rank` flag silently degrades the Rust lane, and the lanes already diverge (Python strips the needle, Rust doesn't). Real index math: 194 blocks/site → 19,400/100 sites, ~16–21 MB, 1–4 ms/term — hand-rolled postings suffice; FTS5 verified present in BOTH lanes (SQLite 3.53.4) so the hedge is obsolete. v2 specs the dual-lane surface and the unified needle handling.
6. **[MAJOR — B4] The wake channel is unbudgeted.** The daemon has no push channel (ops are ping/list/attach/detach/command only); daemon sessions are profile-less so context-pinned monitors need new plumbing. v2 carries critic B's 4-cell degradation matrix and the `ephemeral` marking fix.
7. **[MAJOR — C4] `memory.forget` over-promises erasure.** Append-only ledgers (skillion_audit, loom journal — no DELETE path), `state_snapshots` holds the forgotten origin's full HTML, cost_ledger, profile files, and already-delivered wake payloads. v2 ships the "persists" enumeration or renames the operation (`memory.detach`) honestly.
8. **[MAJOR — C1] Mode mapping is decorative.** `control_identities→mode 2` contradicts the map's own definitions (mode 2 is a read-crawl); `site_regions→mode 3` cites the DOM lane mode 3 skips; nothing maps to mode 6 (the map's own Agent Memory row is modes 4&6). v2 re-runs the mapping against the map's workload table.
9. **[MAJOR — C2] The "semantic" naming blur.** BM25 delivers the map's EDIT mechanism (keyword expansion) but not the ADD outcome ("by meaning") — "semantic" may name the aspiration but no shipped surface; the ADD row must be marked PARTIAL. v2 specs the three disclosure surfaces (tool description tools.py:701, inline payload notes shell.py:1052-1057, caps shell.py:1284-1356) with per-hit score/term decomposition and the caps by-meaning gap row.
10. **[MAJOR — C7/A6] Token model corrected + topic-04 schema precondition.** The design carries {idle: 0, wake: 60} — never 50 (the map's "~50" is misattributed to idle polls which cost 0); there is NO cost breakeven, only a latency budget (Poisson-corrected T_B is monotone in t). Monitors ship `context=(profile, partition)` + cursor-reset-on-change or topic 04 landing later manufactures the 7,780-token false wake.
11. **[MINOR — A3/A4/B-attacks] Arithmetic hygiene:** P_leak values wrong for K≥10 (exact enumeration: 0.0856/0.000985 vs 0.1936/0.0024); the 3.68/1.02 dup-terms example has unstated inputs (reproducible version: nav 4.25 > help 3.99); the real intra-page length bias is 3.61–3.84× (not 2.3–6.2× — the 500-token articles ACD never produces); Rule 1 guards a corpus member `build_acd` cannot emit (0 empty blocks in 194); the scale-mixed "3.9×" label; the unexplained 67 bytes in the map's champion claim (route to the docs topic).

## Verdict
**REVISE — round 1 of 3.** The core engine choice held under adversarial fire (Impact 8.0 across critics); the failures are wiring reality (the in-memory production store is a BLOCKER), adversarial ranking rules, dual-lane drift, and disclosure completeness. The persistence wiring and the SEO adversarial fixture are the two must-ship items.

*Scores reconciled by the parent from 03-critic-{A,B,C}.md. Next: 05-revision.md → re-enter S2 (research pass v2) → fresh critic round.*
