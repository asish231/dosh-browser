# Critique A — Agent Memory & Semantic Query (v1)

Topic: `10-agent-memory-semantic-query`. Stage: S3 CRITIQUE (Critic A, adversarial). Every attack below cites `02-research.md`, `01-proposal.md`, or code verified by my own greps/reads this turn (file:line in §Verification trail); every number was recomputed with an independent BM25 implementation (Lucene IDF, k₁=1.2, b=0.75) and, where possible, against the real `build_acd` output of `testhtml/test1.html` run by me in the repo venv. Severity scale: BLOCKER / MAJOR / MINOR.

---

## Attacks

### Attack 1 — The four "binding" rules do not survive a real adversarial page: an SEO product-listing page ranks junk above the honest answer with ALL rules applied

**Claim under attack.** 02-research.md H1 verdict: "PROVEN (with 4 binding implementation rules) … edge cases … require rules the proposal omits but none refute the default"; and Counterexample 2: "Keyword-stuffed block beats honest blocks … **Bounded (never beats a genuine multi-term match: 0.59 < 2.29)**."

**The attack.** The research never built an adversarial *page* — its pathology tests insert single synthetic blocks into toy corpora. I built one: a realistic SEO'd product listing ("MegaTech Deals", 21 blocks modeled on the research's own fixture geometry), agent query `logitech wireless mouse price` (a mode-2/3 comparison-shopping task). Blocks: stuffed H1 ("Logitech Wireless Mouse Price – Logitech Wireless Mouse Price | Cheap Logitech Wireless Mouse Deals"), a "related searches" keyword-list table (5 rows, query term f=4–5), the honest answer (36 tokens: retailer price comparison $24.99/$27.50/$26.80, battery, dongle), 9 decorative star-rating blocks ("★ ★ ★ ★ ★ 4.5 out of 5"), and 12 honest filler blocks. **All four binding rules applied** (query as set; empty blocks excluded — there are none; per-page avgdl=11.57; non-empty result reported):

- b3 keyword-list widget: **11.08**
- b1 stuffed H1: **10.11**
- b4 honest answer: **3.81** — junk beats honest by **2.65–2.91×**, per-term TF 1.48 (f=3, len 15) vs 0.54 (f=1, len 36).

The "bounded" claim in Counterexample 2 is refuted as stated: 0.59 < 2.29 was a *single-term* comparison (stuffing vs a block that also matched `alert`). When the spam matches **all** query terms — which is what real SEO spam does — the stuffed block beats the genuine multi-term honest block outright (10.11 vs 3.81). Rule-by-rule on this page: **Rule 1** — nothing to exclude (see Attack 9: `build_acd` cannot emit empty/whitespace blocks), and the 9 decorative star blocks it does *not* exclude measurably inflate the junk/honest ratio (2.492 → 2.653, +6.5%) via uniform-additive IDF shift; **Rule 2** — orthogonal (no duplicate query terms); **Rule 3** — already applied (per-page avgdl is the only scope on a single page); the intra-page length bias is untouched (see Attack 4); **Rule 4** — orthogonal (result non-empty). **None of the four rules touches this page.** What would: a fifth rule keyed on query-term compression ratio max f(q)/|d| — measured: spam b1 0.20, b3 0.238, s1 0.214, s4 0.5 vs honest b4/s3 0.028 (a ≥0.12 threshold with a length floor ≥8 tokens demotes every spam block while sparing honest short headings like "Return Policy" (2 tokens, ratio 0.5) — the floor is load-bearing and its false-positive mode (legitimate keyword-dense catalog rows) must be tested, not assumed away).

