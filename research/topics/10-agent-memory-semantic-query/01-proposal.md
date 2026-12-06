# Proposal — Agent Memory & Semantic Query (v1)

Topic: `10-agent-memory-semantic-query`. Stage: S1 PROPOSE. All file:line citations verified this turn (see §Verification trail). All arithmetic verified numerically before being written down.

---

## Internal reasoning

**What the audit evidence actually implies.** The gap is not "no memory substrate" — it is that four substrate pieces exist but are not connected into a memory *system*:

1. Every ACD block already carries a content hash (`content_hash`, sha256 of `type:locator:text`+rows, `webresearch/acd.py:114-122`; field at `webresearch/types.py:192`) and a rule-based category (`semantic_category`/`confidence` from `classify_node`, `webresearch/provenance.py:235` — hand-written decision logic, **not** the champion MLP).
2. `read` already supports diff-first reading keyed on a caller-supplied hash cursor (`webresearch/shell.py:990-1060`), with the repo's honesty rule baked in ("unhashed blocks are always returned (unchangedness cannot be proven for them)").
3. The SQLite state DB already persists full-state snapshots, checkpoints, skills (SHA-256 pinned, origin-scoped, `webresearch/shell.py:151,222-227`), SDK endpoints, cost ledger — but **no per-origin site-knowledge tables** (`webresearch/shell.py:164-169` is a blob-per-snapshot schema).
4. The daemon already runs a periodic asyncio loop (`SessionRegistry.start_eviction_loop(interval=60.0)`, `webresearch/loom.py:298`) with checkpoint-on-evict and a journal (`webresearch/loom.py:408-414`) — a scheduler heartbeat exists, but nothing schedules *re-visits*.

