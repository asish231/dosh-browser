# Critique C — agent-memory-semantic-query (v1)

Critic C (spec/rules/honesty). Scope of this pass: conformance of the H2 table→mode mapping against the capability map's own mode definitions; the honesty contract for ranked query (naming, disclosure surfaces, the BM25-vs-"semantic" line); `memory.forget` vs the append-only stores; the H5 INT8 rejection and the rerank key's home; the false-wake arithmetic and the topic-04 ordering constraint; and the 50-token doc promise after measurement. Every attack cites 01-proposal.md, 02-research.md, or code I read/grepped myself this turn; all arithmetic re-executed independently (see Verification trail).

---

## Attacks

### Attack 1 — H2's table→mode mapping is decorative where it is right and wrong where it is load-bearing (MAJOR)

**Claim under attack.** 01-proposal.md H2: "each derived from a task mode in the capability map's task table (`docs/AGENTIC-NATIVE-CAPABILITY-MAP.md:19-30`, 12 numbered modes — the brief's '9 modes' undercounts)", with per-table FOR-mappings: `control_identities` "**FOR:** modes 2/4 — replay workflows across site versions"; `site_regions` "**FOR:** … mode 3 site-as-SDK (region signature = page template ⇒ stable endpoint binding)"; `query_feedback` "**FOR:** all modes".

**The attack.** The FOR-derivation was supposed to be the brief's Q1 deliverable ("Derive what each memory type is FOR (task classes from the capability map's 9 modes)" — 00-brief.md, "What the research must answer" §1). It is not derived from the map at all:

- **Mode 2 is a read-mode; control identities are act-artifacts.** The map defines mode 2 (Research instrument) as "Breadth-first crawl of 50–5,000 pages; dedup, source graphs, citation tables" with implications "parallel tabs, content fingerprinting, incremental extraction, per-site cost accounting" (map:21). Nothing in that definition — or in the map's §1.3 workload row "Research & intel → 1, 2, 5" (map:62) — involves acting on interactive controls. The map's own workload table puts control/form work in "**Form automation → 1, 4, 6**" (map:63). `control_identities` (successful action→outcome pairs) belongs to modes 1/4/6, not 2. (Memory_blocks' cite of mode 2 — "research instrument recall" — IS supported: dedup/incremental extraction are mode-2 implications; that mapping survives.)
- **Mode 3 is defined as the DOM-skipping lane; `site_regions` is a DOM lane.** The map defines mode 3 as discovering XHR endpoints "and call them **directly** with session cookies — **skipping the DOM entirely**" (map:22), with endpoint discovery from the network ledger. Claiming ACD region hashes anchor "stable endpoint binding" cites the exact lane mode 3 bypasses. At most a region signature can *verify* that a template change invalidated an endpoint binding — a post-hoc use the map never states.
- **The map's own Agent Memory row says modes 4 AND 6; the proposal maps nothing to mode 6.** Map §6 P2 #13: "Agent Memory — persistent cross-session learning (modes 4, 6)". Mode 6 (execution sandbox: agent-written `dosh.find(label)/dosh.act(ref)` code, map:24) is the mode that most needs persistent control identity and self-healing refs — the natural home for `control_identities` — and it never appears. The mapping simultaneously over-claims (modes 2, 3) and under-claims (mode 6; and mode 14, which the proposal's own caps-disclosure serves but never names).
- **`query_feedback` → "all modes" maps to nothing.** No mode definition or §1.3 workload row mentions relevance feedback. The proposal's own rejection-candidates section suspects the table is weak; an honest FOR would say "no mode requires this; speculative", not "all modes".
- **The mode-count drift is the symptom.** Brief said 9 modes; proposal said "12 numbered modes"; the map's §1.1 heading says "twelve-plus"; the table has 14 rows; 02-research.md Discovery 4 corrected to 14 — **but the research did not re-run the H2 FOR-mapping against the 14 modes**, so every error above survives into v2 unchallenged.

**Evidence.** map:19-32 (mode table, 14 rows), map:62-63 (workload rows), map §6 P2 #13 (modes 4, 6), map:22 (mode 3 "skipping the DOM entirely"); 01-proposal.md H2 table list; 02-research.md Discovery 4 (count corrected, mapping not re-derived).