**Evidence.** My computed scores above (independent implementation; texts in §Verification trail item 12); research rules quoted from 02-research.md H1 ("Binding implementation rules…"); engine parameters from 01-proposal.md H1; `query_acd` hay semantics from `webresearch/acd.py:610-616` (text + flattened rows — the keyword-list table's rows all count).

**Severity: MAJOR.** The BM25 default itself is *not* refuted — on this page ranked mode still surfaces the honest block at #3 while substring mode returns junk ONLY (`needle in hay` phrase match: hits = [b1, b3]; the honest block lacks the contiguous phrase) — but "PROVEN with 4 binding rules" is false as a sufficiency claim, and any doc text implying stuffing-robustness would be dishonest.

---

### Attack 2 — The exact-form tokenization hole: honest prose is unreachable for natural agent queries; spam is built of exact forms

**Claim under attack.** 01-proposal.md H1: terms are "lowercased whitespace terms after the same normalization `query_acd` already applies: `needle = term.lower().strip()`" — i.e., **no stemming**, with only an uncommitted aside ("light synonym expansion from a small shipped table") in the honest-gap paragraph; 02-research.md never tests morphology in any of its four pathologies.

**The attack.** A support/FAQ page (10 blocks) whose honest answer is naturally inflected — "We accept **returns** within 30 days of delivery for a full **refund** … **Refunds are processed** within 5 business days" — against a stuffed footer heading ("Return Policy – Refunds – Return Policy – Refund Policy – Easy Returns Guarantee") and a footer link table (Return Policy / Refund Policy / …). Query `return policy refund`: junk s4 = **6.35**, s1 = **5.42**; honest s3 = **0.67** (matches 1 of 3 terms — `refund` only; `returns`≠`return`, `refunds`≠`refund`, and `policy` never appears in honest prose). Junk beats honest by **8–9.5×**. Substring mode is no escape hatch: `return policy` → hits = [s1, s4] — **the honest answer is unreachable in both modes** unless the agent already knows to query "refund" or "30 days". This is structural, not incidental: SEO spam is *engineered exact-form keyword content*; honest editorial prose is inflected. A design with `.lower().strip()`-only normalization systematically prefers the adversary's register. The 4 binding rules are silent on it; the proposal's synonym-table mitigation never became a rule, a spec, or a coverage bound.

**Evidence.** Scores above (§Verification trail item 12); normalization spec quoted from 01-proposal.md H1; tokenization verified against `query_acd` (`webresearch/acd.py:606,614`).

**Severity: MAJOR.** The topic's own promise is "semantic query"; the docs must state "exact-form lexical match" as the contract and promote stemming/synonyms from aside to specified component with a stated coverage limit — or the tool description ("semantic content blocks", `dosh-browser-core/src/mcp.rs:142`) is itself an overclaim.

---

### Attack 3 — The duplicate-terms flip is a real agent failure mode (I reproduce it realistically), but the research's evidence for it is unverifiable and its named alternative does not exist

**Claim under attack.** 02-research.md Pathology 3: "query `price×7 + alert` as a list → d₁=3.68 > d₅=1.02 — the alert-only block that should dominate loses"; Rule 2: "Q is a set (**or Lucene-style occurrence normalization**)."

**The attack, three parts.**
(a) **The printed number is uncheckable.** The corpus behind 3.68/1.02 is never stated (no |d|, f, N, avgdl for d₁/d₅). I could not reproduce it under any stated parameterization (my stated 2-block corpus gives 4.40 vs 0.77). Under this program's evidence rules ("math must be derived — show the derivation, define terms"), a headline number whose inputs are unstated is a violation regardless of direction.
(b) **"Lucene-style occurrence normalization" is a fiction.** Lucene's standard query parser emits duplicate should-clauses for repeated terms whose scores **sum** — i.e., list semantics ×k, the exact behavior Rule 2 forbids. Dedupe (set semantics) is the only standard treatment; the rule should say so without the phantom alternative.
(c) **But the rule itself survives — with better evidence than the research gave.** Agents do repeat terms ("login login page"). Realistic 13-block page: bare `Login` nav heading (1 token), "Login or sign up…" (9 tokens), honest 24-token help block ("If the login page fails to load…"), 10 fillers. Query `login login page` **as list**: nav heading 4.25 > honest help 3.99 — the flip is real, top-1, on a plausible page, from a *2×* duplication (not 7×). **Deduped:** help 2.88 > nav 2.13. So Rule 2 is load-bearing precisely because agent query noise is real; it must be documented as a design choice ("query-term repetition carries no intent"), not derived as mathematically mandatory — and the research's own justification (7×, degenerate 2-block corpus, "should dominate" asserted) is the weakest form of the true argument.

**Evidence.** My computed scores (§Verification trail item 12); Rule 2 and Pathology 3 quoted from 02-research.md M1; Lucene behavior from its BooleanQuery should-clause scoring model (external, standard).

**Severity: MINOR** (the rule stands; the research's number, its alternative, and its framing do not).

---

### Attack 4 — Rule 3 does not fix the length-mixture bias for the very scope it was mandated for; the intra-page bias survives at 3.6–3.8× on the research's own fixture, and the 2.3–6.2× model uses a corpus shape ACD never produces

**Claim under attack.** 02-research.md Counterexample 5: "Cross-session avgdl mixture gives label-blocks a 2.3-6.2× advantage over article blocks for the same match — per-page/per-origin avgdl mandatory for `scope='memory'`"; Rule 3: "per-page (or per-origin) avgdl, never a global cross-site avgdl."

**The attack, three parts.**
(a) **The model geometry is fictional for ACD.** The derivation assumes labels |d|≈10 and articles |d|≈500 tokens. My independent `build_acd` run on the research's own fixture: token lengths mean **16.6**, median **10**, max **99** (min 1). A 500-token ACD block does not exist; the real spread is 10×, not 50×. (The two headline ratios do reproduce on the fictional corpus: I get exactly 2.295×/6.17× at φ=0.5/0.9.)
(b) **Rule 3 is internally contradictory for `scope='memory'`.** Cross-page ranking cannot use "per-page avgdl" as a corpus statistic (each block's page contributes its own scale; per-block-by-own-page is expressible via `memory_blocks.url`, but then it is a per-block normalization, not the rule as stated), and "per-origin" pooling reintroduces exactly the mixture the rule claims to eliminate — within one origin, nav tiles (~8–10 tokens) and article blocks (~99 tokens) share one avgdl.
(c) **The bias survives every proposed scope at real magnitudes.** At the fixture's own per-page avgdl = 16.6 tokens: TF(f=1) = 1.195 for the median block (10 tokens) vs 0.331 for the max block (99 tokens) → **3.61× advantage for an identical single-term match**, intra-page, *with per-page avgdl applied*; an 8-token label vs the 99-token answer block → **3.84×**. Labels and spam live in short blocks; honest answers live in long blocks; Rule 3 as specified removes only the cross-site/cross-page component. The honest fix is per-category (BM25F-style field weights) or length-stratified normalization — neither appears in the rules.

**Evidence.** My fixture run and TF computations (§Verification trail items 11-12); research model quoted from 02-research.md M1 Pathology 4 / Counterexample 5.

**Severity: MAJOR** — a v2 that implements Rule 3 as written will still rank label/nav blocks ~3.6× above answer blocks for read-intent queries on the research's own fixture.

---

### Attack 5 — Hash-churn: the locator-in-hash claim is verified, the K=2 failure is a pigeonhole certainty (not a tail probability), and the research's own required fix (distinct-hash-count) self-destructs on cosmetic redesign unless a locator-free hash lane is added

**Claim under attack.** 02-research.md H2: "hash present in ≥ 3 of last 5 visits ⇒ stable … has leak probability P_leak … K=2 → 1.0000"; "Required fix (additive): track the *distinct-hash count* per region slot — ≥2 distinct hashes in the last N visits ⇒ dynamic"; Counterexample 9's aside: "or keyed on a locator-free text hash for the stability signal (schema choice, both expressible on the existing substrate)."

**Verification of the claims under attack (done myself).** The locator is inside `content_hash`: `webresearch/acd.py:118` (`h.update(f"{block.type}:{block.locator}:{block.text}")`) — and the same formula is duplicated in the Rust lane (`dosh-browser-core/src/acd.rs:104-114`). S = (1−d)(1−ρ) reproduces: 0.63/0.50/0.36/0.00 at ρ=0.3/0.45/0.6/1.0 (d=0.10) — the "<0.50 at ρ≥~0.45" crossing is exact. P_leak by exact enumeration: K=2 → 1.0000, K=3 → 0.6296, K=4 → 0.4141, K=5 → 0.2896 — all four match the research exactly.

**The attack, two parts.**
(a) **K=2 is not an extreme of a probability model — it is the pigeonhole principle.** Five visits over two values ⇒ some value occupies ≥3 slots *always*. No frequency threshold (≥3-of-5 → ≥4-of-7 → …) escapes it; only a distinct-hash-count rule does. This matters for wording: the failure is structural for every binary toggle (cart badge, stock flag, dark-mode label), not a bad tail.
(b) **The required fix, applied to `content_hash`, conflates redesign churn with dynamic churn — and thereby dies on the first redesign.** After a ρ=0.6 cosmetic redesign, ~60% of region slots carry a new locator ⇒ new `content_hash` with identical text ⇒ distinct-count ≥ 2 for those slots ⇒ the whole region is flagged "dynamic" ⇒ region subtraction dies ⇒ H3's own noise inflation (10,290–11,760 tokens/wk) returns after every template refactor. The distinct-count rule separates the two churn sources **only if the hash is locator-free**. Counterexample 9's parenthetical ("schema choice, both expressible") is therefore not a choice — it is *required by the research's own fix*. Derived locator-free lane: `text_hash = sha256("{type}:{text}" + rows)[:16]` (drop locator, keep type so heading→p conversions still churn); stability becomes S_text = (1−d) = **0.90 for all ρ** (vs 0.36 at ρ=0.6) — 2.5× better, and redesign-churn no longer masquerades as dynamics. **What breaks / integration facts the research did not state:** (i) there are **two** hash sites in the Python lane, not one — `acd.py:117-122` (`_emit`) *and* `acd.py:399-402` (framework/frame blocks) — plus the Rust mirror `acd.rs:104-114`; patching only the cited one leaves frame/JSON-LD blocks with inconsistent hashes; (ii) identical-text blocks collapse (product tiles, repeated footer links) — acceptable: the read cursor compares via set membership (`shell.py:1007`) and `site_regions` stores hash *multisets*, but positional identity within a region is lost and must be documented; (iii) `diff_acd` already matches cross-visit blocks by id **or locator** (`acd.py:528-536`; Rust `acd.rs:865-885`) — a text-hash third key makes region logic consistent with the existing matcher rather than fighting it; (iv) pinned tests survive: `tests/test_agentic_upgrades.py:58` (same text across builds ⇒ same hash) holds under `text_hash` unchanged.

**Evidence.** `acd.py:118`, `acd.rs:106-108`, `acd.py:399-402`, `acd.py:528-536`, `shell.py:1007`, `tests/test_agentic_upgrades.py:46-58`; my S/P_leak recomputations; the redesign-vs-dynamic conflation derivation above.

**Severity: MAJOR** — the v2 amendment set must be *distinct-hash-count + locator-free text_hash*, not distinct-hash-count alone; as specified in 02-research.md, the fix fails on the first template refactor.

---

### Attack 6 — Two of the research's P_leak numbers are wrong

**Claim under attack.** 02-research.md H2: "P_leak … K=10 → 0.1936, K=100 → 0.0024 (exact enumeration for K≤5, complement form for K≥10)."

**The attack.** Exact enumeration at K=10 (100,000 sequences): P(some value occupies ≥3 of 5) = **0.0856**, not 0.1936 (off by 2.26×). Closed form at K=100: 1 − [C(K,2)(K−2)·30 + K·C(K−1,3)·60 + C(K,5)·120]/K⁵ = **0.000985**, not 0.0024 (off by 2.44×). The K≤5 values are exact (I reproduce all four), so the enumeration was right and the "complement form" is buggy. The binding conclusion (rule fails for K≤3) is unchanged — indeed sharpened at K=3 (0.63) — but the corrected K≥10 values are ~2.3× *smaller*, meaning the frequency rule is less leaky for high-cardinality dynamic content than the research claims, and every future reader who quotes the artifact's table inherits two wrong numbers.

**Evidence.** My enumeration and closed form (§Verification trail item 12); research table quoted from 02-research.md H2/M3.

**Severity: MINOR** (direction survives; two printed numbers do not).

---

### Attack 7 — Token model: the design must carry 60 (wake, k=1) and 0 (idle) — never 50 — and the corrected breakeven is not a presentation nitpick: it deletes the cost-tradeoff axis entirely

**Claim under attack.** 01-proposal.md H3: "k=1 ⇒ 50" (against its own formula "o + 40·k = 20 + 40 = **60**"); 02-research.md Error 1 ("Either the promise is '≈50' (rounding, defensible…) or the framing must be redefined. Fix the line; **the design is unaffected**"); Error 2 (t* presentation).

**The attack, three parts.**
(a) **Re-derivation.** Wake = o + 40·k = 20 + 40·1 = **60**; the 40/block is itself fixture-derived (101.5 chars ÷ 4 ≈ 25.4 text tokens + ~15 framing). "≈50 as rounding of 60" is not defensible — it is a 17% miss. Worse, the research misidentified *which* promise 50 was: the map's line is "so an **idle poll** costs ~50 tokens, not 2,000" (`docs/AGENTIC-NATIVE-CAPABILITY-MAP.md:23`) — and under diff-wake an idle poll costs **0** LLM tokens (nothing reaches the agent). The number the design must carry is the pair **{idle poll: 0, wake: 20 + 40·|changed ∩ watched| (k=1 → 60)}**, with "~50" retired from all docs — and note the 40/block preview length is a design knob (our own payload format), so the *formula* is the contract and the constant is a choice.
(b) **Corrected breakeven verified.** T_B(t) = (168/t)(1−e^{−ct/168})(δ+o): t=1h → 2.973 wakes, 208.1 tokens; 6h → 199.1; 24h → 170.8; 168h → 66.5; 1,616h → 0.104 wakes, **7.3 tokens/wk** — the research's corrected values all reproduce (339,360/210/1,616× headline also verified).
(c) **"The design is unaffected" is the part that is wrong.** T_B(t) is monotone *decreasing* in t (changes coalesce; 208 → 7.3 as t goes 1h → weekly): there is **no cost breakeven to present at any t**, so v2 must not merely rewrite the 9.6-week sentence — it must replace the breakeven framing with a **latency budget** ("t is chosen by how stale the signal may be; cost is ~linear in 1/t and diff-wake weakly dominates at every t"). A design doc rewritten per the research's Error-2 note would still imply a cost-optimal interval exists; it does not.

**Evidence.** My Poisson computations (§Verification trail item 12); map line 23; proposal formula; research Errors 1-2 quoted.

**Severity: MINOR** on the arithmetic (already caught) — the substantive addition is (a)'s 0/60 pair and (c)'s latency reframing; docs carrying 50 remain an honesty defect, and "the design is unaffected" is false.

---

### Attack 8 — The pinned-tests/upgrade-path analysis is lane-incomplete: `browser_query` is a dual-lane tool with a third Python test, two more Python dispatch surfaces, a Rust test, and a duplicated Rust tool declaration the research's grep missed; "nothing new required in the Rust lane" would create silent cross-lane degradation

**Claim under attack.** 02-research.md Discovery 1: "grep `query_acd` across repo: **2 test hits + 2 prod call sites only**" and "The default-off `rank` flag is the only safe extension path"; 01-proposal.md: "nothing new required in the Rust lane for v1."

**The attack.** The research's inventory missed most of the surface. Actual inventory: **Python** — `tests/test_acd.py:51,110,112` (3 calls in 2 tests, both verified: `:47-56` pins `len(hits)==1` + type `table` for `"ritz"`; `:105-113` pins hits for multi-word substring `"Choose name"` over framework blocks), `tests/test_acd.py:121` (ToolSurfaceTests asserts `browser_query` is a declared tool), `tests/test_phase5_commands.py:431-434` (a *third* Python test, behavioral, through the MCP surface: `handle_call_tool("browser_query", …)` asserts matching content is returned), `tests/test_agentic_upgrades.py:46-58` (pins `content_hash` equality across builds); prod: `webresearch/session.py:2278-2283`, `webresearch/dispatch.py:168-171`, `webresearch/mcp.py:159` (loom MCP), schema at `webresearch/tools.py:699-712`. **Rust** — `dosh-browser-core/src/acd.rs:819-836` (its own `query_acd`), `acd.rs:1030-1043` (its own test, pinning `res.len()==1` **and** `res[0].id=="b1"`), `dispatch.rs:126-135` (tool dispatch), `mcp.rs:141-152` (the MCP server's **own duplicated tool declaration** and inputSchema), `mcp.rs:345-352` (handler). Consequences:
(a) The "only safe extension path" was derived on half the surface. A Python-only `rank` flag (the proposal's explicit v1 scope) means an MCP client sending `rank:true` hits `mcp.rs:352`/`dispatch.rs:128-135`, which ignore unknown args → **silently returns substring results**. That is precisely the "confident wrong answer" the repo's own honesty standard forbids (`acd.py:623-627`: "An unknown id is an ERROR, never a silent fallback… a retrieval API that answers an unknown address with 'the first N blocks' returns a confident wrong answer"). The honest path is: implement in both lanes, or **error** on `rank` in a lane that doesn't support it.
(b) The lanes *already diverge*: Python's `query_acd` strips the needle (`acd.py:606`, `.lower().strip()`); Rust's does not (`acd.rs:820`, `to_lowercase()` only) — query `" login "` hits in Python, misses in Rust. The divergence risk is current fact, not hypothesis, and a `rank` flag bolted onto one lane widens it.
(c) The empty-needle fall-through the research flagged as "unpinned" is worse than unpinned: `acd.py:607-608` and `acd.rs:821-823` both return "the first N blocks" for an empty query — the exact anti-pattern `slice_acd`'s docstring indicts. The research noticed the pin gap but missed the indictment available from the repo's own standard; the ranked upgrade must specify `rank:true` + empty term → explicit empty (Rule 4), and v2 should flag the existing fall-through as a live honesty violation in current code.
(d) **Contract-break answer:** with default-off `rank`, no pinned test changes in either lane (verified semantics: exact counts are pins of the *default* path; no caller consumes a different shape — `session.py:2282` returns `list[AcdBlock]` either way). The contracts that *do* change are the two LLM-facing tool descriptions (`tools.py:699-712` "by substring"; `mcp.rs:142` "by term") — description edits change agent behavior in existing prompts, a soft break neither the proposal nor the research priced. If ranked ever becomes default-on (the map's endpoint, `:165` "Add semantic search"), the exact-count pins break in **both** lanes and every skill/test fixture asserting hit counts must be re-audited (skills are SHA-256-pinned, `shell.py:222-227`, so pinned *sources* embedding browser_query usage won't silently change — but count-asserting fixtures will).

**Evidence.** All file:line above read this turn (§Verification trail items 1-10); research Discovery 1 and proposal scoping quoted.

**Severity: MAJOR** — the central tool of this topic has a six-touchpoint Python surface and a four-touchpoint Rust surface; an upgrade plan that touches only two files per its own feasibility estimate will ship a silent-degradation path.

---

### Attack 9 — Rule 1 guards a corpus member `build_acd` cannot produce, and misses the one it can

**Claim under attack.** 02-research.md Pathology 2 / Counterexample 4: "Empty block in corpus pumps every IDF and shifts all scores (price 0.1335→0.3567) — exclusion rule mandatory; also the all-empty-corpus 0/0 avgdl guard."

**The attack.** The pathology's numbers reproduce exactly (my run: d₂=2.2869, d₄=0.5908, d₁=0.3693, d₃=0.3483 at N=5/avgdl=17.4; IDF pumps 0.1335→0.3567 and 0.9808→1.2040) — but its subject cannot exist in this repo's corpora: `build_acd` skips empty text at `acd.py:164-166` (`text = _text(node); if not text: continue`), `_text` strips whitespace (`acd.py:57-58`), tables always carry rows, frame blocks are guarded by `if f_text:` (`acd.py:381-389`). My independent fixture run: **0 empty-text, 0 whitespace-only blocks out of 194**. "Mandatory" is therefore mis-framed — Rule 1 is a cheap invariant guard, not a fix for a real pathology. The member that *does* exist — non-empty decorative blocks ("★ ★ ★ ★ ★ 4.5 out of 5" — `li`/`p` are in `BLOCK_SEL`, `acd.py:32-33`) — is not excluded (not whitespace) and is the real IDF-distortion vector: every term-less block adds ln[(N+1)/(N−M+1)] to *every* term's IDF (uniform additive shift, derivable from the Lucene IDF: dIDF/dN = 1/(N+1) independent of n), which compresses rare/common discrimination and hands high-TF blocks (spam) a growing relative advantage (my measurement: 9 star blocks raise the junk/honest ratio 2.492 → 2.653). In the memory scope this compounds: decorative blocks from every visited page pool into `memory_blocks`, so N inflates with non-matching filler across sessions.

**Evidence.** `acd.py:57-58,164-166,32-33,381-389`; my fixture run (0/0) and star-block experiment; research Counterexample 4 quoted.

**Severity: MINOR** (the rule is harmless and worth keeping as an invariant guard; the framing overstates it, and the real member is quantified here as modest at page scale but compounding at memory scale).

---

### Attack 10 — The category/type boost is ambiguous in a way that flips its adversarial sign, and "keep the boost" never disambiguated it

**Claim under attack.** 01-proposal.md H1: "Field-aware boost multiplies the BM25 score by the block's existing rule-based `semantic_category` prior (**ArticleBody/heading** > Boilerplate for read-intent queries…)"; 02-research.md H1: "keep the boost, but the claim must be softened to 'neutral where the classifier yields Unknown/None'" and "its harm is bounded."

**The attack.** `classify_node` never emits a "heading" category — its only outputs are Navigation, Boilerplate, FormBlock, ProductCard, ArticleBody, Unknown (`webresearch/provenance.py:235-273`). "ArticleBody/heading" therefore conflates `block.type` with `semantic_category`, and the two readings have **opposite effects on adversarial pages**: (Reading A, boost `type=="heading"`) the stuffed H1 on my Attack-1 page goes 10.11 → 15.17 (×1.5) — spam *amplified*, because SEO spam lives in H1/H2 by construction; (Reading B, multiply by the category prior/confidence) the stuffed heading (Unknown, conf 0.40) is demoted while the honest long answer (ArticleBody, conf ≥0.50 per `provenance.py:271-273` for text_len>80) is favored ~2×. The research's verdict "keep the boost … harm is bounded" is meaningless until the semantics are pinned — under Reading A the boost is a spam amplifier on the site class the browser must survive, under Reading B it is a mild honest-block ally. v2 must specify: which field keys the boost, the multiplier table, and its behavior for `category=None` (20 blocks on the fixture carry `None` — the research itself noted the gap without resolving it).

**Evidence.** `provenance.py:235-273` (category set; `:271-273` text_len>80 → ArticleBody 0.50); my ×1.5 computation (Attack 1); proposal H1 and research H1 verdict quoted.

**Severity: MINOR** (spec ambiguity, not a wrong number — but it sits directly on the adversarial page's amplification path).

---

## What survives

Explicitly — what I attacked and could not break:

1. **The BM25 engine math, every printed number of it.** The proposal's worked example (1.2413/0.1335/0.1211) and the research's pathology 1-2 numbers (2.2869/0.5908/0.3693/0.3483; IDF pumps 0.1335→0.3567, 0.9808→1.2040) reproduce exactly under my independent implementation. The saturation cap (TF→2.2, half-max at f=1.2·norm) is correct.
2. **The H1 default itself.** On my adversarial page, ranked mode still surfaces the honest block at #3 while substring mode returns junk only — the adversarial page *reinforces* BM25-over-substring. The default survives; the sufficiency claim around it does not.
3. **Rule 2 (query dedupe).** It survives with *better* evidence than the research provided: my realistic "login login page" construction flips top-1 without it (nav 4.25 > help 3.99) and un-flips with it (help 2.88 > nav 2.13). Dead: the 3.68/1.02 number (inputs unstated) and the "Lucene-style occurrence normalization" alternative (does not exist).
4. **The churn model's verified half.** Locator-in-hash (`acd.py:118`, Rust `acd.rs:106-108`), S=(1−d)(1−ρ) (0.63/0.36/0.00), the ρ≥0.45 crossing of the proposal's own <0.50 DISPROVEN line, and P_leak for K≤5 (1.0000/0.6296/0.4141/0.2896) all reproduce exactly. The K=2 pigeonhole certainty stands (and is stronger than stated: structural, not probabilistic).
5. **The token model's headline and corrections.** 339,360 / 210 / 1,616× and the Poisson-corrected curve (208/199/171/66.5/**7.3**) all reproduce; diff-wake's weak dominance at every t is confirmed; the research was right that the 9.6-week breakeven must be rewritten — my correction is that it must be replaced by a latency framing, not repaired as a number.
6. **The substrate claims I re-verified.** `query_acd` substring semantics and the two Python test pins (`test_acd.py:47-56`, `:105-113`); the read diff-cursor mechanics (`shell.py:1000-1060`: cursor-before-filter, set-membership compare, no-resurrection, unhashed-honesty note); the in-memory default (`shell.py:461-468`); skills SHA-256 pinning (`shell.py:222-227`); the fixture stats (194 blocks; 101.5/63.5/644 chars; Unknown 79 / ArticleBody 95 / None 20 — my independent `build_acd` run matches the research exactly).
7. **The monitor-noise inflation arithmetic.** 1−(1/K)³ over 168 polls → 147-168 wakes/wk → 10,290-11,760 tokens/wk at K=2-100 reproduces; the 49-56× breach of the 210/wk promise is real and independent of my P_leak corrections.

---

## Scoring inputs

| Dimension | Score | One-line justification |
|---|---|---|
| Evidence | **7** | Core derivations reproduce to 4 dp and code cites verify, but the Rust lane of the topic's central tool was missed, pathology-3's inputs are unstated (3.68/1.02 uncheckable), and two P_leak values (K≥10) are wrong (0.0856/0.000985 vs 0.1936/0.0024). |
| Feasibility | **7** | Substrates and additive paths are real and test-pinned as claimed (Python), but "nothing new required in the Rust lane" is contradicted by `mcp.rs:141-152`/`dispatch.rs:133`/`acd.rs:819`, and the H2 fix set (distinct-hash-count) requires an unspecified locator-free hash lane across two hash sites per lane to work at all. |
| Impact | **8** | The memory/BM25/monitor trio addresses the map's P0 rows (:165, :190 area, :23) and my adversarial pages do not reduce the unlocked site classes versus the substring status quo (which is strictly worse on them). |
| Novelty/Honesty | **7** | Genuinely honest on H5, the token slips, and empty-result reporting; but "4 binding rules" are presented as sufficient when two derivable axes (query-term compression, stemming) are missing, Rule 1 is "mandatory" against a corpus member `build_acd` cannot emit, and the tool descriptions would still say "semantic" while matching exact forms only. |
| Risk-fit | **6** | Lane divergence is a live demonstrated risk (`.strip()` divergence today; silent `rank` degradation tomorrow via `mcp.rs:352`), the stability fix as specified self-destructs on cosmetic redesign (Attack 5b), and Rule 3 leaves a measured 3.6-3.8× label-over-answer bias on the research's own fixture (Attack 4c). |

Average: **7.0** → REVISE (6.0-7.9). No BLOCKER: the recommended default (BM25 over blocks, hash-keyed memory, diff-wake) survived every attack; what must be revised is the rule set's sufficiency (2 new rules + stemming decision), the memory-scope normalization design, the stability-fix amendment pair, the token-doc numbers (0/60, latency framing), and the dual-lane scoping of the upgrade.

## Verification trail

1. `webresearch/acd.py:114-122` — `content_hash` = sha256(`{type}:{locator}:{text}`+rows)[:16], **locator at `:118`**; second hash site `:399-402` (framework/frame blocks, same formula); `_text` strips (`:57-58`); empty-text candidates skipped (`:164-166`); frame guards `:381-389`; `BLOCK_SEL` includes `li`/`p` (`:32-33`); 160-char preview `:600-603`; `query_acd` `:605-616` (empty-needle fall-through `:607-608`, hay = text + flattened rows `:610-614`); `slice_acd` honesty contract `:623-627`; `diff_acd` id-or-locator matching `:525-545`.
2. `dosh-browser-core/src/acd.rs:104-114` — Rust `content_hash` includes locator (lane-duplicated formula); `:819-836` Rust `query_acd` (**no `.trim()`** — divergence from `acd.py:606`); `:1030-1043` Rust test pinning `res.len()==1`, `res[0].id=="b1"`; `:865-885` Rust diff matching.
3. `dosh-browser-core/src/dispatch.rs:126-135` — Rust `browser_query` dispatch (args parsed: term/limit only); `dosh-browser-core/src/mcp.rs:141-152` — Rust MCP's own `browser_query` declaration + inputSchema; `:345-352` — Rust MCP handler.
4. Python query surface: `webresearch/session.py:2278-2283` (delegation to `query_acd`); `webresearch/dispatch.py:168-171` (dispatch drops unknown args); `webresearch/mcp.py:159` (loom MCP mapping term/limit only); `webresearch/tools.py:699-712` (tool schema, "by substring" description).
5. Tests: `tests/test_acd.py:47-56` (exact count 1 + type table for "ritz"), `:105-113` (multi-word substring "Choose name"), `:121` (tool-name pin); `tests/test_phase5_commands.py:431-434` (behavioral browser_query through MCP); `tests/test_agentic_upgrades.py:46-58` (content_hash equality across builds); `tests/test_phase5_integration.py:294,404,411` (since_hashes validation + cursor round-trip). `grep query_acd|browser_query` across repo: 3 Python tests + 1 Rust test, 4 Python prod surfaces + 3 Rust prod surfaces — vs the research's "2 test hits + 2 prod call sites only".
6. `webresearch/shell.py:966-1060` — read defaults (limit=50, max_chars=4000), cursor-before-filter (`:1001-1003`), set-membership compare (`:1006-1015`), no-resurrection (`:1017-1027`), unhashed honesty note (`:1052-1057`); `:461-468` in-memory default + `WR_SESSION_DB`; `:222-227` skills SHA-256.
7. `webresearch/provenance.py:235-273` — `classify_node` category set (no "heading" output; ArticleBody at text_len>80 conf 0.50 `:271-273`).
8. `webresearch/types.py:178-192` — `AcdBlock` fields (`semantic_category`, `confidence`, `content_hash`, `locator`).
9. `docs/AGENTIC-NATIVE-CAPABILITY-MAP.md:23` — mode-5 promise ("an idle poll costs ~50 tokens, not 2,000" — **attached to the idle poll**); `:165` — browser_query substring row; `:19-32` — 14 numbered modes (research's count).
10. `webresearch/settings.py` exists; `webresearch/models.py` does not (spot-verified; not load-bearing for my attacks).
11. **Independent fixture run** (repo `.venv`, real `build_acd` on `testhtml/test1.html`): 194 blocks; chars mean 101.5 / median 63.5 / max 644; **token** lengths mean 16.6 / median 10 / max 99 / min 1; categories Unknown 79 / ArticleBody 95 / None 20; **0 empty-text, 0 whitespace-only blocks** — matches 02-research.md's fixture stats exactly and grounds Attacks 4, 9.
12. **Numerical experiments** (independent BM25 implementation, Lucene IDF, k₁=1.2, b=0.75; script at `/tmp/criticA_exp.py`, run this turn): adversarial page 1 scores (b3=11.0772, b1=10.1106, honest b4=3.8107; boosted b1=15.17; star-block ratio shift 2.492→2.653; substring hits [b1,b3]); adversarial page 2 (s4=6.3470, s1=5.4189, honest s3=0.6710; substring "return policy" → [s1,s4]); pathology-2 reproduction (2.2869/0.5908/0.3693/0.3483; Rule-1-applied 1.8605/0.2191/0.1421/0.1353); degenerate dup corpus stated-parameter run (4.4018 vs 0.7721 list; 0.6288 vs 0.7721 set); realistic dup flip (login: 4.2522 vs 3.9850 list → 2.8815 vs 2.1261 set); mixture model reproduction (2.295×/6.17×) and real-distribution recomputation (3.61×/3.84× at avgdl 16.6); P_leak exact enumeration (K=2..5: 1.0000/0.6296/0.4141/0.2896; K=10: 0.0856; K=100 closed form: 0.000985); churn table (S 0.63/0.50/0.36/0.00 vs S_text 0.90); token model (339,360/210/1,616×; wake k=1 = 60; Poisson T_B 208.1/199.1/170.8/66.5/7.3); compression feature (spam 0.20-0.5 vs honest 0.028, length floor required).
13. Quoted claims from `00-brief.md` (Q2/Q3/Q5), `01-proposal.md` (H1 boost spec, H2 tables, H3 formulas, Rust-lane scoping), `02-research.md` (verdict table, H1 rules 1-4, H2 P_leak table + required fix, M1-M3, Counterexamples 1-9, Discoveries 1-7).
