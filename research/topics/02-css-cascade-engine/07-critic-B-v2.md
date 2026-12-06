# Critique B — 02-css-cascade-engine (v2)

**Stage:** S3 CRITIQUE, round 2 — feasibility/engineering. Inputs read in full: 04-scores (round-1 directives), 05-revision (v2 hypotheses + stage→site map), 06-research-v2 (proof pass + live V8 measurements). Attacks cite 05/06 and code re-verified this session (file:line from my own greps; every derived number shows its arithmetic and assumptions). Repo read-only; this file is the only artifact created.

## Attacks

### 1. Cache A's validation discipline is unspecified — the two properties the v2 claims are mutually exclusive, and the honest per-call cost is 2–100× the claimed warm figure

**Claim (05 §1 Layer 1):** Cache A is "keyed on a content hash of the rule SOURCES… Key = hash of those strings… Content-hash keying is robust to *any* residual invisible-write path (e.g., raw `childNodes` array pokes)… so it is belt-and-braces on top of the Layer-0 fix." **Claim (06 §Math 1):** warm Cache B hit ≈ 0.005–0.01 ms.

**Attack.** The poke-robustness claim is true **only if the hash is recomputed at every Cache-A consultation** (hash-on-read); the 0.005–0.01 ms warm claim is true **only if it isn't** (a record-driven dirty flag makes validation a pointer/boolean check). The two headline properties of Cache A require contradictory disciplines, and neither artifact says which is implemented. Price both:

- **Hash-on-read cost, derived.** Fixture style text = 170,615 bytes over 19 blocks (my measurement, matches 06's 170,615–170,633 band). Per consultation: rebuild the concatenation (~19 text-node reads + one 170 KB rope/copy ≈ 15–40 µs) + hash. A JS-level char loop at ~1–3 ns/char (assumption; the 06's own micro-constants bracket it: 85 ns for a ~20-char `indexOf` membership check ≈ 4 ns/char, an upper bound for interpreted paths) → **0.17–0.5 ms**; V8's native string hash (use the concatenated string as a Map key; V8 computes it in C++ at ~10 GB/s) → **~17–40 µs**. Honest band: **0.02–0.5 ms per Cache-A consultation** — i.e. **2–100× the claimed 0.005–0.01 ms warm hit**, and 1–30% of the 1.7 ms collect it guards.
- **Consequence for the lane's own standard pattern.** The agent write-then-read step (style-attribute write → `__cssVersion` bump → Cache B miss → Cache A consult) pays 0.06–0.3 ms recompute (06 §Math 1) **plus** 0.02–0.5 ms validation ≈ **0.08–0.8 ms**, not the 06's 0.06–0.12 ms cold figure — up to ~6× understated for exactly the pattern the revision built the design around (`test_visibility_truth.py` REVEAL_PAGE, 05 §1).
- **Storm arithmetic.** 100 style-*attribute* writes never touch Cache A's key (correct per design). But 100 style-*source* writes + interleaved reads (the CSS-in-JS / styled-components class — present in the 24-page bench corpus's React sites; 05's "style-source text changes (rare)" is fixture-true, corpus-unverified) pay 100 × (validation + 1.7 ms reparse) ≈ **172–220 ms vs today's 170 ms** — Cache A is net-negative on a true interleaved source storm. It is a *read-amortization* cache: it wins on static sources (which is precisely the `:3242` win — 1,973 per-node collects → 1) and wins nothing when every read sees a change. Neither artifact states this scope limit.
- **The alternative loses the claimed robustness.** A record-driven dirty flag makes warm reads genuinely free but re-opens the raw-poke hole the revision explicitly claims to survive "by construction" — a poke then yields a *silently wrong cache*, worse than today's re-parse.

**Evidence.** 05 §1 (Layer 1, quoted above — no validation trigger specified anywhere in 05 or 06); 06 §Math 1 (warm-hit row), §Math 2 (prices the *record*, never the *hash*); my fixture measurement: 19 `<style>` blocks / 170,615 bytes (`re.findall` over testhtml/test1.html); minidom.js `:849` (`this._text = String(v)` — every sanctioned Text write *replaces* the string object, which enables the fix below).

