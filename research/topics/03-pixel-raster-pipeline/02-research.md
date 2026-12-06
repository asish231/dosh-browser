# Research pass — Pixel-Raster Pipeline (v1)

Stage: S2 PROVE. Everything below was re-verified against the code myself (grep + targeted reads + two empirical harness runs through the sanctioned doshgentv8 Python facade, repo minidom.js). Where the proposal's arithmetic was wrong I re-derived it; two of its derivations contain real errors (H2's counterexample setup, H4's ink-loss bound) and its drift evidence was *understated* (the butterfly cache is worse than "zero L3/L4 rects" — every rect it caches is degenerate).

## Verdict table

| Hyp | Verdict | One-line why |
|---|---|---|
| H1 — single JS paint pass, hosts capture bytes | **PROVEN** | Incumbent architecture verified: both lanes eval the *same repo* minidom.js in V8 (runtime.rs:24 `include_str!`, runtime.py:89/439), all primitives exist; but a painter-blocking prerequisite was found: `__box` and `__lines` live in coordinate spaces 8 px apart (Discovery D2) — must be fixed in the same change. |
| H2 — z-list paint order w/ context path | **PROVEN** (with one derivation corrected) | Today's painter is provably document-order (verified empirically: DOM-early fixed banner paints under later hero) and no stacking sort exists anywhere; but the proposal's nested-A/B counterexample is **CSS-invalid as written** (`z-index:auto` does not capture the child) — corrected derivation below still justifies the context-path key. |
| H3 — Rust-side rasterizer loses on drift | **PROVEN (it loses, worse than claimed)** | Drift evidence is *stronger* than the proposal states: beyond the strata-name mismatch, the Rust consumer reads a `rect` sub-object that the JS never emits, so **all** cached butterfly rects are (0,0,0,0), `occluded` is always false, and TOP_LAYER/BACKDROPS are never read at all — live in the `layers` command (shell.rs:1402). |
| H4 — variable-advance text blit, 43-glyph table | **PROVEN core / DISPROVEN bound** | Zero cumulative drift holds by construction and layout run-x positions empirically follow `__CHAR_ADVANCES`; but the derived "worst-case ink loss ≤ ~0.5 px" is wrong by ~11×: narrow letters (`i l j I f t r`, digits) have 5-column bitmaps vs advances 0.22–0.55·fs → up to **5.5 px (55%)** ink loss at fs=16. Also `'#'` is not in the 43-glyph table. |
| H5 — tier ladder w/ enforceable metadata | **PROVEN** | Every seam exists as claimed (caps entry shell.rs:1719, canvas-embed path minidom.js:13377-13399, AGENTS.md:176-177); plus a new instance of the exact disease H5 polices: Python's screenshot note understates reality ("no canvas pixels" — stale vs R3, Discovery D6). |
| H6 — dirty-rect screencast ~0.73 MB/frame | **UNCERTAIN** | Bandwidth math re-derived and holds (763,518 B vs proposal's 763,446 — systematic +12 B/rect omission, conclusion unchanged); exactness corollary valid; but feasibility hinges on a **new engine-side collector** — the existing `__wrWatch` records carry only ambiguous descriptor strings ("div", "#text"), no geometry and no node identity, so the proposal's "map targets → `node.__box`" step is not derivable from the current lane at all. |

## Per-hypothesis evidence

### H1 — architecture: the JS paint pass is the incumbent; hosts capture bytes

Checked: (1) which minidom.js each lane executes; (2) that both screenshot commands call the identical `__screenshotSVG()`; (3) that every painter primitive exists; (4) what the seam can carry; (5) the encoder-rewrite prerequisite; (6) what the painter's two data sources (`__box`, `__lines`) actually contain — empirically.

What held:
- **One file, one engine.** Rust embeds the repo copy: `dosh-browser-core/src/runtime.rs:24` — `pub const MINIDOM_JS: &str = include_str!("../../webresearch/engine/minidom.js");` (doc comment at :3 confirms doshgentv8-core). Python evals the repo copy: `webresearch/engine/runtime.py:89` (`MINIDOM_JS = Path(__file__).with_name("minidom.js").read_text(...)`) and `:439` `ctx.eval(MINIDOM_JS)`; `DoshContext` import at `:62-70`. QuickJS is banned with explicit refusal: `webresearch/config.py:117-124` (`"quickjs": {"status": "banned", ...}`). The stale `.venv` copy differs (5,289 diff lines — missing the host-trust token, WebRTC/Audio cloaking), but the editable install resolves Python imports to the repo tree (empirical: `webresearch.__file__` → `/Users/asishsharma/dosh-browser/webresearch/__init__.py`), so the drift is latent, not live (D12).
- **Both screenshot paths already converge on `__screenshotSVG()`.** Rust: `shell.rs:1743` arm, `rt.eval("__screenshotSVG()")` at :1750 (frame) / :1760 (main); Python: `shell.py:1367`. Caps entry `"pixel-faithful screenshot" / "SVG layout diagram only"` at `shell.rs:1719`.
- **Primitives all exist and are where claimed.** R1 raster `makeContext2D` minidom.js:5428-5440, source-over `setPx` :5442-5458, `fillRectPx` :5461, `strokeRectPx` :5468, `drawImage` :5612, `getImageData` :5650, `putImageData` :5670; PNG encoder `__crc32` :13235, `__adler32` :13246, `__pngChunk` :13254, stored-block zlib :13281-13296, `__rasterToPngDataURL` :13265-13310; `__screenshotSVG` :13313 with `__ensureLayout` trigger :13317; canvas-PNG embed :13377-13395; blank-canvas placeholder :13396-13399; top-layer promotion + `__backdropBox` :4010-4032.
- **The seam can carry bytes.** No eval result-size cap in doshgentv8 (lib.rs tests exercise 64 MB strings, :2749); the JS memory cap default is 512 MiB (`config.py:169-175`), so the ~15-90 MB painter transients fit. No `Math.random` anywhere in the R1 region (deterministic-raster discipline verified).
- **The z-list/painter data model is real.** `node.__box = {x,y,width,height}` writers at minidom.js:2760 (block), :2808 (flex), :2927/:2944 (grid), :2993/:3000/:3009/:3016 (inline runs, incl. box-union), :3153 (absolute), :3189; `node.__lines` records `{x, y, h, text}` at :2991/:3007 (both LTR and RTL branches). Proposal's brief-correction confirmed: `__layoutInfo.boxes` is a **count** (`:3288` — `boxes: layout.boxes`), the painter consumes node state, not a serialized array.

What broke (prerequisites the proposal missed):
- **`__box` and `__lines` are in different coordinate spaces — empirically (D2).** The layout pass lays out from (0,0), then applies a *hardcoded* `bodyMargin = 8` shift to `__box` only (minidom.js:3233, :3249-3254); `__lines` is never shifted. Harness result (repo minidom.js + doshgentv8): default body → `cardBox {x:8,y:8}`, `cardLines [{x:0,y:0,...}]`; and `__screenshotSVG` output shows `<rect x="8" y="8" ...>` with `<text x="0" y="13.1">` — **text painted 8 px up-left of its own card background, today**. Any `__paintPage` consuming both as-is inherits the split. With `body{margin:0}` the shift still applies (box 8,8 — CSS-wrong; lines 0,0 — correct); with `margin:40px` boxes land at 48,48 (double-applied) while lines are correct at 40,40. The invariant: **box = lines + 8 px, always** — the two sources *never* agree.
- **`__lines` are per-run, not per-line (D3).** `"Hello world text"` produces 5 records (3 words + 2 whitespace runs; whitespace-only runs are skipped by the current painter, minidom.js:13416). Run x-positions do follow the layout advances (36.16 = 2.26·16 for "Hello" ✓), which is good for H4 — but op-count models using "L≈3 line ops/element" can under- or over-count wordy text.

Conclusion: H1's architecture claim (incumbent single JS pass; bytes-out seam) is proven and the golden-cross-lane-test premise is sound (same file, same V8 semantics for integer/typed-array code). The file list for H1 must add: fix the `__lines` shift (or shift at paint time) + typed-array encoder (validated below).

### H2 — paint order: today's painter is provably wrong; the context-path key is needed (via a corrected counterexample)

Checked: every z-index read/write in minidom.js; every `.sort(` in the file; the painter's walk; `__inspectLayers`'s z handling; whether transforms/transitions create contexts; empirical paint-order behavior.

What held:
- **z-index surface is tiny and never sorts.** All reads/writes: computed-style default `zIndex: null` (minidom.js:2527 — so stylesheet/inline `z-index` does cascade through the generic loop at :2534-2555, empirically `getComputedStyle(modal).zIndex === "10"`); `__inspectLayers` auto→0 mapping :14407-14408, boxObj.zIndex :14426, overlay heuristic `zIndex >= 10` :14452, occlusion report :14534. `.sort(` appears only 4× in the whole file (:2366 media-query offsets, :4533 timers, :4703 keys, :10110 keys) — **none layout/z-related; there is no stacking-context sort anywhere**. The proposal's verification-trail item 7 is accurate.
- **Today's painter is pure document order — verified empirically.** `__screenshotSVG`'s `paint()` recurses `(node.childNodes||[]).forEach(c => paint(c, out))` (minidom.js:13423) and never reads z-index. Harness: a `position:fixed` banner first in DOM with `rgba(0,0,0,0.9)` background, followed by an in-flow red hero → SVG emits the banner rect *before* the hero rect; in SVG (and in any painter) later = on top, so the fixed banner is covered by later content. Real CSS paints the positioned banner in the positioned-descendants step, *above* the hero. H2's "fixed overlay early in DOM paints under later content today" — confirmed with pixels.
- **Occlusion tiebreak exists as claimed:** `oWins = (oBox.zIndex > cBox.zIndex) || (== && oBox.order > cBox.order)` (minidom.js:14516-14517).
- **The open audit item resolves:** CSS `transform` is *not implemented at all* (only canvas-context no-ops at :5611 and one unrelated comment) — nothing creates transform-based contexts; opacity exists in computed styles (:14406) but nothing builds contexts from it either. Context detection = positioned + integer z-index (+ optional opacity<1 clause), exactly the small subset H2 assumed.

What broke:
- **The nested-A/B counterexample as written is CSS-invalid (see Math re-derivations).** `position:relative; z-index:auto` on parent A does **not** create a stacking context, so child A1 (absolute, z:10) participates in the *root* context and CSS paints it **above** B(z:1) — the same answer a flat sort gives. The counterexample only works with `z-index:0` (integer) on A. One-word fix; the context-path key remains justified — but the spec-derivation error matters: an implementer who internalized the proposal's version would treat `z:auto` as a context root and ship exactly the wrong pixels.

Conclusion: H2's diagnosis (document-order painter provably wrong; no stacking machinery exists) is proven. The proposed key K = (ctxPath, class(z), z, domSeq) is the right shape, with the corrected context rule: **contexts are created by positioned elements with *integer* z-index (including 0) — not by z:auto** (plus root html; optionally opacity<1). Fixture note (D8): the engine's absolute positioning resolves `top/left` against the flow position, not the ICB (empirical: `top:0;left:0` modal landed at (8, 39.2)) — geometry is engine-approximate even where paint order is CSS-correct; z-order fixtures must be designed against the engine's actual geometry, disclosed as such.

### H3 — Rust-side rasterizer: loses on drift (evidence stronger than claimed)

Checked: `sync_butterfly_layout` end-to-end (runtime.rs:1341-1383), its only live caller, the JS payload shape, the protocol struct, the .venv drift.

What held:
- **The strata-name mismatch is real.** runtime.rs:1346 reads `["L0_FLOW","L1_CHROME","L2_SCROLLER","L3_POPOVER","L4_OVERLAY"]`; minidom.js emits `L3_OVERLAY` (:14349) and `L4_HIDDEN` (:14350). `strata.get("L3_POPOVER")` → None → silently skipped → zero L3/L4 rects. Verified exactly as the proposal claims.
- **The protocol can't carry paint semantics.** `DoshButterflyRect` = {element_id: u32, x, y, width, height: f32, z_index: u16, occluded_stratum: u8, flags: u8} (protocol.rs:200-209) — 24 B, geometry+z only; no color, border, text, font. Option (b) needs a second CSS consumer in Rust. Confirmed.
- **It's live code.** `shell.rs:1402-1403` calls `rt.sync_butterfly_layout()` and reports `butterfly_rects_count` in the `layers` command — this is not dead code.

What broke (the drift is *worse* — see Discovery D1):
- **Every rect the Rust cache receives is degenerate (0,0,0,0).** runtime.rs:1352-1356 reads `node.get("rect").get("x")` — a nested `rect` object. But `__inspectLayers`'s `boxObj` is flat: `{selector, tag, label, x, y, width, height, position, zIndex, order}` (minidom.js:14417-14427, empirically confirmed in the strata JSON) and `scMeta` likewise (:14469-14477). No `rect` key exists → `unwrap_or(0.0)` fires for x/y/width/height on **every entry of every stratum that does match**. `occluded` (read at :1361) doesn't exist in boxObj either (`occluded_by` lives in the separate `occlusions` array, :14533) → always false. TOP_LAYER/BACKDROPS (:14351-14352) are never read by Rust at all.
- Net: the "one Rust-side layout consumer" currently caches **nonzero count, all-zero geometry**. If this is the miniaturized preview of option (b), option (b) loses harder than the proposal argued.

Conclusion: H3's rejection is proven, and its value-as-measurement stands (the 10k-element JS-paint bench is still the right test). The quarantined bug now needs a **contract test on the full `__inspectLayers` JSON shape** (strata names AND boxObj field layout), not just strata names — this is the acceptance-test candidate the task brief pointed at, upgraded.

### H4 — text: variable advance fixes cumulative drift; the derived ink bound is wrong

Checked: `__CHAR_ADVANCES` (minidom.js:2642-2660), `__KERN_PAIRS` (:2664-2682), `__advance` (:2683-2692), `__textWidth` (:2694-2706, kern + letterSpacing), `fillText` (:5547-5573), the full `__GLYPH_5x7` table (:5383-5427), the SVG baseline convention (:13420), and empirical run positions.

What held:
- **The fixed-advance raster is categorically broken, as claimed.** `fillText` advances every glyph `cx += 6 * scale` (hit and miss, :5560/:5572), uppercase-only ink via `str[i].toUpperCase()` (:5559), `scale = Math.max(1, Math.round(fs/7))` (:5556). At fs=16: A_R = 12 px fixed vs layout advances k·fs with k ∈ [0.22, 1.01] (verified table: i/l/j 0.22, space 0.28, m 0.83, W 0.94, digits 0.55, '@' 1.01). My table-average for a-z is k̄ = 0.467 (proposal's 0.50 — close), so E[δ] ≈ 12 − 7.5 ≈ +4.5 px/glyph; a 30-glyph raster line is 360 px where layout wrapped at ~225 px. First glyph already out of its hit box. Confirmed.
- **The variable-advance fix has zero cumulative drift by construction**, and the engine's run positions *are* the proportional advances (empirical: "Hello" run ends at 36.16 = 2.26·16 exactly), so line breaks agree with layout automatically. The baseline convention `y + fs·0.82` exists at :13420 as claimed.
- **The 43-glyph table claim is accurate**: A-Z (26) + 0-9 (10) + `space ! ? . - + :` (7) = 43 (:5383-5427).

What broke:
- **The ink-overflow bound (math d, "worst-case ink loss ≤ ~0.5 px, visually negligible") is wrong by ~11×** — see Math re-derivations. The errors: (a) digits are 5-column bitboxes, not 4 (only '4' is 4-wide, '1' is 3-wide); (b) the real worst violators are not digits but **narrow-advance letters** — `I` (and everything uppercased into it: `i l j`) has a 5-column bitmap with k = 0.28, `f`/`t` likewise (k = 0.28 via 'F'/'T'), `r` (0.33), `-` (0.33), `J` (0.50). At fs=16 (s=2): ink 10 px vs advance 4.48 px for `I` → **5.52 px (55%) of ink clipped**; `f/t/r` lose 4.7-5.5 px; digits lose 1.2 px. (c) The proposal's example "'i' ink is 1 column" is false for the table — `i` uppercases to `I` whose bbox is 5 columns (only '!' is 1-column). (d) `'#'` is cited as a worst violator but is **not in the glyph table** (it has a layout advance, 0.55, and would paint an empty cell — a placeholder-policy item H4 missed).
- Consequence: H4's "honest capability statement" needs a corrected number and an explicit ink policy (clip at advance cell = large legibility loss on narrow letters; x-resample ink to advance width = deterministic and disclosed; collide = overlaps). The mechanism survives; the derived disclosure does not.

### H5 — honesty ladder

Checked: caps manifest (shell.rs:1710-1725), both screenshot notes, the canvas-embed and placeholder paths, AGENTS.md rows, the R3 test.

What held:
- Caps entry `pixel-faithful screenshot / SVG layout diagram only` at shell.rs:1719 ✓ (flipping it only when T1 ships is enforceable).
- T2 is *already true pixels*: drawn canvases embed real PNG data URLs (minidom.js:13377-13395, R3; crc/adler verified by tests/test_r3_pixel_screenshot.py — which decodes IHDR/crc); blank canvases paint the neutral placeholder (:13396-13399). T3/T4 blocks (images → topic 11; iframes decomposed) match the code: `<img>` paints a gray placeholder or URL-referenced SVG image (:13369-13374), `type=hidden` paints nothing (:13385-13388).
- AGENTS.md:176-177 carries the Canvas/iframe and SVG-diagram honesty rows as claimed.
- The metadata-block design is consistent with what the painter can actually count (rastered ops vs skipped subtrees).

What broke (in H5's favor — more drift to police):
- **The Python screenshot note is stale and understates** (D6): shell.py:1378 says "no canvas pixels; images referenced by URL, not inlined; not pixel-faithful" — but the shared `__screenshotSVG()` it just called *does* embed canvas pixels (R3), as the Rust note correctly says (shell.rs:1766: "drawn canvases embedded as PNG data URLs"). The exact "pixels that lie" class H5 targets, in the opposite direction (underclaim). Tier language fixes this once, in both lanes.

Conclusion: PROVEN. The tier ladder is enforceable with what exists; the red-team fixture (image + iframe + CJK) maps onto real code paths (CJK: `__advance` returns full fs for CJK ranges, :2686-2690 — the painter must paint the disclosed placeholder, not Latin ink).

### H6 — dirty-rect screencast

Checked: the `__wrWatch` record shape and lifecycle (minidom.js:761-805), host parity (shell.rs:1930-1975, shell.py:1450-1472), the attach WS route (server.rs:91 `/v1/attach`), mutation→layout invalidation, the watch cap, the bandwidth math.

What held:
- **The watch lane is shared by both hosts** (Rust `watch` arm evals `__wrWatchInstall()`/`__wrWatchDrain(after, limit)`; Python does the same) and the attach WS exists (`server.rs:91`, :429 advertises `ws://…/v1/attach`).
- **Mutation → relayout is guaranteed** (good foundation for box-diffing): every `queueMutation` (13 call sites: appendChild :421, insertBefore :459, removeChild :434, innerHTML :565, characterData :558, attributes :1040/:1060 …) calls `__bumpLayout` (:642-655), which nulls `__layoutCache` and bumps `__layoutVersion` — `__ensureLayout`'s cache check (:2717) therefore never serves stale boxes after mutations. (Also bumped on top-layer promotion :4020/:4032 and scroll :9457.)
- **The bandwidth math survives re-derivation to within 0.01%** (see below) — full-frame streaming at 39.3-118 Mbit/s is infeasible; the dirty-rect example lands at ~0.73 MB/frame → 6.1/18.3 Mbit/s. Merge policy and 0.92 MB full-frame fallback arithmetic check out.
- **Exactness of clipped repaint** is licensed by the (re-derived, valid) associativity corollary, *provided* the collector can reconstruct each rect's op slice and no group-opacity boundary crosses it (H2 constraint 3).

What broke:
- **The existing mutation records cannot drive dirty rects (the question this pass was asked to settle).** `__wrWatch` records are `{seq, type, target: __wrWatchDesc(target), attribute, oldValue, added[], removed[]}` where `__wrWatchDesc` returns a *string* `tag#id.firstClass` (:765-777) — no geometry, no node reference, no path. Records with no id are ambiguous (`"div"` matches thousands); **characterData records target `"#text"`** — unattributable to any element even in principle. So "drain mutation records, map targets → `node.__box`" is not merely "real work" — it is **not derivable from the current record shape**. The good news: the MutationObserver callback *does* hold live nodes at delivery time; the current code discards them into strings. A parallel private collector (`__wrDirtyRects` as the proposal itself specifies) can capture refs/paths at callback time, then union boxes after `__ensureLayout`. That collector is mandatory engine work, not an optimization (proposal's own 1-day estimate is about right; its mechanism sentence overstated the current lane).
- **Edge case the proposal missed:** the log is capped at 500 with `log.shift()` dropping the **oldest** records (:764, :789-791) — under a heavy mutation burst, records silently vanish, so rect-union watermarks can miss regions. The stream's "never lies" property needs the fallback: when the collector detects dropped seqs, ship a full frame (the 4.9 MB one-off already allowed by the fallback rule).
- Also discovered (D9): a second, geometry-less delta lane exists (`__startDeltaRecording`/`__drainDeltaRecords`, minidom.js:660-674, "Engine Delta Recording for ANBF Streaming", records `{tid, kind, content}`) — referenced by neither host shell; the new collector should supersede it rather than add a third lane.

Conclusion: UNCERTAIN as scoped — the math and the exactness argument are proven, but the hypothesis's feasibility rests on building the new collector lane (and the WS protocol evolution it flags itself). The rect-collector seam is still cheap option value; ship T1 stills first.

## Math re-derivations

### (a) Porter-Duff over + associativity + group opacity (H2 math a) — proposal CORRECT, re-derived

From `setPx` (minidom.js:5442-5458), for source alpha a = αs/255, dest alpha da = αd/255, 0 < a < 1:
`oa = a + da(1−a)`; `Co = (Cs·a + Cd·da·(1−a))/oa`. In premultiplied space P = C·α, over is `Po = Ps + (1−a)Pd`, `αo = a + (1−a)da`; de-premultiplying gives exactly the code (a=1 → Co=Cs; oa=0 skipped). ✓

Associativity, re-derived independently. For front f, middle m, back d (premultiplied):
- f over (m over d): inner `P₁ = Pm + (1−αm)Pd`, `α₁ = αm + (1−αm)αd`; outer `P = Pf + (1−αf)P₁ = Pf + (1−αf)Pm + (1−αf)(1−αm)Pd`; `α = αf + (1−αf)αm + (1−αf)(1−αm)αd`.
- (f over m) over d: `P₂ = Pf + (1−αf)Pm`, `α₂ = αf + (1−αf)αm`; since `1−α₂ = (1−αf)(1−αm)` identically, `P = P₂ + (1−α₂)Pd` = the same polynomial; `α = α₂ + (1−α₂)αd` = the same. ∎
Each op is the affine map P ↦ (1−αᵢ)P + Pᵢ on premultiplied tuples; affine maps compose associatively, so any regrouping of a back-to-front sequence that preserves total order yields the identical framebuffer. Consequences 1-2 (exact dirty-rect repaint; group tiles for opacity) follow. ✓

Group-opacity counterexample, re-derived: two opaque children, overlap region, group g = 0.5.
- Per-op folding (αs ← g·αs each): overlap α = 1−(1−0.5)² = **0.75**.
- Group-correct (composite children to α=1, then multiply by g): **0.5**. Folding overestimates alpha exactly where children overlap. ✓ (Constraint 3 — leaf-only folding, scratch tile otherwise — matches CSS isolated-group semantics.)

### (b) Framebuffer + z-list + PNG transient memory (H1 math b) — holds, with a 12 B PNG-size error and an understated encoder-peak

- Framebuffer 1280·720·4 = 3,686,400 B = 3.52 MiB ✓ (largest existing raster 300·150·4 = 180,000 B; ratio 20.48× ✓).
- E[ops] = 10⁴·(0.6 + 4·0.4 + 0.3·3 + 0.05) = 10⁴·3.15 = 31,500 ✓; worst (1+4+3)·N = 80,000 ✓. Caveat from D3: `__lines` are per-run (≈2·words+1 per line), so L is a policy choice (batch runs per line or emit per-run) — the estimate is a model, not a bound.
- SoA 32 B/op → 1.008 MB (E) / 2.56 MB (worst) + 4 B/op node-index (320 KB) → ≤ 2.88 MB ✓. Object-per-op 128 B → 4.0-10.2 MB, correctly rejected.
- Sort: 80,000·log₂(80,000) ≈ 80,000·16.29 ≈ 1.30M comparisons (proposal "×17 ≈ 1.36M" ✓ same class).
- **PNG size — proposal is 12 B short.** zlib stream = 2 (0x78 0x01 — valid: 30721 mod 31 = 0) + stored data 720·(1+4·1280) = 3,687,120 + block overhead ⌈3,687,120/65,535⌉ = 57 blocks ·5 B = 285 + adler 4 = **3,687,411 B**. IDAT chunk adds its own 12 B (len+type+crc). Total = 8 (sig) + 25 (IHDR: 4+4+13) + 3,687,423 (IDAT chunk) + 12 (IEND) = **3,687,468 B**, not 3,687,456 (the proposal's own formula says "+57" but its arithmetic added 45 — it dropped the IDAT header/trailer). Base64 = 3,687,468/3 = 1,229,156 exactly → 4,916,624 chars + 22-char data-URL prefix. Immaterial to every conclusion.
- **Encoder memory — the claim stands and is arguably understated.** The current `__rasterToPngDataURL` builds: `raw` plain array (3.69M elements, :13274-13280), `z` plain array (per-byte pushes, :13281-13296), and inside `__pngChunk("IDAT", z)` two more full copies (`out` and `crcInput`, :13258-13270), then two `png.concat(...)` products (:13300-13302), plus `new Uint8Array(crcInput)` and `new Uint8Array(raw)` spills (:13271, :13297) and the `b64 +=` rope. That is **5-6 simultaneous multi-million-slot plain arrays**: at 4 B/slot (V8 pointer-compressed Smi slots) ≈ 15 MB each → **~75-90 MB worst instantaneous**, vs the proposal's "~30-60 MB". Floor (raw+z+png alone) is ~44 MB. Either way: tens of MB, O(n) concat copies, ~11M+ individual `push` calls — the typed-array rewrite is a hard prerequisite, and the 512 MiB JS cap means this is a copy-cost/CPU argument, not an OOM argument (proposal's framing "hard prerequisite, not polish" — correct).
- Peak painter transient: fb 3.52 + z-list 2.88 + PNG 3.69 + b64 4.92 ≈ **15.0 MB worst** (proposal: 14.7 ✓).

### (c) Dirty-rect bandwidth (H6 math c) — holds; systematic +12 B/rect correction

PNG bytes(w,h) = h·(1+4w) + 6 + 5·⌈h·(1+4w)/65,535⌉ + 57 (stored blocks, content-independent — verified :13281-13296).

- Full frame: 3,687,468 B PNG → 4,916,624 B base64 → **39.33 Mbit/s at 1 fps, 118 Mbit/s at 3 fps — infeasible sustained** ✓ (proposal 39.3/118 ✓).
- Worked example (6 rects): card 240×160 → 153,760 + 6 + 15 + 57 = **153,838 B** (proposal 153,826); ticker 1280×28 → 143,388 + 6 + 15 + 57 = **143,466 B** (proposal 143,454); badge 48×24 → 4,632 + 6 + 5 + 57 = **4,700 B** (proposal 4,688). Each proposal figure is exactly 12 B low — the same dropped IDAT header. Frame total = 4·153,838 + 143,466 + 4,700 = **763,518 B ≈ 0.73 MB** (proposal 763,446; +0.009%) → **6.11 Mbit/s @1 fps, 18.3 @3 fps** ✓. Loopback-fine, remotely capped — conclusion unchanged.
- Merge policy: two 240×160 cards with an 8-px gap → bbox 240×328: raw = 328·961 = 315,208 B vs 2·153,760 = 307,520 B → +2.5% bytes for one fewer frame; area ratio 78,720/76,800 = 1.025 ≤ γ=1.25 ✓ merge. Fallback threshold 0.25·3,687,120 ≈ 0.92 MB ✓.
- Count bound: watch cap 500 records/frame (verified :764) → after merge ≤8 enforced. With the D-finding: dropped-oldest records at cap means the bound is on *delivered* records, not *occurred* mutations — the full-frame fallback must also trigger on seq gaps.

### (d) Text metrics (H4 math d) — drift math holds; ink-overflow bound DISPROVEN, corrected

- Fixed-advance drift: A_R = 6s (verified code); at fs=16, s=2 → A_R=12; δ ∈ [12−1.01·16, 12−0.22·16] = [−4.16, +8.48] ✓. k̄(a-z) = 12.15/26 = **0.467** (proposal 0.50); E[δ] ≈ **+4.5 px/glyph** (proposal +4.0). Cumulative D(30) ≈ 135 px (proposal ~120) — and a 30-glyph line is 360 px of ink where layout wrapped at ~225 px (+60% width error), so line breaks cannot match either. **Fixed-advance page text is categorically broken — confirmed.** ∎
- Variable advance: A_R := A_L ⇒ placement error ≡ 0 by construction; residual ±0.5 px subpixel rounding, non-cumulative ✓; line breaks agree because layout wrapped on Σ A_L ✓ (empirical run positions match advances exactly).
- **Ink overflow — corrected derivation.** Ink width in px = inkW·s, advance = k·fs; overflow iff inkW·s > k·fs. Enumerating the actual 43-glyph bitboxes (minidom.js:5383-5427): inkW('!')=1, '.'/:=2, '1'=3, '4'=4, **everything else (incl. all digits but '1'/'4', all letters via uppercase, ? - +) = 5**. Overflow(fs,k,inkW) = inkW·s − k·fs, with s = max(1, round(fs/7)):
  - fs=16 (s=2): digits (k=0.55, inkW=5): 10 − 8.8 = **1.2 px**; `I`/`i`/`l`/`j` (k=0.28): 10 − 4.48 = **5.52 px (55% of ink)**; `f`/`t` (0.28→'F'/'T'): 5.52 px; `r` (0.33): 4.72; `-` (0.33): 4.72; `J` (0.50): 2.0; `T`/`F` (0.61): 0.24; `E` (0.66): fits.
  - Structure: overflow iff inkW ≳ 7k·(fs/7s) ≈ 7k at scale — for `I`, 7k = 1.96 < 5 → **overflows at every size**; for digits 7k = 3.85 < 5 → overflows at every size. This is structural, not a small-font artifact.
  - Corrected honest bound: worst-case right-edge ink loss at fs=16 is **~5.5 px on a 10-px glyph (55%)** for narrow letters, ~1.2 px for digits — not "≤ ~0.5 px, visually negligible". The proposal also used inkW=4 for digits (most are 5) and cited '#' which has no glyph. The capability statement must instead disclose an ink policy: clip at the advance cell (large loss on narrow letters), or deterministically x-resample ink to the advance width (recommended: keeps all ink, deterministic, disclosed), or allow collision. Non-glyph chars with layout advances (`# , / ; @ "…`) paint empty cells — the H5 metadata should count them like CJK placeholders.

### (e) H2 counterexample — corrected derivation (proposal's version is CSS-invalid)

Proposal's setup: A (`position:relative; z-index:auto`), child A1 (`position:absolute; z-index:10`), sibling B (`position:relative; z-index:1`). Claim: CSS paints A1 below B.
Re-derivation per CSS2.1 §9.9.1/App. E: `z-index:auto` on a positioned element does **not** create a stacking context. A1's nearest stacking-context ancestor is therefore the **root**, and root-level ordering is by z among positioned descendants: A1(z:10) paints **above** B(z:1). A flat global sort by (class, z, seq) gives the same answer. The proposal's counterexample demonstrates nothing — worse, an implementer who treated `z:auto` as a context root would paint A1 below B, which *is* the CSS-wrong answer.

Corrected counterexample: A (`position:relative; z-index:0`), child A1 (`position:absolute; z-index:10`), sibling B (`position:relative; z-index:1`). Now A **is** a stacking context; root ordering compares contexts A(0) < B(1), so B's whole subtree paints above A's whole subtree — including A1(10). Flat sort by z: A1(10, class 2) > B(1, class 2) → A1 above B → **wrong pixels**. The context path in K is exactly what prevents this; the context rule must be "positioned **and** integer z-index (0 included); z:auto never captures". ∎ (One word changed; the design conclusion survives, the spec derivation did not.)

## Counterexamples & edge cases

1. **`z-index:auto` capture (H2)** — the proposal's own counterexample, corrected above. The flat-sort mistake is real but requires an *integer* z on the parent.
2. **Narrow-glyph ink (H4)** — `'I'`-class glyphs at fs=16: 10 px ink in a 4.48 px cell. Any of clip/collide/resample is a visible product decision; only resample keeps "ink cell ⊂ advance box ± 0" honest *and* legible.
3. **Group opacity overlap (H2 constraint 3)** — 0.75 vs 0.5 alpha, re-derived and confirmed; dirty-rect exactness additionally requires the collector to detect a group-opacity boundary crossing the rect (else the tile must expand to the whole group).
4. **The 8-px `__box`/`__lines` split (D2)** — margin:0 (shift corrupts boxes), default 8 (corrupts lines), margin:40 (double-applies to boxes). Every page, not an edge case. Any z-order fixture with text also exercises this; fix before painter work or fixtures fight a phantom.
5. **Watch-lane record loss (H6)** — cap 500 drops *oldest*; seq-gap detection must force a full frame, else the stream silently lies by omission (the one way the "never lies" property can break inside the engine).
6. **characterData records target `"#text"` (H6)** — even with ids everywhere, text mutations are unattributable in the current record shape; the collector must capture the parent element at delivery time.
7. **SVG alpha drop (D7)** — `__screenshotSVG` paints `rgba(0,0,0,0.9)` as `#000000`: today's diagram *overstates* overlay opacity; the pixel painter must thread α through `setPx` (which supports it) instead of `__colorHex`.
8. **Engine absolute-positioning semantics (D8)** — `top:0;left:0` resolves at the flow cursor (empirical (8, 39.2)); paint order can be CSS-correct while geometry is engine-approximate — fixtures and disclosures must say which truth they test.
9. **`'#'`-class gaps** — layout advance exists, glyph doesn't (also `, / ; @ ( ) "`); uppercase-folding maps `i l j` onto `I`'s wide bitmap. The metadata block needs a "chars-with-advance-but-no-ink" counter, not just a "non-Latin" one.
10. **Stored-block PNG is content-independent** (verified) — bandwidth math can't be improved by "compression" without changing the encoder; any future deflate upgrade changes every number in H6 (disclose the model's dependence).

## Discovery

New findings beyond brief + proposal (all verified this pass):

- **D1 — Butterfly cache is fully degenerate, not just 2-strata short.** runtime.rs:1352-1360 expects `node.rect.{x,y,width,height}`; `__inspectLayers` boxObj (minidom.js:14417-14427) and scMeta (:14469-14477) are flat. Every cached rect is (0,0,0,0); `occluded` always false (field absent — occlusion data lives in the separate `occlusions` array, :14533); TOP_LAYER/BACKDROPS strata (:14351-14352) never read by Rust. Live in the `layers` command (shell.rs:1402-1403) which reports `butterfly_rects_count` as if meaningful. Upgrades the task brief's "acceptance-test candidate": the contract test must pin the **whole JSON shape** (strata names + boxObj field layout + the extra strata), and `sync_butterfly_layout` is currently a count-only, geometry-free cache in practice.
- **D2 — `__box`/`__lines` 8-px coordinate split (painter-blocking).** Hardcoded `bodyMargin = 8` (minidom.js:3233) post-shift applied to `__box` only (:3249-3254); `__lines` never shifted; unconditional (applies with margin:0; double-applies with explicit margins). Empirical: `__screenshotSVG` paints text 8 px outside its own box today (card rect at x=8, text at x=0). This is the first acceptance test the paint pipeline should run: *every text line origin must lie inside its element's box* — currently fails on every page.
- **D3 — `__lines` are per-run records** (words + whitespace runs), not per-line; whitespace-only runs already skipped by the painter (:13416). Affects op-count models and the blit loop shape (batch per line is natural).
- **D4 — `'#'` absent from the 43-glyph table** (and the H4 math cited it); 1-column-ink example is `'!'`, not `'i'` (which folds to 5-column `I`).
- **D5 — Python screenshot note understates reality** (shell.py:1378 "no canvas pixels" vs R3 embeds at minidom.js:13377-13395 and the Rust note shell.rs:1766) — disclosure drift in the *underclaiming* direction; H5's tier language is the systematic fix.
- **D6 — `__screenshotSVG` drops alpha** (`__colorHex` discards it; empirical `rgba(0,0,0,0.9)` → `#000000`) — today's diagram overstates overlay opacity; the pixel painter must honor α via the existing source-over algebra.
- **D7 — Engine `position:absolute` resolves offsets against the flow position, not the ICB** (empirical (8, 39.2) for `top:0;left:0`) — geometry approximation to disclose next to the (new, correct) paint order.
- **D8 — A second geometry-less delta lane exists** (`__startDeltaRecording`/`__drainDeltaRecords`, minidom.js:660-674, ANBF streaming deltas `{tid,kind,content}`) — unused by both host shells; H6's collector should supersede it rather than add a third lane.
- **D9 — Mutation→layout invalidation is sound** (`queueMutation` → `__bumpLayout` at :674/:642-655, 13 call sites, nulls `__layoutCache`) — repaint-after-mutation is never stale; box-diff dirty rects are well-founded.
- **D10 — No eval result-size cap in doshgentv8** (lib.rs tests exercise 64 MB strings); 512 MiB default JS memory cap (config.py:169-175) — bytes-out seam is viable at 4.9 MB/frame; the encoder rewrite is a copy-cost prerequisite, not an OOM one.
- **D11 — `.venv` stale-copy drift is latent, not live**: site-packages minidom.js differs by 5,289 lines (missing host-trust token, WebRTC/Audio cloaking), but the editable install resolves to the repo copy (empirical import check). Hazard: any reinstall/order change flips which file Python runs; the golden cross-lane test (H1) should also assert `len(MINIDOM_JS)` or a hash on both lanes.
- **D12 — R1/R3 tests still run on the banned engine**: `tests/test_r1_canvas_raster.py:15` and `tests/test_r3_pixel_screenshot.py:17` import `from quickjs import Context` (bench note at benchmarks/bench-heavy-sites-v8-20261107.md:88 confirms non-migration). The painter's new tests must target the doshgentv8 facade (this pass's harness pattern: `DoshContext` + `ctx.eval(MINIDOM_JS)` + `__load(html_to_tree(html), url)`) or they validate nothing the product runs.
- **D13 — z-index does cascade** (template entry minidom.js:2527 + generic merge :2534-2555; empirical `getComputedStyle → "10"`) — the painter's z-class walk has real input data today; only the *ordering* is missing, not the values.

## Verification trail

Commands run this pass (repo root `/Users/asishsharma/dosh-browser`), all findings file:line-cited above:

1. `grep -n "L3_POPOVER|L4_OVERLAY|L3_OVERLAY|L4_HIDDEN|..." dosh-browser-core/src/runtime.rs` → :1346; `... webresearch/engine/minidom.js` → :14346-14350, :14433-14484, :14545-14549. Read runtime.rs:1320-1400 (sync_butterfly_layout full body), shell.rs:1385-1415 (`layers` caller), minidom.js:14330-14530 (`__inspectLayers` full walk, boxObj literal, occlusion loop).
2. `grep -n "rect:|\"rect\"" webresearch/engine/minidom.js` → only :5580 (canvas path cmd) and :14630 (a different query API's nested rect — **not** the strata payload); boxObj/scMeta literals read at :14417-14427/:14469-14477.
3. Empirical harness (×4 runs, doshgentv8 Python facade, repo minidom.js, `html_to_tree` + `__load`): (i) card fixture → box (8,8) vs lines (0,0) + SVG rect x=8 vs text x=0; (ii) margin:0 → box (8,8)/lines (0,0); margin:40 → box (48,48)/lines (40,40); (iii) fixed-banner-then-hero → SVG emission order banner-before-hero; (iv) modal z:10 → `computedZ "10"`, L3 entry flat `{selector,tag,label,x,y,width,height,position,zIndex,order}`, occlusions 0 (explained by D7 geometry).
4. z-index audit: `grep -in "z-index|zIndex"` over minidom.js → complete read list (:2527, :14407-14408, :14426, :14452, :14534, :14516-14517); `grep -n "\.sort("` → :2366, :4533, :4703, :10110 only; `__screenshotSVG` paint walk read :13313-13425 (document-order recursion :13423; no z read).
5. PNG encoder read :13235-13310 (`__pngChunk` :13254-13272 incl. crcInput duplicate; `raw` :13274; stored blocks :13281-13296; concats :13300-13302; b64 :13304-13309); R1 `setPx`/`fillRectPx`/`strokeRectPx` :5428-5475; `fillText` :5547-5573; `__GLYPH_5x7` :5383-5427 (43 glyphs counted).
6. Text metrics read :2642-2706 (`__CHAR_ADVANCES`, `__KERN_PAIRS`, `__advance`, `__textWidth`); disclosure :2252-2266; `__layoutInfo` :3288 (boxes = count); `__box`/`__lines` writers :2760, :2808, :2927/:2944, :2991-3016, :3153, :3189; shift loop :3233, :3249-3254; `__bumpLayout` :642-655; `queueMutation` call sites :421/:434/:459/:558/:565/:1040/:1060.
7. `__wrWatch` lane read :755-805 (record shape, `__wrWatchDesc` :765-777, cap 500 + shift :789-791, observe options incl. characterData); Rust `watch` arm shell.rs:1930-1975; Python shell.py:1450-1472; `/v1/attach` server.rs:91/:429; second delta lane :658-700 (`__startDeltaRecording`/`__drainDeltaRecords`, no host references: grep across webresearch/*.py and dosh-browser-core/src/*.rs empty).
8. shell.rs:1710-1775 (caps manifest :1719, screenshot arm :1743-1764); shell.py:1355-1385 (same eval :1367, stale note :1378); AGENTS.md:174-179 (Canvas/SVG rows); protocol.rs:195-215 (DoshButterflyRect); config.py:112-125 (QuickJS ban) and :165-175 (512 MiB cap); runtime.rs:1-24 (include_str); runtime.py:53-89 (DoshContext + MINIDOM_JS), :439 (eval).
9. `.venv` drift: `diff .venv/lib/python3.14/site-packages/webresearch/engine/minidom.js webresearch/engine/minidom.js` → 5,289 changed lines (first hunk: missing `__HOST_TOKEN` block); import resolution check → repo copy; `_editable_impl_webresearch.pth` → repo root.
10. Tests/benchmarks: `grep -n quickjs tests/test_r1_canvas_raster.py tests/test_r3_pixel_screenshot.py` → :15/:17; benchmarks/bench-heavy-sites-v8-20261107.md:85-92 (legacy quickjs note), :29-38 (reddit 0.1s, youtube 0.78s); ls benchmarks/ (file exists).
11. No V8-version check between the Python `.so` and the Rust core's embedded V8 was performed (no prebuilt `dosh` binary found) — the cross-lane golden test's byte-identity remains a P1 assumption to pin by running both lanes, per H1's own prove/disprove criterion.

Overall: H1, H2, H3, H5 proven (H2 with a corrected derivation; H3 with strengthened evidence); H4's mechanism proven but its derived honesty bound disproven and replaced; H6's math proven but its feasibility downgraded to "requires a new engine-side collector lane". The single most valuable next artifact is the `__inspectLayers`-shape contract test (D1) plus the `__lines`-shift fix (D2) — both are preconditions for any painter, both are cheap, and both convert the repo's drift disease into regression gates, exactly as the proposal intends.
