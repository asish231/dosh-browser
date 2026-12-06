# Brief 10 — Agent Memory & Semantic Query

## Problem
The capability map names agent memory, cross-session site knowledge, workflow learning, and semantic search as P0-P3 differentiators — all unbuilt. Today's `browser_query` is substring-only (grep-verified against the map's own admission). Scheduled re-visits with diff-only deltas, "50-token idle polling" monitoring, and change predicates are promised in modes 4/5 but don't exist. The substrate exists: ACD 2.0 block projections (content-addressed, diff-first reading with `read diff=true`), the SQLite state DB (`state_snapshots`, unified history+cookies+storage+ledger), the Skills registry (SHA-256 pinned), the mutation stream (`watch`), and the site-as-SDK compiler (`sdk.compile/list/call`).

## Evidence base
- ACD blocks are content-addressed (block hashes power `read diff=true` — Phase 5 evidence).
- `state.snapshot/diff/rollback` is value-free structural diff (both lanes).
- Skillion KV store exists (`skillion_kv` SQLite) with an append-only audit ledger.
- Neural: an INT8 SIMD champion model exists (`champion_model.json`, ~98KB) — grep what it classifies (interactivity classification per the README story); a local embedding lane could ride the same substrate or stay pure math (hashing trick) — project rule: no external API dependency is preferred for browser ops, but LLM-companion APIs exist (`webresearch/models.py` registry).
- Storage events, IndexedDB (S10), and the replay engine (S7) exist.

## What the research must answer
1. **Memory model:** what does the agent remember across sessions? Propose the schema: per-origin site knowledge (block-hash signatures of stable regions: nav/footer/boilerplate), per-control identity (content-addressed refs already exist — `identity.rs`), flow knowledge (login sequences as skills — auto-generation from causal traces exists as an idea in the map), query-relevance feedback. Derive what each memory type is FOR (task classes from the capability map's 9 modes).
2. **Semantic query without a model dependency (math, worked):** the constraint is honesty + no external API for browser ops. Options to compare with derivations: (a) lexical scoring: BM25 over ACD blocks — derive IDF/TF arithmetic on a worked example, show the ranking; (b) hashing-trick embeddings (feature hashing to k dims, cosine similarity — derive the math and the collision bound with k=2^16 over a 10k-term vocabulary using the standard ε-collision probability argument); (c) the INT8 model extended to embeddings (is that honest to claim? verify what the champion model actually is — read its JSON header); (d) optional LLM-companion rerank (explicitly off by default). Recommend ONE default with the derivation that justifies it.
3. **Monitoring/scheduled re-visit:** the "50-token idle polling" promise — design: cron-ish scheduler (the cron tool pattern exists in the daemon? verify loom.py's event journal + TTL), fetch → ACD diff → change predicate → wake the agent ONLY on change (derive the token-cost arithmetic of idle polling vs the diff-wake design with real numbers: page tokens p, interval t, changes/week c).
4. **Privacy/honesty contract:** memory is inspectable/deletable (the state DB is already local SQLite); no cross-site secret leakage (topic 04 preconditions); disclosures in `caps`.
5. **Test plan:** deterministic memory tests (write site knowledge → re-visit → assert diff-only wake), BM25 ranking fixtures, semantic-query regression suite.

## Success looks like
The memory schema, the semantic-query math with a worked ranking example and a justified default, the monitoring design with token-cost arithmetic, the file/extension list (which existing module each piece grows from), and the test plan.