**Severity: MAJOR.** The fix exists and is cheap — retain per-style-node string *references* and compare by identity (`===`, O(1) pointer compare; every sanctioned write path swaps the object, and raw pokes corrupt `parentNode` anyway, disclosed by 06 Counterexample on the fault run) — but as written, the design's headline per-call table and its belt-and-braces claim cannot both be true, and the round-2 contract must say which discipline ships.

### 2. Cache A's memory cost is entirely unpriced — derived ≈ 0.4–0.6 MB per fixture page (2.4–3.5× the CSS bytes), 12–100 MB across the 24-page corpus, 60–480 MB at topic-09's residency ambition

**Claim (05 §1/§2, 06 H1'):** Cache A holds "doc-level parsed rules + subject-compound bucket index." No memory figure appears in either artifact (grep: zero discussion of cache residency).

**Attack.** Derive it from my own structure-aware census of the fixture (521 top-level rules / 622 comma-parts / 1,651 decls; +110 `@media`-inner rules ≈ 282 decls post-stage-4; 212 distinct decl keys; decl text ≈ 75–78 KB of the 170.6 KB CSS — my counts reproduce 06's 521/622 exactly). V8 heap per loaded document:

| Component | Arithmetic | Bytes |
|---|---|---|
| Value strings | ~1,900 × (16 B header + ~25 chars, one-byte string) | ≈ 78 KB |
| Keys | 212 distinct, internalized once | ≈ 10 KB |
| Rule objects (`{sel, decls}` shape, today's `__parseStyleDecls` output at `:2299-2305`) | 631 × (~56 B header + ~4 slots × 8 B) | ≈ 55 KB |
| Selector ASTs | 789 parts × k̄ 1.9 ≈ 1,500 compound records × 150–250 B | ≈ 225–375 KB |
| Bucket index | ~789 part refs + key map | ≈ 30–60 KB |
| **Total** | | **≈ 0.4–0.6 MB ≈ 2.4–3.5× the in-doc CSS bytes** |

Corpus math: the 24 healthy bench pages (benchmarks/bench-heavy-sites-v8-20261107.md — reddit/github/stripe/sentry/nvidia class) carry in-doc CSS (inline + injected external) of roughly 0.2–1.2 MB → **0.5–4 MB per resident doc; 24 concurrently-resident docs ≈ 12–100 MB**; topic 09's 120-resident-session ambition on 8 GB → **60–480 MB** — a per-doc tax introduced with zero disclosure, in a program whose sibling topic (09) treats resident-session memory as its headline constraint. The mitigation the v2 never names: parse **decls lazily on match** — by 06's own Discovery 2, only ~34 rules functionally apply on the fixture, so eager decl storage is ~95% waste on the decl side (ASTs must stay eager for matching); that cuts the dominant per-decl cost ~50× and makes the cache ≈ AST + bucket ≈ 0.25–0.45 MB/page.

**Evidence.** My census (script over testhtml/test1.html, quote-aware splitter; 521/622 matches 06 §Math preamble); 06 Discovery 2 (5 of 52 rules match ≈ 34 post-v2); 05 §1 Layer 1 (cache contents, no memory line); minidom.js `:2307-2320` (collector returns `{sel, decls}` with `decls` the parsed key→value object — read this session).

**Severity: MAJOR** (disclosure and budget honesty, not viability — the numbers are survivable, but a from-scratch browser that prices +55–90 KB of *code* per context (05 §10) while ignoring a 0.5–4 MB per-*document* runtime tax has priced the small number and hidden the big one).

### 3. The "exactly one writer" claim is false in the revision's own paragraph, and the `:4124` hole it discovered is undecided, unassigned, and absent from the plan of record

**Claim (05 §1 Layer 2):** "`__cssVersion` starts with exactly one writer" — in the same paragraph that adds `focus()`/`blur()` bumps. **Claim (06 Counterexample 1):** the writable `document.activeElement` setter (`:4124`) "changes `doc._activeElement`… with zero mutation records and zero `__cssVersion` bumps… v2 must either delete the setter (spec-true; behavior change disclosed) or route it through the focus machinery + bump."

**Attack.** Three failures, one contract family (this is directive 1's family — the round-1 BLOCKER):
1. **The single-writer premise is dead on arrival.** queueMutation + `focus()` + `blur()` = 3 writers by the revision's own text (`:1602`/`:1627` are *not* inside queueMutation — 06 §H1' says so explicitly), +1 more if the setter is routed. The invariant that justified a *new* version counter ("`__layoutVersion` has four unofficial write sites" — 05 §1) is violated by `__cssVersion` in the same sentence that creates it. Restate honestly: **one bump chokepoint function, N enumerated call sites** — the discipline is the enumeration, not the count.
2. **The `:4124` fix is a fork, not a decision.** 06 offers delete-or-route and picks neither; 05 (the plan of record) contains no `:4124` anywhere; the stage→site map's stage 2 lists `:1590-1627` only (05 §3). Round 2 ends with the topic's centerpiece cache-coherence contract holding a known, unassigned hole.
3. **The decision is actually easy, and the v2 half-says it.** Making `activeElement` non-writable is spec-correct: in real DOM `Document.activeElement` is a getter-only accessor (assignment silently fails in sloppy mode; WHATWG HTML — MDN documents it read-only), and 06 itself calls delete "spec-true." What breaks: **nothing** — I verified engine-internal writers use the private field (`_activeElement =` → only `:1602`/`:1627`, plus the setter itself at `:4124`; no engine code assigns via the public name), tests only *read* it (tests/test_modern_web_platform.py:219-225), and no legitimate page can rely on a write that is a no-op in every real browser. Deleting the setter also closes a fingerprint surface in the 06's own Counterexample-5 family (`'_activeElement' in document` → true today). Deleting it leaves exactly 3 bump sites (queueMutation, focus, blur) — enumerate them, route all three through one chokepoint, disclose in caps.

**Evidence.** minidom.js `:4119-4127` read this session (`Object.defineProperty(Document.prototype, "activeElement", {get, set…})` — the setter at `:4124`); greps: `_activeElement =` → `:1602/:1627/:4124`; `activeElement` in tests/ → reads only; 05 §1 (quoted), §3 stage 2 site list; 06 Counterexample 1 + Discovery 5.

**Severity: MAJOR** (known hole, unassigned, in the contract round 1 flagged as BLOCKER — but the fix is ~3 lines + a caps entry, so this is a contract-completeness failure, not an architecture failure).

### 4. Sequencing re-derivation: the engine's largest measured perf fix (Cache A, 2.9–3.4 s of 4.1–4.6 s cold layout) is scheduled *third*, behind two stages that keep paying the exact cost it removes — and may increase it

**Claim (06 Discovery 1):** the `:3242` dead branch is "~70–85% of every cold layout pass… the largest measured performance fix available to this engine." **Claim (05 §3 stage map):** stage 1 = scanner (H2'), stage 2 = ladder (H5'), stage 3 = "selector core + caches" (Cache A insertion).

**Attack.** Re-derive the order against the 06's own finding:
- During stages 1–2, every `getComputedStyle`/`checkVisibility`/layout pass still pays the uncached per-node collect (1,973 × 1.7 ms at `:3242`; cold layout stays 4.1–4.6 s — 06 §Math 3). Every stage's own golden-diff runs and every agent action in that window pays it.
- Stage 1 *replaces* the collector's parse with a six-rule quote/paren/escape-aware scanner — a cost the v2 never measured and never prices (today's collect = 1.7 ms, of which ~1.3 ms is parse per 06's walk-only 0.375 ms figure; a single-pass state machine over 170,615 chars at ~2–5 ns/char is 0.34–0.85 ms, so it may be faster — or 2–3× slower with per-rule AST allocation). Either way, stages 1–2 ship collector changes with **no cache**, and the plan's only perf rescue lands after them.
- Cache A's memoization is *independent of the scanner*: it caches whatever the collector returns. The Layer-0 fix + a source-content key work with **today's** collector (06's fault injection verified the record closure on the current code), and today's collector never emits at-rule inner rules, so Cache A-lite doesn't even need the quarantine guard. It is landable at stage 0.5 — a ~20-line change (memoize `__collectStyleRules(doc)` on the doc keyed by the source-content check; assign `kf.__rules` at `:3242`) that captures 2.9–3.4 s of the 4.1–4.6 s *now*, before any behavior-changing stage ships. Deferring it behind two behavior stages also means stages 1–2's regressions, if any, are debugged at 4.1–4.6 s cold-layout iteration speed.
- The one real coupling: Cache A-lite caches the *current* collector's (wrong but existing) output, so the dead-rule metric moves only at stage 1/3 as planned — fine; performance and correctness staging are separable here and the v2 conflated them by bundling Cache A into H1' stage 3.

**Evidence.** 06 Discovery 1 + §Math 3 (4,111–4,587 ms → 1,235 ms no-keyframes → 134 ms no-CSS; 1,973 nodes × 1.7 ms); 05 §3 stage map; minidom.js `:3242` (`kf.__rules || __collectStyleRules(doc)` — sole `__rules` reference, verified by grep); 06 §Math preamble (collect 1.7 ms, walk 0.375 ms).

**Severity: MAJOR.** The plan's own measurements argue for reordering; nothing in 05 or 06 prices the stage-1/2 window or acknowledges that the biggest win was scheduled behind it.

### 5. The quarantine guard survives, but its load-bearing population was never cross-tabulated — "the TRUE half of 110 rules" overstates the fixture hazard by ~2–3×

**Claim (06 H6'):** "at 1280×720, 20 of the 39 headers evaluate TRUE, so without the guard ~the TRUE half of 110 rules would apply ungated at desktop width."

**Attack.** Header truth (20/18/1) and inner-rule total (110) are both measured, but the **cross-tab — how many of the 110 inner rules sit under TRUE headers — was never derived**, and it is the number that (a) sizes the unguarded hazard and (b) is the stage-4 gated-influx harness metric. My own crude cross-tab (quote-aware splitter + min-width/max-width/orientation evaluator at V={1280,720}, `prefers-*`→FALSE, `hover`→FALSE today): **~17 rules under TRUE headers (bounds ~17–30 allowing the prefers/hover/-webkit-min-device-pixel-ratio handling variance), ~93 under FALSE** — the TRUE headers are mostly single-rule `min-width` blocks (verified: 15 TRUE headers in my eval, each 1–3 inner rules). The "TRUE half" (≈55) is asserted, not derived — a WORKFLOW §4.5 violation in the artifact that corrected others for exactly this — and it matters: the stage-4 acceptance metric and the dead-rule delta both need the real number (~17–30), which is also ~2–3× smaller than asserted. The guard itself remains load-bearing (17–30 ungated desktop rules — `min-width` show/hide classes — is still a real regression class), and the stage order still applies it correctly (stage-1 flag → stage-4 same-stage lift; no stage between them can splice at-rule inner rules).

Two stage-4 blast-radius items the plan also under-covers: (a) `matchMedia` answers flip page-observably (`mql.matches` false→true for the TRUE header shapes) — hydration-guard JS legitimately changes behavior on non-fixture sites; (b) the `applies_to_screen` upgrade means responsive external `<link>`s start being *fetched* — a network-behavior change with **no fixture coverage**: I verified test1.html's 10 `media=` attributes are all `<source>` elements inside `<picture>` (the image lane, topic 11) and its 20 stylesheet links carry no `media` attribute, so the fixture cannot exercise the external-fetch flip at all. Stage 4 needs a responsive-`<link>` hermetic fixture.

**Evidence.** 06 H6' (quoted), §Math 5 (20/18/1, 110 inner); my cross-tab derivation (script, this session); testhtml/test1.html `:5494/:5497/:6557/…` (`<source media="(width > 640px)">`); `grep -c 'rel="stylesheet"'` → 20 links, none with `media=`; 05 §6 (guard design — sound, carried).

**Severity: MINOR** (magnitude correction + one missing fixture; the guard's design and placement are verified sound).

### 6. H7' harness: the stage-0 budget contradicts itself, and the 26-file QuickJS→V8 question is real (26 files verified) but unscoped and unpriced — though the documented divergence surface says it is *not* a minefield

**Claim (05 §3):** "Stage 0 (harness): 0 engine lines; new test files + debug dump API only." **Claim (06 H7'/Counterexample 2):** 26 test files run minidom under banned QuickJS; the 4 transition/animation pins "validate the wrong engine" and "must re-pin on V8."

**Attack.**
- **Self-contradiction:** a debug dump API (`__wrCascadeStats()`, 05 §3) *is* engine lines; the same §10 budget allots the harness only "~80–150" lines. The stage-0 scope statement is wrong twice in the same document.
- **The 26-file transition is real and unscoped.** Verified: 26 test files import quickjs (grep `quickjs` → 26 importing / 28 mentioning). The plan never says whether stage 0 migrates all 26, only the 4 pins (06's demand), or none. This matters because the cascade stages 1–6 mutate minidom.js while the only in-repo regression lane for it validates the banned engine — the quickjs tests still run the *modified* minidom.js (they eval `MINIDOM_JS`), so they retain pure-JS regression value, but V8-specific behavior is unpinned for the whole landing.
- **But the "known-divergence minefield" is documented-narrow, and the v2 never uses that to price the work.** The audit-documented divergences: native WebAssembly and Proxy-wrapped TypedArray (AGENTS.md:160 — "two documented expected divergences"); Annex-B regex escapes (QuickJS rejects `\; \, \-` in classes — tests/test_esm_engine_fixes.py:114-118, shimmed for the QuickJS lane); the facade is explicitly "quickjs.Context-compatible: eval/add_callable/execute_pending_job/limits" (AGENTS.md:160). I verified minidom.js contains **zero u-flag regexes** (grep), so the Annex-B class cannot bite the engine source itself; the bridge probe set reports "all probes identical (boot/document/TypedArray/console/event-loop/DOM/storage)." At least 3 of the 26 files sit on divergence classes (test_w3_wasm_float.py, test_r2_webgl_software.py, test_j3_weakref.py). **Honest effort:** debug dump API + engine-mode fixture + canaries + per-stage goldens ≈ 2–3 days; V8 twins of the 4 pins ≈ 0.5–1 day; full 26-file migration ≈ 3–6 days with 3–6 files needing real divergence debugging. Total band **3–6 engineer-days** — a slog only if unscoped.
- **Reconciliation with the v2's live measurements:** 06 already ran its numbers on the production V8 lane via throwaway /tmp scripts (DoshContext, fault injection, ladder fixtures). That proves the lane is drivable — feasibility risk for the harness is near zero — but a throwaway measurement script is not a regression harness: no goldens, no CI, no per-stage flip detection. The design's own stage-0-before-stage-1 ordering is correct and the 06's work is its best evidence; what's missing is the *price* and the *scope decision*.

**Evidence.** 05 §3 (stage map, quoted) + §10 (harness 80–150 lines); 06 H7' + Counterexample 2; my greps (26 files; 0 u-flag regexes in minidom.js); AGENTS.md:160 (facade compat + two documented divergences); tests/test_esm_engine_fixes.py:114-118 (Annex-B); benchmarks/bench-heavy-sites-v8-20261107.md (QuickJS ban rationale, facade API).

**Severity: MINOR** — the design (harness first, stage 0) is right and cheap; the budget line is wrong and the migration decision is missing, but nothing here blocks or re-architects.

### 7. The 31-touchpoint stage assignment is not a bijection, and six sites the v2 itself depends on are in no stage's list

**Claim (05 §3):** the stage→site map covers the enumerated surface (9 collector sites, 14 `__computedStyle` callers, 4 parse sites, 3 matchMedia sites, 4 matcher bodies, 3 Python touch points).

**Attack.** I re-verified the two biggest lists myself — 9 collector sites (`:940/:2729/:3242/:3358/:3504/:3596/:5259/:5331/:13320`) and 14 computedStyle callers match my greps exactly. But the *assignment* leaves gaps, several of which the v2's own text or measurements depend on:

1. **`:4124`** — discovered by 06 (Discovery 5), required by its own Counterexample 1, present in **no stage's site list** (stage 2 lists `:1590-1627` only).
2. **The 7 display gates** (`:2789/:2838/:3059/:3085/:3177/:3505/:3600`) — H2' itself says values leave the parser clean so the gates "need zero consumer-side awareness" (05 H2'), but stripping `!important` poison *flips* their `display === "none"` comparisons (today a poisoned `"none !important"` fails the equality and renders visible — the 48-poisoning surface, 06 H5' fixture (b) measured live). Named in prose, in no stage list; the stage-2 goldens must cover all 7 or the flip is undetected.
3. **`__hiddenCheck :3623`** — named in the directive-11 flips ledger as depending on graceful-empty; in no stage list.
4. **`styles.py:103-121` (`inject_stylesheets`)** — one of the plan's own 3 Python touch points (05 §3 evidence list), the seam that injects external sheets into the tree — whose text is *part of Cache A's key* per 05 §1 Layer 1 ("concatenated `<style>` text-node contents + the injected external-sheet list") and whose output the stage-4 gate change redirects. In no stage list (stage 4 lists `styles.py:34-39` + `runtime.py:1059-1068` only).
5. **`runtime.py:141-150` (`_device_block`) + `:1032` (`__WR_DEVICE` injection)** — the *named state home* of H3' (05 §7: "extend `_device_block()`… injected via `__WR_DEVICE` (`runtime.py:1032`)") — in no stage list.
6. **`:121` (cloak arity map)** — counted in the 31, assigned to no stage; if it genuinely needs no change (arity is stable across the matchMedia rewrite), the map should say so — as written, 2+ of the 31 have no owner.

**Evidence.** 05 §3 stage map (quoted site lists per stage); my greps this session for all six items; 05 §1 Layer 1 (Cache A key includes the injected external-sheet list); 06 §H2' (poison measured: `getComputedStyle(el).opacity` returns `".5 !important"`), §H5' fixture (b).

**Severity: MAJOR.** The stage→site map is the per-stage regression contract the harness enforces; six unassigned sites — two of which (the display gates, the inject seam) the v2's own measured findings depend on — means stage-2 and stage-4 goldens will under-cover exactly the flips the plan predicts.

### 8. No timeline exists anywhere in the v2 — the only feasibility pricing is bytes of code, and the honest re-sum from the v2's own numbers is 18–35 engineer-days the plan never states

**Claim (05 §10):** the entire effort statement is "+1,240–2,030 net lines → ≈ +55–90 KB → +1.3–2.1 ms/context" (the last now measured, 06 §Math 6). **Claim (06):** no effort or schedule statement at all.

**Attack.** Grep across 05-revision.md and 06-research-v2.md for week/day/timeline/effort/person-day → **zero hits**. There is no "reviser's stated timeline" to check for consistency — round 2 was scored on feasibility and produced a byte budget, not a schedule. Re-sum with the v2's own components:

| Component | v2's own lines (05 §10) | Honest days (incl. fixtures/goldens) |
|---|---|---|
| Stage 0: harness + debug API + V8 twins + (scoped) migration | 80–150 (undercounts all of it — attack 6) | 3–6 |
| Stage 1: scanner + 4 parse sites + quarantine flag + pseudo classification | 180–310 | 2–4 |
| Stage 2: ladder + tuple + overlay split + inline-important + display-gate flips | 100–160 | 2–3 |
| Stage 3: core + tokenizer/AST + 4 matcher rewrites + Cache A + Cache B + Layer-0 + bucket index + case table + pass-local indices | 390–580 | 5–10 |
| Stage 4: media — **two** evaluator implementations + ≥40-query golden corpus in behavioral lockstep + seam + 4 consumers + quarantine lift | 240–400 | 4–7 |
| Stage 5: pseudo tranches T1+T2 + hover state + caps | 450–650 | 4–7 |
| Stage 6 + caps/lane-sync + sibling | 60–120 | 1–2 |
| Uncounted: per-stage golden batteries (~600–1,200 test lines), 2–3 new site-class captures for bucket validation (06 Counterexample 8 admits fixture monoculture — the v2's own R_el 10.6 is single-fixture) | 0 (absent) | 2–4 |
| **Total** | +1,240–2,030 net | **≈ 18–35 engineer-days (4–7 weeks, one engineer)** |

Sanity-check against the measured work: the 06's *measurement* session alone (fault injection, two censuses, six ladder/specificity fixtures, V8 micro-calibration, media split) represents days of effort — and measurement is the cheap half of this program. The plan is implementable at the stated line budget, but (a) no per-stage acceptance gates or day budgets exist, (b) the biggest single item (stage 4's dual-evaluator lockstep) is two implementations plus a corpus and is priced only in lines, (c) the stage-1/2 pre-Cache-A window (attack 4) stretches calendar time for zero user-visible win, and (d) the corpus-capture work the 06 itself demands ("H7' should capture 2–3 more site classes before stage 3 freezes bucket tuning") is in no budget.

**Evidence.** Greps over 05/06 (zero timeline vocabulary); 05 §10 (component line budgets, quoted); 06 §Math 6 (+1.3–2.1 ms/context measured), Counterexample 8 (monoculture), §H3' (dual evaluator + golden corpus); my table above (days = derived at 100–150 net engine lines/day sustained including fixture authoring; assumption stated).

**Severity: MAJOR** — a round-2 feasibility artifact that quantifies *code size* to the kilobyte and *time* not at all has not answered the round-1 feasibility complaint (B1/B2), it has re-expressed it in different units.

## What survives

- **The two-cache architecture itself.** The content-hash/`__cssVersion` split is the right shape: Cache A keyed on rule *sources*, Cache B per-element keyed on a conservative version. The 06's fault injection is the strongest evidence in the topic (closure table reproduced, 12 record sites, 6 invisible paths measured at 0 records) and my spot-checks confirm its anchors.
- **The `:3242` dead-branch attribution.** 2.9–3.4 s of 4.1–4.6 s cold layout from the never-assigned `kf.__rules` (sole reference, verified) — solid measurement, correctly identified as the engine's largest available perf fix. My attack is only its *scheduling* (stage 3), not its truth.
- **Bucketing.** Measured R_el mean 10.6 / p99 25 / max 26 validates the design's worst case with ~2× margin; the lazy+bucketed default over the graveyarded eager-batch is now measured, not asserted.
- **The quarantine guard (H6').** Design and placement verified sound (stage-1 flag, stage-4 same-stage lift); only its fixture population count needs derivation (attack 5).
- **H8' caps/lane-sync.** All three Rust/Python manifest contradictions verified at exact lines; AGENTS.md adjudication (Python accurate, Rust stale) is right; the cross-lane contract test is the correct interim mechanism.
- **The harness-first ordering (H7').** Correct and cheap; the v2's own /tmp V8 scripts prove the lane works, which converts the harness from a feasibility risk into a productionization task.
- **The 06's self-corrections** (warm-vs-cold per-call figures, census deltas, the `:4124` discovery, the "free perf win" → "largest measured fix" reframe) are exactly the honesty behavior the workflow demands — this critique's job is to force the same discipline onto the numbers the 06 left un-derived (validation cost, memory, cross-tab, timeline).

## Scoring inputs

| Dimension | Score | Basis |
|---|---|---|
| Evidence | **8** | Live V8 measurement, reproducible censuses (I reproduced 521/622, 9/14 sites, 26 files, `:4124`); dented by un-derived load-bearing numbers ("TRUE half", validation cost, memory, "exactly one writer"). |
| Feasibility | **6** | Architecture implementable and measured, but the new cache's validation discipline is unspecified (attack 1), a known coherence hole is unassigned (attack 3), the stage map has 6 gaps (attack 7), and no schedule exists (attack 8) — the same contract-completeness class round 1 was blocked on, now smaller but still open. |
| Impact | **9** | Unchanged and now larger: measured 70–85% cold-layout removal on top of the correctness multiplier; functional-cascade recovery honestly bounded (~29 rules) instead of oversold. |
| Novelty/Honesty | **7** | Two-cache split + quarantine + honest functional-yield metric are genuinely better; but the single-writer fiction, the un-priced memory/validation costs, and the "0 engine lines" contradiction are assertion-over-derivation lapses in a program that grades others on exactly that. |
| Risk-fit | **6** | Stage-1/2 regression window (attack 4), fixture monoculture carried but its remedy (captures) un-budgeted, fingerprint surfaces (`activeElement` writable) left open, V8-lane scoping undecided; the biggest risks all have cheap, named fixes the plan simply hasn't adopted. |

**Critic B total: 7.2 → REVISE.** Every attack above has a bounded fix that does not change the architecture: specify the validation discipline (identity-compare fast path + hash-on-source-mutation), price the memory and adopt lazy decls, delete the `:4124` setter and enumerate the 3 bump sites, move Cache A-lite to stage 0.5, derive the media cross-tab, assign the 6 orphaned sites, state the stage-0 scope and the 18–35-day schedule. If the round-3 revision does those seven things, feasibility clears 8.

## Verification trail

All checks this session against `/Users/asishsharma/dosh-browser` (read-only; my derivations as inline scripts, nothing persisted outside this file):

1. **Reads (targeted):** minidom.js `:2307-2327` (`__collectStyleRules` returns `{sel, decls}` with parsed decl objects), `:2541-2564` (cascade loop, comma split, `spec >=`, inline parse), `:4115-4127` (`activeElement` getter + **writable setter `:4124`**), `:642-700` (`__bumpLayout` walk + `__layoutCache=null`; `queueMutation` def, synchronous bump at record time); runtime.py `:285-315` (hundreds of short-lived contexts; id-reuse nonce note), `:1055-1070` (stylesheet chain: `load_stylesheets` → `inject_stylesheets(tree, applied)` — external CSS enters as `<style data-wr-external>` nodes pre-`__load`); styles.py `:103-121` (`inject_stylesheets` appends style nodes to the tree head — confirmed the collector/hash cover them); tests/test_minidom_layout_upgrades.py `:1-45` (quickjs API surface: `Context()/eval/add_callable`); tests/test_esm_engine_fixes.py `:105-140` (Annex-B regex divergence + `_quickjs_regex_compat`); AGENTS.md `:160` (facade quickjs-compat + two documented divergences), `:183` (Annex-B shim); benchmarks/bench-heavy-sites-v8-20261107.md (24 healthy pages + bot-walls + cnn excluded; QuickJS ban rationale).
2. **Greps:** `__collectStyleRules(` → def + 9 sites (matches 05/06); `__computedStyle(` → def + 14 callers (matches); `_activeElement =` → `:1602/:1627/:4124`; `activeElement` in tests/ → reads only (test_modern_web_platform.py:219-225); `quickjs` in tests/ → 26 importing files; u-flag regexes in minidom.js → **0**; `media=` in test1.html → 10, all `<source>` in `<picture>` (image lane); `rel="stylesheet"` → 20 links, none with `media=`; timeline/effort vocabulary in 05/06 → **0 hits**.
3. **Derivations (scripts this session):** (a) structure-aware fixture census — 19 style blocks / 170,615 bytes / 521 top-level rules / 622 parts / 1,651 decls / 212 distinct keys / decl-text ≈ 75–78 KB; 143 at-rule-inner rules (incl. keyframes offsets; `@media`-inner ≈ 110, consistent with 06); (b) Cache A memory table (attack 2 — V8 heap arithmetic, assumptions stated); (c) media cross-tab at V={1280,720} with a crude evaluator — 15 TRUE/24 FALSE headers by my rules (vs 06's 20/18/1 — `prefers-*`/`hover` handling variance disclosed), **~17 inner rules under TRUE vs ~93 under FALSE** (attack 5); (d) hash-cost bands (JS-loop 1–3 ns/char vs V8 native ~10 GB/s; concat 15–40 µs) and the storm arithmetic (attack 1); (e) effort table (attack 8 — 100–150 net lines/day assumption stated).
4. **Inputs:** 04-scores.md, 05-revision.md, 06-research-v2.md read in full; 00-brief.md read for the fixture/staging contract. History files (01/02/03) not re-litigated.