And the two consumer capabilities are unbuilt exactly as the capability map admits: `browser_query` is substring-only (`webresearch/acd.py:605-616`; the map's own row: "Substring match on ACD blocks | Add semantic search", `docs/AGENTIC-NATIVE-CAPABILITY-MAP.md:165`), and the monitor promise — "scheduled routines, change predicates, diff-first reading projection so an idle poll costs ~50 tokens, not 2,000" — is a TODO row (`docs/AGENTIC-NATIVE-CAPABILITY-MAP.md:23`).

**The critical honesty finding this turn.** The brief floated "an INT8-embedding lane could ride the champion model." I read the model's actual JSON header: `champion_model.json` (98,518 B) is `family: "MLP"`, INT8-quantized, architecture 32→16(ReLU)→5, with 100 test samples of `x: [32 floats] → y: int`. Its input is `extract_interactivity_features(node, flags)` — 32 numeric DOM-node features (`dosh-browser-core/src/neural.rs:105`); its consumer is `predict_interactivity` (`neural.rs:35`; Python mirror `webresearch/neural.py:82`). The capability map describes it accurately as a "684-byte INT8 Quantized MLP (32→16→5) detecting unsemantic interactive elements" (`AGENTIC-NATIVE-CAPABILITY-MAP.md:397`). **It has no text input, no vocabulary, and a 5-dim class output. It cannot embed text, and claiming it does would break the project's honesty rules.** The only honest roles for it in this topic are (a) leave it alone, (b) surface its existing interactivity classification as a ranking signal for "act-intent" queries — which is what it was built for. A real text-embedding lane is a new model + training + export format: a different project, out of scope.

**What a naive solution gets wrong.**
- *Naive semantic search = "add an embedding model."* In this repo that means either the champion MLP (dishonest, see above) or an external API (violates the "no external API dependency for browser ops" preference, `webresearch/settings.py` registry is for the LLM *companion*, not browser ops). Both are wrong. The right default must be pure local math whose every score decomposes into inspectable terms — matching the repo's existing honesty style (e.g., `slice_acd` refuses unknown ids rather than silently returning something: "An unknown id is an ERROR, never a silent fallback", `webresearch/acd.py:623-627`).
- *Naive monitoring = "wake the agent every hour to check the page."* That spends a full page read (p ≈ 2,000 tokens) per poll whether or not anything changed. The 1,616× arithmetic below shows how bad this is, and that the win comes from moving the *comparison* into the browser (hash cursor) and waking the LLM only on change — not from polling harder.
- *Naive memory = "store everything."* A full `state_snapshots` blob per visit is already possible; what's missing is *addressable* memory — per-origin, content-hash-keyed, queryable, deletable — because cross-session recall needs joins on stable identities, not blob replay.

**What THIS architecture rewards.** Content-addressed blocks are the natural join key for everything: stability detection (same hash across visits ⇒ unchanged region), diff cursors (hash set ⇒ wake-on-change), control re-identification (identity.rs's "content-addressed, structural invariant stable hashes for controls", `dosh-browser-core/src/identity.rs:5-6,25-40`), and BM25 postings keyed by block ref. The design below reuses one primitive — the block content hash — across all four memory types. It also keeps every new table in the existing local SQLite DB so the privacy contract is inherited (inspectable, deletable, local), and it grows existing modules rather than adding lanes (Python lane: `acd.py`, `shell.py`, `loom.py`; nothing new required in the Rust lane for v1).

---

## Hypotheses

### H1 — BM25 over ACD blocks is the correct default semantic-query engine (the ONE recommendation)

**Mechanism.** Extend `browser_query` with an optional `rank` flag (default `false` preserves today's exact substring behavior; `true` returns blocks scored by BM25 with field-aware boosts). Per-page corpus = the page's ACD blocks; a block's "document" is its text plus flattened `rows`. Cross-session corpus = persisted `memory_blocks` (H2). Field-aware boost multiplies the BM25 score by the block's existing rule-based `semantic_category` prior (ArticleBody/heading > Boilerplate for read-intent queries; the category is rule-based and its confidence is already carried on the block — disclosed, not pretended to be learned). Optional `intent=act` boosts blocks whose actions the champion MLP classifies as interactive (surface an existing, honest classification; no new model claims).

**Math — BM25 derivation, worked.** For corpus D = {d₁..d_N} (N blocks), query Q = {q₁..q_m} (lowercased whitespace terms after the same normalization `query_acd` already applies: `needle = term.lower().strip()`), BM25 is

  score(d, Q) = Σ_{qᵢ∈Q, f(qᵢ,d)>0} IDF(qᵢ) · [f(qᵢ,d)·(k₁+1)] / [f(qᵢ,d) + k₁·(1 − b + b·|d|/avgdl)]

- f(qᵢ,d) = in-block term frequency; |d| = block token count; avgdl = mean block length; k₁ = 1.2, b = 0.75 (Okapi defaults).
- IDF (Lucene variant, non-negative): IDF(qᵢ) = ln[(N − n(qᵢ) + 0.5)/(n(qᵢ) + 0.5) + 1], where n(qᵢ) = number of blocks containing qᵢ.
- **Why the TF term is bounded:** for fixed length, as f→∞ the TF component → (k₁+1) = 2.2; at f = k₁·(1 − b + b·|d|/avgdl) it equals exactly half its maximum. So a term repeated 50× cannot drown the rest of the query — unlike raw TF. Length normalization divides long blocks' scores (they dilute a single term match); b=0.75 is the standard compromise.

**Worked example (verified numerically).** Three mini-blocks:

- d₁ (|d₁|=8): `the price fell from 2400 to 1950 today`
- d₂ (|d₂|=6): `price alert set on this page`
- d₃ (|d₃|=10): `shipping and taxes are included in the price at checkout`

avgdl = (8+6+10)/3 = 8. Term stats: n(price)=3, n(alert)=1, n(drop)=0.

IDF(price) = ln[(3−3+0.5)/(3+0.5) + 1] = ln(1/7 + 1) = ln(8/7) ≈ **0.1335** (common term ⇒ low weight — honest limitation in tiny corpora; discrimination comes from rarer query terms).
IDF(alert) = ln[(3−1+0.5)/(1+0.5) + 1] = ln(5/3 + 1) = ln(8/3) ≈ **0.9808**.
IDF(drop) = ln[(3−0+0.5)/(0.5) + 1] = ln(8) ≈ 2.0794 — but f(drop,d)=0 ∀d, so it contributes 0. **A term absent from the corpus cannot rank anything; empty results must be reported explicitly, never papered over with fallback blocks** (the repo's own honesty rule, `acd.py:623-627`).

Length norms: norm(d) = 0.25 + 0.75·|d|/8 → d₁: 1.000, d₂: 0.8125, d₃: 1.1875.
TF component for "price" (f=1 everywhere): d₁: 2.2/(1+1.2·1.000) = 1.000; d₂: 2.2/(1+1.2·0.8125) = 2.2/1.975 ≈ 1.1139; d₃: 2.2/(1+1.2·1.1875) = 2.2/2.425 ≈ 0.9072.

Query "price drop": scores d₁ = 0.1335·1.000 = **0.1335**; d₂ = 0.1335·1.1139 ≈ **0.1487**; d₃ = 0.1335·0.9072 ≈ **0.1211**. Ranking: **d₂ > d₁ > d₃** — pure length normalization at work (short block wins, long block penalized).

Query "price alert": d₂ = (0.1335+0.9808)·1.1139 ≈ **1.2413**; d₁ = **0.1335**; d₃ ≈ **0.1211**. Ranking: **d₂ ≫ d₁ > d₃** — the rare term "alert" supplies nearly all discrimination (0.98 vs 0.13 IDF). This is the payoff over substring search: substring returns d₁, d₂, d₃ in document order for "price" with no way to pick; BM25 ranks by informativeness.

**Why BM25 beats the alternatives here (full comparison, since the brief demands honesty):**
- vs hashing-trick (H4): BM25 is exact (no collision noise), fully explainable term-by-term (honesty rule), needs no index at page scale (O(m·B) scan, B ≤ ~2,000 blocks ⇒ microseconds), and reuses block structure (type, rows, category). Hashing adds a σ ≤ 1/√k similarity error and 218× storage overhead at this vocab size (derivation in H4) while providing **zero additional semantics** — it is a compressed inner product of the same term counts. Same recall limits, more noise, more bytes. Dominated.
- vs INT8-embedding (H5): dishonest to claim; the model is an interactivity classifier. Disproven by inspection.
- vs LLM rerank: the only option that adds true semantics ("cost reduced" ≈ "price fell"), but it is an external-API call, so per the project rule it must be **off by default** and explicitly disclosed in `caps` when enabled. As a *rerank* (not first-stage retrieval) it is optional sugar, not infrastructure.
- BM25's own honest gap: it is still lexical. "Price drop" will not match "fell to 1950" unless a term overlaps. Mitigations that stay local and honest: (a) light synonym expansion from a small shipped table (inspectable), (b) field-aware boosts, (c) the agent iterates queries — which is exactly what an agent does with a cheap query tool. The proposal claims "ranked, field-aware, inspectable retrieval", **not** "semantic understanding" — wording in docs and tool description must match.

**Predicted outcome.** On a fixture suite of real pages, ranked mode reaches the target block in top-3 for ≥ 80% of term-matching queries where substring mode returns it anywhere in an unordered 40-block result; zero behavior change when `rank` is unset (regression-guarded). Cross-session mode: `browser_query` with `scope="memory"` answers "where did I see X" over visited pages.

**Feasibility.** Effort: LOW–MEDIUM. ~300–500 LOC in the Python lane (`webresearch/acd.py` scoring function + `webresearch/shell.py` query command extension + `webresearch/tools.py` schema + tests). No new dependencies (math.log). Cross-session index rides H2's tables; postings table `memory_postings(term, block_ref, tf)` with our own IDF (no FTS5 assumption — do not claim FTS5 without a compile-options check at runtime; fall back gracefully). Risk: LOW — additive flag, default path untouched.

**Evidence that would prove/disprove.** PROVEN if: (a) ranking fixtures reproduce hand-computed scores (the 3-doc example above becomes a unit test with exact expected values); (b) recall@k ≥ substring baseline on a 20-page fixture corpus; (c) no-change-when-unset regression test passes. DISPROVEN if real-page block-length distributions make b=0.75 length normalization rank boilerplate above content blocks on ≥ 20% of fixtures (would force category-prior retuning, not abandonment).

---

### H2 — Cross-session memory schema: content-hash-keyed, per-origin, in the existing SQLite DB

**Mechanism.** Grow the state DB (same `CREATE TABLE IF NOT EXISTS` pattern as `webresearch/shell.py:150-200`) with five per-origin tables, each derived from a task mode in the capability map's task table (`docs/AGENTIC-NATIVE-CAPABILITY-MAP.md:19-30`, 12 numbered modes — the brief's "9 modes" undercounts):

1. `site_regions(origin, region_kind, block_hashes_json, first_seen, last_seen)` — multisets of block content hashes for stable regions (nav/footer/boilerplate), auto-derived from repeated visits by hash stability. **FOR:** mode 5 monitoring (subtract stable regions from diffs ⇒ δ shrinks toward the 50-token promise); mode 1 task browser (strip known boilerplate from reading); mode 3 site-as-SDK (region signature = page template ⇒ stable endpoint binding).
2. `control_identities(origin, identity_hash, action, outcome_json, hits, misses)` — persist successful (action → outcome) pairs keyed by the *existing* content-addressed control hashes from `dosh-browser-core/src/identity.rs:25-40` (structural-invariant: survives cosmetic redesign; breaks honestly when the control genuinely changes). **FOR:** modes 2/4 — replay workflows across site versions without re-discovering controls; miss-count honesty (a ref that stopped matching is deleted, not silently kept).
3. `flows` — not a new table: parameterized skills on the **existing** `skills` registry (`webresearch/shell.py:151`, SHA-256 pinned, origin-scoped, versioned) + auto-generation from causal traces (mode 4's own TODO: "parameterized replay, per-step assertions, versioning"). **FOR:** mode 4 workflow engine.
4. `memory_blocks(id, origin, url, block_ref, content_hash, text, category, ts)` + `memory_postings(term, block_ref, tf)` + `memory_df(term, df)` — the cross-session BM25 corpus for H1. **FOR:** modes 1/2 ("where did I read that two days ago" without re-fetching; research instrument recall).
5. `query_feedback(query, block_ref, clicked, ts)` — post-query read/click signals for Rocchio-style reweighting (multiply-clicked blocks' terms' tf in future IDF/prior terms). **FOR:** all modes; cheapest learning loop available with zero model claims (it's arithmetic on observed feedback, fully inspectable).

**Privacy/honesty contract (brief Q4).** All tables live in the single local SQLite DB the agent can already inspect with the existing `db` command (`webresearch/shell.py:270` `def query(self, sql, ...)`) and snapshot with `state.snapshot`; deletion is a real command (`memory.forget origin=...` → honest row-count report, never a silent purge); every table is keyed by origin with **no cross-origin join in the default query path** (topic 04 preconditions); `caps` output gains a `memory` section disclosing what is remembered, since when, and whether the optional LLM rerank is enabled. No table stores secrets; flows-as-skills inherit the existing skills warrant/origin scoping (`shell.py:151` `warrant_expires`).

**Math — storage bound for the memory corpus.** A block averages ≤ 160 chars preview (the same bound `query_acd` previews use, `webresearch/acd.py:600`) ≈ 40 tokens ≈ 50 distinct terms. Per-block memory cost: row (≈ 200 B text + refs) + postings (50 terms × ~12 B row overhead ≈ 600 B). For a browsing week of P pages × B ≈ 120 blocks: 10,000 blocks ⇒ ≈ 8 MB SQLite — bounded and honest to disclose; with a per-origin cap (e.g., 5,000 blocks FIFO by last_seen) the bound is hard.

**Predicted outcome.** Second visit to a site: boilerplate regions recognized (hashes match ≥ 80% of prior visit's nav/footer blocks), control identity hits avoid re-discovery, and `browser_query scope="memory"` returns cross-session hits with per-term score decomposition.

**Feasibility.** Effort: MEDIUM. ~600–900 LOC: schema migration block in `shell.py` DB init, write hooks on navigation (populate memory_blocks), forget/list commands, tests. Risk: MEDIUM — the privacy surface is the risk, not the code; mitigations: origin-only keys, caps disclosure, and a test asserting no cross-origin leakage in query results.

**Evidence that would prove/disprove.** PROVEN by a deterministic test: visit page A (fixture), populate memory; new session; assert (a) stable-region hashes match, (b) memory query finds the block, (c) `memory.forget` removes it and the query then returns an explicit empty result. DISPROVEN if hash churn (dynamic content in "stable" regions, e.g., cart counts in a nav bar) makes region stability < 50% on real sites — would require stability to be *frequency-weighted* (hash present in ≥ 3 of last 5 visits ⇒ stable), a schema amendment, not a redesign.

---

### H3 — Diff-wake monitor daemon: scheduled re-visit with hash-cursor comparison; wake the LLM only on change

**Mechanism.** A `monitors(id, origin, url, interval_s, region_filter_json, cursor_hashes_json, predicate_json, last_checked, last_changed, enabled)` table + a scheduler task riding the daemon's existing 60-second asyncio loop (`webresearch/loom.py:298` `start_eviction_loop(interval=60.0)` — the loop exists; add one more periodic coroutine rather than a new lane). Each tick for a due monitor: headless fetch → ACD build → hash-set compare against `cursor_hashes` (exactly the `read since_hashes` semantics already implemented, `webresearch/shell.py:990-1060`) → evaluate change predicate over changed blocks only → if (changed ∧ predicate) wake the agent with the changed blocks and their ids; always update the cursor. Predicates stay tiny and local: `any_change`, `contains(term)`, `numeric_range(field, lo, hi)` on a watched block (price extraction from the watched block's rows/text). Unchanged polls never reach the LLM at all.

**Math — token-cost arithmetic (brief Q3, worked with the map's own numbers).** Let p = tokens for a full page read, t = poll interval (hours), c = changes/week, δ = tokens of a change report, o = fixed per-wake overhead (tool framing ≈ 20 tokens). Use the capability map's own figures (`AGENTIC-NATIVE-CAPABILITY-MAP.md:23`): p = 2,000, target δ = 50. Case: t = 1 h, c = 3.

- **Design A (naive idle polling — agent reads the page each poll):**
  T_A = (168/t)·(p + o) = 168 · 2,020 = **339,360 tokens/week**, to detect 3 changes. Cost per detected change ≈ 113,120 tokens.
- **Design B (diff-wake — LLM sees only change reports):**
  T_B = c·(δ + o) = 3 · 70 = **210 tokens/week**.
- **Ratio:** T_A/T_B = 168(p+o)/(t·c·(δ+o)) = 339,360/210 = **1,616×**. The saving decomposes into two multiplicative factors: the fraction of polls that see a change (c·t/168 = 3/168 ≈ 1.79%, a ~56× waste factor) and the read-vs-delta ratio (2,020/70 ≈ 28.9×).
- **Breakeven:** polling matches diff-wake only when (168/t)(p+o) = c(δ+o) ⇒ t* = 168(p+o)/(c(δ+o)) = 1,616 h ≈ **9.6 weeks**. Naive polling is worse unless you poll less often than once per 9.6 weeks — i.e., diff-wake wins for every practical configuration.
- **Honesty about what is saved:** diff-wake saves ~100% of *LLM tokens* on unchanged polls; it saves **0% of network fetches** (the daemon still downloads the page each tick — tokens ≠ bytes). Conditional GET/ETag can reduce fetches where sites support it, but that is an add-on, not the mechanism, and must not be claimed by default.

**Math — where the 50-token promise breaks, and the design consequence.** A change report costs ≈ o + 40·k tokens for k changed blocks (≈ 40 tokens per 160-char block preview + id). k=1 ⇒ 50 (the promise holds); k=3 ⇒ 130; k=50 ⇒ 2,010 — *a full-page redesign costs the same as a full read*. Therefore the promise is only achievable with **region-scoped cursors** (monitor the price block set, not the whole page) — which is why `region_filter_json` and H2's `site_regions` are load-bearing: stable regions subtracted from the cursor, watched region only in the wake payload. The design must state this bound in docs: "idle polls cost 0 tokens; change reports cost 20 + 40·|changed ∩ watched| tokens" — a checkable claim, not a vibe.

**Politeness/safety.** Monitors are origin-scoped; tick intervals minimum 15 min; robots/ToS respect inherited from the fetch lane; a monitor failure is reported (fetch error, CAPTCHA wall via existing `captcha()` detection) — never silently marked "unchanged" (a failed poll must not update the cursor, else changes are missed with a false "no change" record).

**Predicted outcome.** Fixture page changing on a schedule: with c=3 changes inserted across a week of 1-hour checks, the agent's total token spend for monitoring is ~210 tokens (assert in test by counting tool payloads), and every wake carries only changed blocks; a no-change week produces zero LLM-visible events.

**Feasibility.** Effort: MEDIUM. ~500-800 LOC: monitors table, scheduler coroutine in the daemon, predicate evaluation (pure functions over blocks), wake payload formatting, tests with a local fixture server (the repo already has `testhtml/`). Risk: MEDIUM — scheduler correctness (missed/duplicate wakes), and the fetch lane's bot handling on unattended polls (CAPTCHAs on scheduled visits are *expected* and must surface honestly, reusing existing captcha reporting rather than retrying aggressively).

**Evidence that would prove/disprove.** PROVEN by the deterministic fixture test above plus a ledger cross-check: `cost_ledger` (`webresearch/shell.py:176-181`) rows for the monitor week match the 210-token arithmetic within overhead tolerance. DISPROVEN if hash churn on real dynamic pages (timestamps, CSRF tokens in text, rotating "featured" regions) produces > 2 wakes/week on a "stable" page — would force noise-threshold predicates (min changed-block count or region-masked hash sets), an additive fix.

---

### H4 — Hashing-trick embeddings: dominated for ranking, retained only as a near-duplicate/stability signature

**Mechanism (as the brief asks, derived honestly).** Feature hashing maps each term t of a vocabulary V (|V| = n = 10,000) uniformly to one of k = 2¹⁶ = 65,536 buckets with a sign s(t) ∈ {−1,+1}. Block vector: φ_j(d) = Σ_{t: h(t)=j} s(t)·f(t,d) (sublinear-scaled tf). Similarity: cosine(φ(d₁), φ(d₂)).

**Derivation — unbiasedness.** With a shared hash function, t = t′ terms always land together and s(t)² = 1:
⟨φ(d₁),φ(d₂)⟩ = Σ_{t≠t′} f(t,d₁)f(t′,d₂)·s(t)s(t′)·1[h(t)=h(t′)] + Σ_t f(t,d₁)f(t,d₂).
The second sum is the exact raw inner product; the first has E = 0 because E[s(t)s(t′)] = 0 for t≠t′ (independent signs). So signed hashing is an **unbiased estimator of the lexical inner product** — note what that already tells us: it estimates the *same* lexical quantity BM25 computes exactly, with added noise.

**Derivation — the ε-collision bound (standard argument, worked).**
- Pairwise: P[h(t)=h(t′)] = 1/k for t≠t′.
- Expected colliding pairs in V: E = C(n,2)/k = n(n−1)/(2k) = (10⁴·9999)/2/65,536 = **762.9**. Birthday threshold n* = √(2k·ln2) ≈ **301**: above ~301 terms, collisions are a certainty. P(any collision) = 1 − e^(−762.9) ≈ **1.0**. So at 10k vocab in 2¹⁶ buckets the honest claim is *not* "no collisions" — it is "collisions are signed and cancel in expectation."
- Occupancy: expected distinct buckets filled = k(1−(1−1/k)ⁿ) ≈ k(1−e^(−n/k)) = 65,536·(1−e^(−0.1526)) ≈ **9,274** (14.2% of buckets). A random query term hits an occupied bucket with probability 1−e^(−n/k) ≈ **0.1415**.
- Similarity error: for unit-norm tf vectors x, y, Var[⟨φ(x),φ(y)⟩ − ⟨x,y⟩] ≤ Σ_{t≠t′} x_t²y_{t′}²/k = (‖x‖²‖y‖² − Σ_t x_t²y_t²)/k ≤ 1/k (2-wise-independent hash family, e.g., 64-bit multiply-shift — cross-pair covariances vanish). Hence σ ≤ 1/√k = 2⁻⁸ = **0.0039**, and Chebyshev: P(|error| > 0.05) ≤ 1/(k·0.05²) ≈ **0.61%**. So similarities are accurate to ±0.004 (1σ) — *if* cosine similarity of term counts is what you want.
- **Storage inversion (the decisive number for THIS repo):** a dense 2¹⁶-dim INT8 vector = 65,536 B/block. A sparse term list for a 60-term block ≈ 60×5 B = 300 B. The dense hash is **218× larger** than the sparse representation it approximates. The hashing trick's classic win is |V| ≫ k (millions of n-gram features); at n = 10k the argument runs **backwards**.

**Conclusion within H4:** for *ranking* (H1's job) hashing is strictly dominated — same lexical recall, plus σ≤0.004 noise, plus 218× storage, plus opaque scores. The only honest surviving use: a **fixed-width signature** φ(d) (at reduced k, e.g., 2⁸, with its own σ = 1/16 = 0.0625 — acceptable for near-duplicate *detection*, not ranking) for cheap "is this block near-identical to that stored block" checks in H2's region-stability logic where a 64-bit string hash is too brittle (small text edits) and full BM25 is overkill. Even that must be benchmarked against the simpler baseline: Jaccard over stored term sets (exact, sparse, trivially inspectable). **Prediction: the Jaccard baseline wins and hashing ships only if it beats it on the stability fixtures.**

**Feasibility.** Effort: LOW to implement (~150 LOC), LOW expected value. Risk: LOW (additive; nothing depends on it). **This hypothesis exists to be honestly tested and probably rejected** — that is itself evidence for H1 being the right default.

**Evidence that would prove/disprove.** PROVEN (as signature) if: near-duplicate detection on edited-block fixtures (≤ 20% token edits) achieves ≥ 95% detection at ≤ 5% false-positive rate while beating Jaccard on speed at equal accuracy. DISPROVEN (as ranker, expected) if ranked retrieval with hashed vectors underperforms exact BM25 recall@5 on the same fixtures — the collision/storage math predicts it will.

---

### H5 — "INT8 champion model extended to embeddings": DISPROVEN by inspection before any code is written

**Mechanism (the claim under test).** "The champion INT8 SIMD model could power a local embedding lane."

**Evidence (read this turn, not asserted).** `dosh-browser-core/src/champion_model.json` (98,518 B): `family: "MLP"`, `config.hidden: [16]`, ReLU, INT8-quantized weights (`net.0.weight_q`: 512 int values for 32→16, `net.2.weight_q`: 80 for 16→5, plus `*_raw` floats and `weight_scale`), and `test_samples: 100 × {x: [32 floats], y: int}`. Consumers: `predict_interactivity` (`dosh-browser-core/src/neural.rs:35`), features from `extract_interactivity_features(node, flags)` — 32 numeric DOM-node features (`neural.rs:105`); Python mirror `webresearch/neural.py:3,82,136`; bench binary `dosh-browser-core/src/bin/bench_champion.rs:29` ("The Champion Architecture: 32 -> 16 (ReLU) -> 5"). The capability map describes it accurately as "684-byte INT8 Quantized MLP (32→16→5) detecting unsemantic interactive elements" (`AGENTIC-NATIVE-CAPABILITY-MAP.md:397`). Honest discrepancy note: the *file* is 98.5 KB because it also ships raw float weights and 100 test samples; the INT8 parameter footprint is 512+16+80+5 = **613 quantized weights** (the map's "684-byte" claim is close but does not match the count I can verify — likely includes scale bytes; flag, don't guess).

**Verdict: DISPROVEN as an embedding source.** No text input path, no vocabulary, 5-dim class output. Extending it to text embeddings = training a new model (new architecture, new data, new export format) — a separate project; claiming the current one "embeds" would violate the honesty rules. Its legitimate role in this topic is fixed and small: (a) unchanged — it keeps classifying interactive elements for the action surface; (b) H1 may *surface* its existing interactivity classification as an act-intent ranking boost (using an existing capability, honestly labeled); (c) an *optional* LLM-companion embedding/rerank stays off by default and disclosed in `caps` when enabled (registry: `webresearch/settings.py:1` "LLM provider + model registry" — the brief's `webresearch/models.py` path does not exist; drift noted).

**Feasibility.** Effort: ZERO (no code; this is a scoping decision backed by evidence). Risk: ZERO — and *not* deciding this now is the real risk (a proposal that leaves the door open to "INT8 embeddings" invites a dishonest capability claim later).

**Evidence that would prove/disprove.** Already resolved by inspection (file header + both consumer modules). It would only reopen if someone trains and ships a genuine text-embedding export in the champion format — a future topic, not this one.

---

## Rejection candidates

- **H4 (hashing-trick signatures)** — I suspect it dies in research: the storage-inversion math (218× at n=10k) and the existence of exact sparse baselines (Jaccard, BM25) leave it little room. It stays in the proposal because (a) the brief explicitly demands the ε-collision derivation, and *someone must run the numbers honestly rather than wave at "embeddings"*; (b) if region-stability detection on real pages needs fuzzy matching at scale, the fixed-width signature has a real speed case; a cheap test settles it.
- **H2's `query_feedback` (relevance feedback)** — weakest piece of the schema: feedback loops can drift into "personalization" claims the system cannot honestly support (it is tf reweighting, not preference learning). It stays because it is opt-in arithmetic on observed events, tiny to build, and the researcher can cap it at "multiply term priors by observed click-through, decayed weekly" — or delete it if critics show it adds nothing over BM25 on fixtures.
- **H3's predicate DSL** — riskiest sub-piece of the strongest hypothesis: every predicate language grows. I keep it deliberately minimal (3 predicates, JSON, no expressions) and expect critics to attack scope creep; the fallback is `any_change` + term-contains only.
- **H1's category priors** — boosting by `semantic_category` imports the rule classifier's errors into ranking (it is honest but fallible: `classify_node` is a decision tree, `provenance.py:235`). If fixtures show Boilerplate-vs-ArticleBody mislabels hurting top-3, the priors drop to neutral and the boost becomes opt-in per query.

## Verification trail (checks performed this turn)

1. `webresearch/acd.py:605-616` — `query_acd`: substring match (`needle in hay`) over `block.text`+`rows`; no ranking. Confirms substring-only.
2. `webresearch/tools.py:699-712` — `browser_query` tool description "by substring". `webresearch/session.py:2278-2283` delegates to `query_acd`.
3. `docs/AGENTIC-NATIVE-CAPABILITY-MAP.md:165` — map's own admission; `:190` Agent Memory row (P0-class gap); `:22-23` modes 4/5 promises incl. "~50 tokens, not 2,000"; `:397` champion model description (32→16→5, interactivity).
4. `webresearch/acd.py:114-122` — block `content_hash` = sha256(`type:locator:text`+rows)[:16]; `webresearch/types.py:178-192` — `AcdBlock` fields incl. `semantic_category`, `confidence`, `content_hash`.
5. `webresearch/provenance.py:235-265` — `classify_node` is a hand-written decision tree ("Pure-Python decision logic matching Rust classifier.rs"), producing block `semantic_category` (`webresearch/acd.py:126-128`) — NOT the champion MLP.
6. `webresearch/shell.py:985-1060` — `read` with `diff=true` + `since_hashes`: hash-cursor diff-first reading; explicit "unhashed blocks are always returned (unchangedness cannot be proven for them)"; empty diff = "nothing changed" (no page resurrection).
7. `webresearch/shell.py:163-169` — `state_snapshots(id, created, tab_id, url, title, html, cookies, storage, history, ledger)` blob schema; same DB block also holds `checkpoints`, `skills` (:151: name, source, sha256, origins, allow_actions, version, warrant_expires), `sdk_endpoints`, `cost_ledger` (:176-181), research/checkpoint tables. **No per-origin knowledge or monitor tables exist** (grep for monitor|schedule|cron|revisit across `webresearch/shell.py` and `dosh-browser-core/src/shell.rs`: no hits).
8. `dosh-browser-core/src/champion_model.json` (98,518 B) — full structure walked: MLP, hidden [16], INT8 (`*_q` ints + `weight_scale`), 32→16→5, 100 test samples (x: 32 floats, y: int). `dosh-browser-core/src/neural.rs:35,105` — `predict_interactivity`, `extract_interactivity_features(node, flags)`. `dosh-browser-core/src/bin/bench_champion.rs:29-101`. `webresearch/neural.py:3,82,136` — Python mirror. Honest discrepancy: 613 quantized weights (512+16+80+5) vs map's "684-byte" claim.
9. `dosh-browser-core/src/skillion.rs:669-683` — `skillion_kv(skillion_name, key, value)` + audit ledger; `webresearch/shell.py:222-227` — skills SHA-256 pinning on save.
10. `webresearch/shell.py:1449-1478` — `watch`: MutationObserver drain, page-lifetime only (not a cross-session scheduler).
11. `webresearch/loom.py:65-81,298-302,408-414` — LRU+TTL registry, `start_eviction_loop(interval=60.0)`, journal recording. `webresearch/shell.py:270` — `db` command executes SQL (memory inspectability substrate).
12. `dosh-browser-core/src/identity.rs:5-6,25-40` — content-addressed, structural-invariant control hashes (sha256 over tag|role|name…).
13. `webresearch/settings.py:1,34-54` — LLM provider/model registry (brief said `webresearch/models.py`: file does not exist — drift recorded).
14. All arithmetic in H1/H3/H4 executed and cross-checked numerically before writing (BM25 scores 0.1335/0.1487/0.1211 and 1.2413; collision numbers 762.9/301/0.1415/0.0039/0.0061; token numbers 339,360/210/1,616×/1,616 h ≈ 9.6 wk; storage 65,536 B vs 300 B = 218×).

**Recommended default (single answer, as the brief demands):** **BM25 over ACD blocks (H1), persisted and joined through the content-hash memory schema (H2), with the diff-wake monitor (H3) consuming the same hash cursors.** Hashing-trick (H4) is retained only as a candidate signature to be tested against a sparse Jaccard baseline; the INT8-embedding claim (H5) is rejected as dishonest by inspection; the LLM rerank stays an explicitly-disclosed, off-by-default option.