**Severity: MAJOR.** The tables stand on their mechanisms, so this is not a redesign — but the brief's Q1 derivation is conformance cargo, and v2 must re-anchor each FOR to the map's actual definitions (control_identities → 1/4/6; site_regions → 5/1 with the mode-3 claim dropped or reworded as post-hoc verification; a mode-6 mapping added or its absence justified against the map's own P2 line).

---

### Attack 2 — H1's own heading calls BM25 a "semantic-query engine" — the exact blur its honesty paragraph disclaims (MAJOR)

**Claim under attack.** 01-proposal.md H1 heading: "**H1 — BM25 over ACD blocks is the correct default semantic-query engine (the ONE recommendation)**" — versus the same hypothesis' body: "The proposal claims 'ranked, field-aware, inspectable retrieval', **not** 'semantic understanding' — wording in docs and tool description must match."

**The attack.** The heading and the honesty paragraph contradict each other, and headings are what scanners, docs generators, and future implementers copy. BM25 is lexical term statistics: the research's own M1 shows an absent term contributes exactly 0 and the real-page check returns **0 hits for "pricing"** on test1.html — a by-meaning system would not zero out on a synonym-bearing page. If v2 carries the H1 heading into any shipped surface, the tool is labeled semantic while delivering term overlap — the fake-success class the project rules forbid.

**Where the line is (the honest position, derived):** the map itself is split, and that split defines the line. The map's ADD row promises the outcome — "Semantic search | Query ACD blocks **by meaning**, not just substring (embeddings or keyword expansion)" (map §3.3, ~:165 area) — while its EDIT row prescribes the mechanism — "browser_query | Substring match on ACD blocks | Add semantic search (**keyword expansion, field-aware queries**)" (map:165). BM25 + a shipped inspectable synonym table + field-aware boosts delivers the EDIT row's mechanism exactly; it does **not** deliver the ADD row's outcome. Therefore: the topic slug and goal may say "semantic" (aspiration); **no shipped surface may** — tool description, result payload, `caps`, docs must all say "lexical BM25 ranking (keyword expansion, field-aware)" — and the map's ADD row must be re-labeled PARTIAL/OPEN with by-meaning query listed as a disclosed gap (see Attack 3 for the exact row). Calling the shipped thing "semantic search" without that gap row is the project-rules violation; shipping BM25 with accurate labels is honest partial delivery.

**Evidence.** 01-proposal.md H1 heading vs body; 02-research.md H1/M1 (absent term contributes 0; "pricing" → 0 BM25 hits, 0 substring hits on the real fixture); map §3.3 ADD row vs map:165 EDIT row.

**Severity: MAJOR** (wording is the honesty contract here; cheap to fix, but must be made binding in v2 — the H1 heading must be rewritten to "ranked lexical query engine").

---

### Attack 3 — The disclosure design is under-specified relative to the repo's own disclosure pattern: what the agent SEES in a ranked result is undesigned (MAJOR)

**Claim under attack.** 01-proposal.md H1: "wording in docs and tool description must match" (that is the entire payload-level disclosure spec); H2: "`caps` output gains a `memory` section disclosing what is remembered, since when, and whether the optional LLM rerank is enabled." 02-research.md H1 adds four binding implementation rules — none of which is a disclosure rule.

**The attack.** The repo has three established disclosure surfaces, each with a concrete precedent this design must extend, and none is specified in either artifact:

1. **The tool description names the mechanism.** `browser_query` today: "Retrieve matching ACD blocks from the current page **by substring**" (`webresearch/tools.py:701-703`). The ranked extension's description must say: "ranked by BM25 (lexical term statistics, not embeddings/meaning; substring behavior unchanged when rank is unset)".
2. **Payload notes state limits inline.** `read diff=true` returns: "unhashed blocks are always returned (unchangedness cannot be proven for them)" (`webresearch/shell.py:1052-1057`); `screenshot` returns "approximate SVG layout diagram … not pixel-faithful" (`shell.py:1372-1375`). The ranked result's equivalent must be designed — what the agent sees per hit and in the envelope: per-hit `{id, score, matched_terms}` (the proposal grants per-term decomposition only to cross-session mode — per-page mode gets no decomposition spec), plus an envelope note: "ranking=lexical-bm25; scores are term-overlap statistics, not semantic similarity; empty result = no term overlap (reported, never fuzzed)" — the latter phrasing already matches the repo's error contract (`slice_acd` "unknown id is an ERROR, never a silent fallback", `acd.py:623-627`).
3. **`caps` is a truthful manifest: available items cite evidence, unavailable items state why, closing with "this is not a claim of completeness"** (`shell.py:1284-1287` comment "Truthful manifest (re-audit)"; `:1354-1356` note). The memory section must therefore include a gap row in the repo's own shape: `{"capability": "by-meaning (semantic) query", "status": "unavailable", "reason": "no local text model — champion INT8 MLP is a 32→16→5 interactivity classifier with no text input; LLM rerank exists but is off by default"}` — plus the persistence preconditions the research demands (loom/`WR_SESSION_DB`, else cross-session silently no-ops; 02-research.md Discovery 2/counterexample 8). A `caps` memory section without the gap row over-claims by omission — exactly what the manifest's own comment forbids.

**Evidence.** tools.py:701-703; shell.py:1052-1057, 1284-1287, 1354-1356, 1372-1375; acd.py:623-627; 01-proposal.md H1 (wording sentence), H2 (caps sentence); 02-research.md H1 four rules (no disclosure rule).

**Severity: MAJOR.** The brief's Q4 makes the honesty contract a deliverable; "the docs must match" is an intention, not a design. v2 must specify the tool description, the result envelope note, the per-hit decomposition, and the caps rows verbatim.

---

### Attack 4 — `memory.forget` over-promises erasure: references and full content persist in append-only and blob stores the agent cannot even manually purge (MAJOR — BLOCKER if shipped as written)

**Claim under attack.** 01-proposal.md H2 privacy paragraph: "deletion is a real command (`memory.forget origin=...` → honest row-count report, never a silent purge)"; brief Q4: "memory is inspectable/deletable."

**The attack.** A row-count report over the five memory tables is not erasure. Verified persistence that survives any memory-table purge:

1. **`skillion_audit` is append-only by construction** — schema `dosh-browser-core/src/shell.rs:173-181` (id, timestamp, skillion_name, runner_kind, origin, caps_used, fuel_used, bytes_out, verdict, error); the only write is the INSERT at `skillion.rs:708`; `grep "DELETE FROM skillion_audit"` across both lanes → **no hits**. A forgotten flow/skillion leaves {name, origin, caps, verdict, error} rows behind forever.
2. **`sessions_journal` (loom journal) is insert-only** — `webresearch/loom_journal.py:14-37` (INSERT only; no DELETE path anywhere), recording session ids and payloads on attach/detach (`loom.py:408-414`).
3. **The agent cannot purge either even manually** — the `db` command is read-only behind an authorizer allowing only SELECT/READ/FUNCTION/RECURSIVE and denying everything else (`shell.py:270-283`). There is no tool-surface delete path for these ledgers at any privilege the agent holds.
4. **`state_snapshots` blobs hold the forgotten origin's FULL content** — html, cookies, storage, history, ledger per snapshot (`shell.py:164-169`); `checkpoint` likewise persists "DOM tree, storage, history, cookies" (`shell.py:62`). This is content, not metadata: the page the user asked to forget is still on disk, verbatim.
5. **`cost_ledger` keeps per-origin rows** (tokens_in/out, timestamp, origin-indexed; `shell.py:174-181`).
6. **Profile files persist per profile** — cookies.json, storage.json, profile.sqlite (`profile.py:92-95`), the last already carrying a `partition_key` column (`profile.py:121,129`).
7. **Wake payloads already delivered to the agent's transcript** are outside the browser's reach entirely — no browser-side command can un-send them.

**The honest disclosure to derive (v2 must adopt one):** `memory.forget`'s response must be a per-table row-count report **plus a mandatory "persists" enumeration** naming classes (1)-(7) — e.g. `"deleted": {...counts per table}, "persists": {"skillion_audit": "append-only run records (name/origin/verdict)", "sessions_journal": "append-only session events", "state_snapshots/checkpoints": "full content blobs — purge is a separate state.* decision", "cost_ledger": "per-origin token accounting", "profile files": "cookies/storage", "delivered wake payloads": "outside browser reach"}` — **or** the command must explicitly scope itself ("memory tables and flow skills only; snapshots and profiles unaffected — see state.snapshot/skill.delete") with the same enumeration in `caps`. Note `skill.delete` exists (`shell.py:776-778`), so flows-as-skills CAN be deleted; what cannot be deleted is every reference to them. As written, a user who runs `memory.forget`, reads "12 rows deleted", and reasonably concludes the origin is forgotten has been told a falsehood by omission — a fake-success command.

**Evidence.** shell.rs:173-181; skillion.rs:708; loom_journal.py:14-37; shell.py:270-283 (read-only authorizer), :164-169 (snapshot blobs), :174-181 (cost ledger), :62 (checkpoint), :776-778 (skill.delete); profile.py:92-95, 121, 129; greps for DELETE on audit/journal tables → absent.

**Severity: MAJOR — BLOCKER if v2 ships `memory.forget` without the persists-enumeration.** Privacy is H2's own declared risk surface; right-to-erasure semantics must be scoped honestly before any code is written.

---

### Attack 5 — The rerank lane's "off by default" is asserted, not enforced; the key's home must be pinned and negative-tested (MINOR)

**Claim under attack.** 01-proposal.md H1: "per the project rule it must be **off by default** and explicitly disclosed in `caps` when enabled"; H5: "registry: `webresearch/settings.py:1` 'LLM provider + model registry' — the brief's `webresearch/models.py` path does not exist; drift noted."

**The attack.** Both artifacts commit to off-by-default and disclosure, and the drift note is correct (verified: `webresearch/models.py` does not exist; `settings.py:1-68` holds FAMILIES/MODELS/BY_ID/ALIASES/`DEFAULT_MODEL = "glm-4.7-flash"`). What is missing is enforcement: v2 must (a) name the key's home — a `RERANK` entry resolving through the existing `MODELS`/`BY_ID` registry in settings.py, with absent/None = disabled; (b) add a **negative test** asserting zero external API calls from `browser_query` when the key is unset — otherwise a later refactor can flip the default silently and the honesty claim drifts with no failing signal; (c) put the enabled/disabled + model id in the `caps` memory row. This matters doubly because the project rule keeps browser ops off external APIs: an unguarded path where a browser op calls an LLM is a rules violation waiting for a refactor.

**Evidence.** settings.py:1-68 (registry structure read this turn); `ls webresearch/models.py` → missing; 01-proposal.md H1/H5.

**Severity: MINOR** (the commitment exists in both artifacts; the gap is the enforcement design, cheap to close).

---

### Attack 6 — The 7,780-token false-wake is real, but "~3.9× the naive full read" is scale-mixed against a baseline the research itself rejects (MINOR)

**Claim under attack.** 02-research.md H2 (topic-04 interaction 2) and Counterexample 6: "one context-mismatch wake = 20 + 40×194 = **7,780 tokens** — ~3.9× the naive full read (2,000)."

**The attack.** The arithmetic reproduces exactly (I re-ran it: 20 + 40×194 = 7,780; 7,780/2,000 = 3.89). The **label** is wrong by the research's own M2 grounding: 2,000 tokens is **one default `read` call** (limit=50, `shell.py:970-976`), while the full page on the same fixture is ≈4,924 text tokens (≈8,000 across ~4 calls) — 02-research.md M2 says precisely this ("p=2,000 is one-read-scale, conservative against full-page 5-8k"). Against the honest full-read baseline, the context-mismatch wake is ~1.0-1.6× a full read. The honest framing: on a context-mismatch poll, the diff-wake mechanism delivers **nothing** versus naive polling (the wake payload IS the whole page in wake format) **and** raises a false change alarm. That framing fully preserves the design conclusion (pinned context + explicit cursor reset are mandatory) while removing a multiple that will not survive scrutiny. v2 must restate it.

**Evidence.** 02-research.md M2 vs Counterexample 6 (internal inconsistency); shell.py:970-976; my re-execution (7,780 / 3.89 reproduced).

**Severity: MINOR** (presentation; the ordering constraint it feeds — Attack 7 — is unaffected).

---

### Attack 7 — The topic-04 ordering constraint is measured but never stated: not a build-blocker, but a hard schema precondition on the `monitors` table (MAJOR)

**Claim under attack.** 02-research.md H2 interaction 2: "The `monitors` table must pin its fetch context (profile/partition) and treat a context change as an explicit cursor reset, not a change event. The proposal's `(origin, url)` keying does not carry this — amendment required."

**The attack.** Correct as far as it goes — but neither artifact states the cross-topic ordering constraint that the 7,780-token measurement implies, and the wave plan (WORKFLOW.md §6: topic 04 in wave 2, topic 10 in wave 3) needs it stated. Verified current state: the **Python lane already has the double-keyed partition model** (topic 04's own proposal: "partition.py already implements the double-keyed `(top_site, frame_origin)` model … `partition.py:13-41, 99-106`"; topic 04 is at proposal stage only — no 02-research, no final), and `profile.sqlite`'s cookies table **already carries a `partition_key` column** (`profile.py:121,129`, added via ALTER). The **Rust lane has no partitioning at all** ("one global jar shared by all tabs/runtimes", topic 04 H4). Therefore:

- Topic 04 is **NOT a hard precondition for building the monitor lane**: pinned context is expressible today (profile identity +, in the Python lane, the partition).
- Topic 04's **key shape IS a hard schema precondition**: the `monitors` table must ship with `context = (profile_id, partition)` columns from day one — partition matching `(top_site, frame_origin)`, nullable until 04 lands in the Rust lane — plus the cursor-reset-on-context-change semantics. Ship 10 without them and let 04 land after → every monitored origin takes the measured 7,780-token false wake at least once (continuously on login-gated sites), plus a forced schema migration.
- Either landing order works **only if** the reset semantics exist first: if 04 lands after 10, its landing is a one-time *disclosed* cursor-reset wave (a reset event, not a change event, not a block dump); if 10 ships monitors without context columns, 04's landing becomes an *unattributed* false-wake storm — the exact defect the research measured.
- The runtime hard dependency: monitor correctness on authenticated pages requires pinned fetch context, which the Rust lane cannot yet express; the monitor lane must therefore pin profile identity now, reserve the partition column, and record the cross-topic note in TOPICS.md so 04's final key shape is checked against the monitors schema before either merges.

**Evidence.** research/topics/04-cookie-origin-isolation/01-proposal.md:22, 104-107 (proposal-stage, key shape); profile.py:121,129 (partition_key column exists); 02-research.md interaction 2 + Counterexample 6 (7,780, reproduced); WORKFLOW.md §6 (wave order).

**Severity: MAJOR.** A cross-topic contract that must be written into v2 and TOPICS.md; otherwise the wave plan manufactures the measured defect.

---

### Attack 8 — After measurement, the map's "50-token idle poll" matches NO operating point — and the current diff-read implementation makes the agent-initiated idle poll ≥18× the promise (MAJOR; doc drift to route to the docs topic)

**Claim under attack.** Map:23 (mode 5 row): "diff-first reading projection so an idle poll costs ~50 tokens, not 2,000"; map §5.6 invention row: "Idle polling drops from ~2,000 tokens/page to ~50"; 02-research.md M2: "k=1 → 60 (not 50 — slip)".

**The attack.** The research caught the k=1 slip, but the deeper finding — which neither artifact has — is that "50" corresponds to **no** measured operating point, in either direction:

1. **Daemon design (H3): an idle poll costs 0 LLM tokens** — the hash comparison is browser-side; nothing reaches the LLM. Better than promised.
2. **Change wake at k=1: 60 tokens** (20 framing + 40 block) — the formula's own output; worse than promised by 20% (research's Error 1, reproduced).
3. **The map's literal reading — agent-initiated diff-first reading (`read diff=true since_hashes=[...]`) — costs ≥18× the promise in the CURRENT implementation.** The diff envelope echoes the full cursor: `cursor_hashes` is built from **every** current block before filtering (`shell.py:1000-1002`) and returned as `diff.cursor` (`shell.py:1045-1052`), so an idle poll on test1-scale returns 194 content hashes × 16 hex chars each (`acd.py:114-122`, sha256[:16]) ≈ 3,686 chars ≈ **≥920 tokens at a conservative 4 chars/token** (hex tokenizes worse; plausibly 1.2-1.7k) — for a poll whose payload should be "nothing changed". The map's 50-token promise is not achievable through the existing `read` response shape at all; only the daemon design (idle = 0) delivers the economics, and then the honest number for an idle poll is 0, not 50.

**The doc drift to flag for the docs topic:** the map's mode-5 row and the Diff-first-reading invention row must be replaced by the checkable formula the research derived: "idle polls: 0 LLM tokens (daemon-side hash compare; monitors run only under the loom daemon); change wakes: 20 + 40·|changed ∩ watched| tokens (60 at k=1); requires region-scoped cursors + dynamic-hash exclusion + min-k noise threshold — ordinary dynamic content otherwise inflates weekly cost 49-56× (10,290-11,760 tokens/wk at 3 toggling blocks)". This is WORKFLOW evidence rule 2 in action (code truth wins over docs; the audit proved docs drift) — and the map's number was this topic's seed evidence, so leaving it unmeasured in the doc recreates the drift class the whole program exists to fix. Route to the docs/implementation-readiness topic in TOPICS.md.

**Evidence.** map:23 + §5.6 row; shell.py:1000-1002, 1045-1052 (cursor echo — read this turn); acd.py:114-122 (16-hex hashes); 02-research.md M2/counterexample 7; my re-execution (921.5-token conservative floor = 18.4× the promise; noise inflation 10,290-11,760 reproduced).

**Severity: MAJOR.**

---

### Attack 9 — The map's "684-byte" champion claim stays uncorrected: 613 quantized values verified, 67-71 bytes unexplained — same drift class as Attack 8 (MINOR)

**Claim under attack.** Map §10: "Champion Neural Model: 684-byte INT8 Quantized MLP (32→16→5)"; 01-proposal.md H5 / 02-research.md H5: 613 quantized values (+4 scale floats = 617), "flag, don't guess."

**The attack.** Flagging without guessing was the honest call — but nobody routed the fix, so the map still carries a byte count matching no derivable total. My independent JSON walk this turn: `weights.net.0.weight_q` = 512 ints, `net.0.bias_q` = 16, `net.2.weight_q` = 80, `net.2.bias_q` = 5 → **613** quantized values; plus 4 scale floats (weight_scale/bias_scale per layer, f64 in the file) → 617-645 B depending on scale width; 684 − 617 = **67 B unexplained**. The docs topic must correct or annotate the §10 row ("613 INT8 weights verified; 684 provenance unknown") — the identical remediation as Attack 8: measured-false numbers do not get to stay in the spec document.

**Evidence.** dosh-browser-core/src/champion_model.json (keys walked programmatically: family MLP, config hidden [16]/relu/lr 0.005/epochs 25, weight arrays 512/16/80/5, 4 scales, 100 test samples x:[32 floats]); neural.rs:35 ("32 -> 16 (ReLU) -> 5 (Softmax)"); map §10 tail.

**Severity: MINOR.**

---

## What survives

What I tried to break and could not:

1. **H1's BM25 math and default.** I re-implemented the worked example independently (Lucene IDF, k₁=1.2, b=0.75): `price alert` → [0.1335, **1.2413**, 0.1211], `price drop` → [0.1335, **0.1487**, 0.1211] — exact match to 4 dp with both the proposal and the research. The four binding rules are each forced by a constructed counterexample I could not refute (empty-block IDF pumping 0.1335→0.3567; query-as-list ranking flip 3.68 vs 1.02; label-vs-article avgdl mixture 2.30-6.15×; empty-result honesty). The H4 dominance argument reproduces (218× storage inversion at n=10k; σ ≤ 0.0039; signed hashing estimates the same lexical inner product BM25 computes exactly). I attacked the **name** (Attack 2) and the **disclosure** (Attack 3), not the math — the math holds.
2. **H5's rejection.** Independently verified by direct inspection: family MLP, hidden [16], ReLU, INT8-quantized (512/16/80/5), 100 test samples of x:[32 floats]→y:int, consumer `predict_interactivity` "32 -> 16 (ReLU) -> 5 (Softmax)" (neural.rs:35), features = 32 numeric DOM-node scalars. No text input, no vocabulary, 5-dim class output — the champion cannot embed text, and the rejection is the honest call. The proposed residual role (act-intent boost surfacing the EXISTING interactivity classification) smuggles in no new model claim.
3. **H3's arithmetic and conclusion.** Every number reproduces exactly: 339,360 / 210 / 1,616× / 113,120 per change; Poisson-corrected wakes 2.97/wk (t=1h) and 0.104/wk → T_B=7.3 at the claimed t*=1,616h (so diff-wake is ~28.9× cheaper there — the presentation error is real, the conclusion is *strengthened*); noise inflation 147-168 wakes/wk → 10,290-11,760 tokens/wk (49-56× the 210 promise); P_leak(≥3-of-5, K=2) = **1.0000** (pigeonhole — exact enumeration confirms: 5 draws over 2 values force a ≥3 majority). Diff-wake weakly dominates at every interval; region-scoped cursors + dynamic-hash exclusion + min-k noise thresholds are load-bearing, not add-ons.
4. **The substrate and regression claims.** `query_acd` is substring-only AND pinned by existing tests (tests/test_acd.py:47-56: exact hit count + type; :110-113: multi-word "Choose name") — read myself — so the default-off `rank` flag is indeed the only safe extension path. The `db` command's read-only authorizer (shell.py:270-283), `skill.delete` (shell.py:776-778), the snapshot/ledger schema blocks (shell.py:164-181), and the in-memory default ("Default stays in-memory", shell.py:461-463 — read myself) all confirm the research's persistence-precondition finding: without loom/`WR_SESSION_DB`, cross-session memory silently no-ops, and that dependency belongs in `caps`.
5. **The topic-04 interaction analysis.** Benign-direction conclusion (origin-keyed memory tables align with partition isolation; no schema conflict) is sound; the real interaction is the monitor fetch context, whose fix I sharpened in Attack 7 rather than refuted.

---

## Scoring inputs

| Dimension | Score | One-line justification |
|---|---|---|
| Evidence (E) | 9 | Nearly every load-bearing claim is file:line- or derivation-backed; I re-ran the BM25 example, token model, churn/noise, and P_leak numbers and reproduced all to stated precision; deductions: the scale-mixed 3.9× (Attack 6) and the missed cursor-echo measurement (Attack 8). |
| Feasibility (F) | 8 | All claimed substrates verified to exist (loop, store, diff cursors, skill.delete, read-only db, registry); nothing blocks, but the disclosure surfaces (Attack 3), forget scope (Attack 4), and monitor context columns (Attack 7) must be specified before build. |
| Impact (I) | 8 | Unlocks ranked query + cross-session memory + monitoring for the modes that actually need them (1/2/4/5); the mode-mapping drift (Attack 1) overstates mode coverage (2/3 forced, 6 missing) but the delivered capability set is real. |
| Novelty/Honesty (N) | 8 | Outstanding honesty posture in the large (H5 rejected by inspection, H4 offered up for sacrifice, limitations disclosed) — but the H1 heading blur (Attack 2), the under-specified disclosure contract (Attack 3), and forget's erasure over-promise (Attack 4) are honesty gaps v1 must close to stay on the right side of its own rules. |
| Risk-fit (R) | 8 | Privacy surface addressed in principle; regression risk properly bounded (default-off flag, pinned tests); residual risks are the un-enforced rerank default (Attack 5) and the un-routed doc drift (Attacks 8-9) — the map's 50-token and 684-byte rows are measured-false and must be fixed in the docs topic, not left as spec. |

---

## Verification trail

Checks performed this turn (all mine; greps + ≤60-line reads, no file read linearly):

1. Read in full: 00-brief.md, 01-proposal.md, 02-research.md; docs/AGENTIC-NATIVE-CAPABILITY-MAP.md (397 lines, in 5 slices) — mode table :19-32 (14 rows), §1.3 workload rows :62-76, §3.3 ADD/§4 EDIT rows ~:165, §5.6 inventions ~:236-245, §6 P2 #13 ~:270, §10 champion claim :397.
2. tools.py:699-712 — `browser_query` description "by substring" (disclosure precedent 1). session.py:2277-2283 — query delegation.
3. shell.py:270-283 — `db` read-only authorizer (SELECT/READ/FUNCTION/RECURSIVE only); :164-181 — state_snapshots blob schema + cost_ledger (origin-indexed); :62-67 — command descriptions incl. checkpoint/skill.delete; :776-778 — `skill.delete` DELETE FROM skills; :985-1062 — diff read: cursor built from all blocks (:1000-1002), envelope `"cursor": cursor_hashes` + honesty note (:1045-1057); :1282-1365 — caps truthful manifest (evidence/reason rows, "not a claim of completeness" note); :1372-1375 — screenshot not-pixel-faithful note; :449-470 — DoshShell in-memory default.
4. loom_journal.py:1-45 — sessions_journal insert-only schema; loom.py:400-420 — attach/detach journaling (best-effort), :285-300 — evict filter. Greps: `DELETE FROM skillion_audit|DELETE FROM sessions_journal` across both lanes → **no hits** (append-only confirmed).
5. shell.rs:165-200 — skillion_audit/skillion_kv/sdk_endpoints/cost_ledger schema; skillion.rs:700-735 — the only audit write (INSERT), list_audit read path.
6. settings.py:1-120 — LLM registry structure (FAMILIES/MODELS/BY_ID/ALIASES/DEFAULT_MODEL="glm-4.7-flash"/PRICING); `webresearch/models.py` → does not exist.
7. profile.py:88-140 — profile.sqlite cookies table with `partition_key` column (ALTER-added), storage keyed (origin, key); profile files cookies.json/storage.json.
8. tests/test_acd.py:47-56, 110-113 — existing pins on query_acd (exact count/type; multi-word substring).
9. acd.py:114-122 — content_hash = sha256(type:locator:text+rows)[:16] (16 hex chars — basis of the cursor-echo cost); champion_model.json walked programmatically (family MLP; hidden [16]; relu; weight_q 512/16/80/5 = 613; 4 scales; 100 samples x:[32]); neural.rs:25-45 — "32 -> 16 (ReLU) -> 5 (Softmax)".
10. research/topics/04-cookie-origin-isolation/ — only 00-brief/01-proposal exist; H4 key shape `(top_site, frame_origin)` read at :22, 104-107.
11. Arithmetic re-executed in-sandbox this turn: false wake 20+40×194 = **7,780** (3.89× one default read); k=1 wake = **60**; T_A=**339,360**, T_B=**210**, ratio **1,616×**; Poisson-corrected wakes 2.97/wk (t=1h), 0.104/wk → T_B=**7.3** (t=1,616h; 28.9× cheaper); noise wakes 147-168/wk → **10,290-11,760** (49-56× promise); P_leak exact enumeration K=2 → **1.0000**, K=3 → **0.6296**; champion bytes 613 (+4 scales = 617; map's 684 → 67 B unexplained); BM25 worked example → [0.1335, 1.2413, 0.1211] / [0.1335, 0.1487, 0.1211] exact; cursor echo 194×19 chars ≈ 3,686 chars ≈ ≥920 tokens (≥18.4× the promised 50).

**Bottom line for the scorer.** Nothing here refutes the recommended default (BM25 + hash-keyed memory + diff-wake monitor) — the math survives adversarial re-derivation. What must change before build: the semantic-naming line made binding (Attack 2), the disclosure design specified to the repo's own pattern (Attack 3), forget scoped with a persists-enumeration or it becomes a BLOCKER (Attack 4), the monitors context columns + topic-04 ordering note written into TOPICS.md (Attack 7), and the map's measured-false numbers (50-token, 684-byte) routed to the docs topic (Attacks 8-9).
