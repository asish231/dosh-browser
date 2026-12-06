# Proposal — Pixel-Raster Pipeline (v1)

## Internal reasoning

**What the audit evidence actually implies.** The gap is not "no rasterizer" — the repo already has every organ needed for true pixels: a real Canvas 2D raster with source-over compositing (R1, `minidom.js:5428-5688`), a spec-complete PNG encoder (R3, `minidom.js:13235-13310`), a computed layout tree (`node.__box` = {x,y,width,height}, `node.__lines` = {x,y,h,text}), and a top-layer/occlusion model (R4, `__inspectLayers` at `minidom.js:14338`). What is missing is the *connective stage*: nothing walks the layout tree and paints page content into a page-sized raster. `__screenshotSVG` (minidom.js:13313) walks the DOM and emits an SVG *diagram* whose text is rendered by the viewing app's font stack — the engine has never placed text ink itself at page scale, and it has never decided paint order beyond document order.

**The single most load-bearing architectural fact** (verified this turn): the "two consumers, one pipeline" convergence the brief demands *already exists at the JS level*. Both lanes evaluate the same `minidom.js` inside the same home-grown V8 (doshgentv8) — the Rust shell boots minidom.js in doshgentv8-core (`runtime.rs:3`), the Python lane uses the `DoshContext` facade (`webresearch/engine/runtime.py:62,439`), QuickJS is banned (`config.py:117-121`, benchmarks/bench-heavy-sites-v8-20261107.md), and both screenshot commands already call the identical `__screenshotSVG()` (shell.rs:1750/1760, shell.py:1367). So architecture option (a) — a JS paint pass inside minidom.js — is not a new architecture; it is the incumbent one. The topic's real work is upgrading the shared painter, not choosing a lane.

**What lane drift looks like in practice — evidence, not theory.** The one Rust-side layout consumer that exists today, `sync_butterfly_layout` (runtime.rs:1341-1383), reads strata named `"L3_POPOVER", "L4_OVERLAY"` while minidom.js emits `"L3_OVERLAY", "L4_HIDDEN"` (minidom.js:14349-14350). Those two strata deserialize as absent → the Rust rect cache silently receives zero L3/L4 rects. This is the repo's lane-drift disease caught in the act, in exactly the subsystem this topic would grow: a Rust-side renderer over serialized layout (option b) would multiply this class of bug by ~100× (it needs colors, borders, text lines, fonts — not just rects). Additionally the installed `.venv` copy of minidom.js already differs from the repo copy — deployment drift on top of code drift. Both facts argue that the *contract* between JS and host must be bytes-out (a finished PNG), never layout-semantics-out.

**What a naive solution gets wrong.**
1. *Naive paint order:* keep the document-order walk and "add z-index sorting later." Wrong: a fixed overlay that appears early in the DOM paints under later content today; the painter needs a z-class-ordered op list (derived in H2), and the flat global sort the naive fix would use is itself wrong for nested positioned+z-index chains (counterexample derived in H2).
2. *Naive text raster:* reuse `fillText` as-is for page text. Categorically wrong, provable: `fillText` advances every glyph a fixed `6·s` px (uppercase-only 5×7 microfont, minidom.js:5555-5572), while the layout engine's advances are proportional (`__CHAR_ADVANCES`, k ∈ [0.22, 1.01]·fs, minidom.js:2642-2660). At fs=16 the mean drift is ~4 px *per glyph* — the first glyph already leaves its hit box; by glyph 30 the run is ~120 px off (derived in H4/d). The raster must adopt the layout advance per glyph, not a fixed cell.
3. *Naive memory:* reuse `__rasterToPngDataURL` on a 1280×720 raster. It builds the scanline stream as a plain JS array and `concat`s chunks (minidom.js:13273-13307) — fine at canvas scale (180 KB), a 16× blowup (~15-60 MB transient, with O(n) concat copies) at page scale. The encoder needs a typed-array rewrite before any page raster exists (bounded in H1/math b).
4. *Naive screencast:* send full frames. The encoder is stored-block deflate — PNG size ≈ raw RGBA size, content-independent — so a full 1280×720 frame is ~3.7 MB binary / ~4.9 MB base64 → 39 Mbit/s at 1 fps (derived in math c). Dirty rects are not an optimization; they are the only thing that makes a stream viable.
5. *Naive honesty:* ship "screenshots now pixel-faithful!" The project's honesty rules require the opposite: a tiered caps statement that says exactly what is rastered (boxes, solid colors, borders, Latin bitmap text) and what is not (images until topic 11, iframes, non-Latin scripts, shaping), enforced in the caps manifest (shell.rs:1719 today) and in PNG metadata.

**What THIS architecture rewards.** One shared JS file executed by one engine in both lanes; small, disclosed, deterministic code (no randomness anywhere in the raster — R1 discipline); host seams that carry bytes/strings not semantics; and hermetic Python tests that eval minidom.js directly (the R1/R3 test pattern). The proposal below is therefore shaped as: all pixel logic in minidom.js, hosts capture bytes, and a cross-lane golden-PNG test pins the two lanes to identical output — turning the drift disease's cure into a regression gate.

---

## Hypotheses

### H1 — Architecture: the paint stage is a single JS pass in minidom.js (`__paintPage`), hosts capture PNG bytes

**Mechanism.** Add to minidom.js: (1) `__buildZList(doc)` — walk the laid-out tree (after `__ensureLayout`), emit paint ops (background rect, ≤4 border edge rects, text-line runs, replaced-content ops) with the H2 sort key; (2) `__paintPage(w, h)` — allocate a page-sized Uint8ClampedArray raster (same `{w,h,pix}` shape R1 canvases use), composite ops back-to-front with the existing `setPx` source-over algebra (clipped to viewport), embed canvas/WebGL rasters via the existing R1 drawImage path; (3) `__screenshotPNG(w, h)` — encode via a typed-array rewrite of `__rasterToPngDataURL` and return `{pngBase64, width, height, metadata}` where `metadata` enumerates rastered vs decomposed content (tier block, H5). Both hosts swap their `__screenshotSVG()` call for `__screenshotPNG()` and write bytes; the SVG diagram remains available as an explicit `mode: "diagram"` fallback (it is genuinely useful for text-exact debugging and must not silently die).

**Predicted outcome.** One code path, zero new Rust/Python rendering logic; the seam carries a finished base64 PNG + a JSON metadata block — no layout semantics cross the seam, so there is nothing to drift. A cross-lane golden test (same fixture → sha256-identical PNG from Python `DoshContext` and Rust `dosh` shell) passes from day one and becomes the anti-drift gate. The `runtime.rs:1346` strata-name bug stays quarantined in the (separate) butterfly path, with a contract test added.

**Feasibility.** Effort: ~4-7 days (z-list 1-2, painter 1-2, typed-array encoder 1, host swap + caps 0.5, tests 1-2). Risk: low-moderate — every primitive already exists and is test-covered; the new code is composition. The QuickJS import in the R1/R3 tests is drift-adjacent (bench note: legacy quickjs tests not yet migrated) — new tests should target the doshgentv8 facade to avoid validating on a banned engine.

**Evidence that would prove/disprove.** Proven if the golden cross-lane test yields byte-identical PNGs on ≥10 fixtures (incl. the H2 z-order fixtures and the H4 text fixtures) and peak transient allocation stays within the math-(b) bound on a 10k-element fixture. Disproven if the V8 facade (Python) and doshgentv8-core (Rust) disagree on any observable (e.g., `Uint8ClampedArray` clamping semantics, string size limits through the eval seam) — that would force the hybrid H3.

**Math (b) — framebuffer + z-list memory bound, 1280×720, 10k-element DOM.**

*Framebuffer.* RGBA 8-bit: 1280·720·4 = 3,686,400 B = 3.52 MiB. (Largest existing raster is 300·150·4 = 180,000 B — the page buffer is 20.5× larger; R1 allocation discipline scales.)

*Z-list.* Each element contributes: ≤1 background op, ≤4 border-edge ops, L text-line ops (one per `__lines` record), ≤1 replaced op. With N = 10,000 elements and fractions f_bg = 0.6, f_border = 0.4, f_text = 0.3, L = 3, f_replaced = 0.05:

  E[ops] = N·(f_bg + 4·f_border + f_text·L + f_replaced) = 10⁴·(0.6 + 1.6 + 0.9 + 0.05) = 31,500 ops.

Worst case (every element bg + 4 borders + 3 lines): 8·N = 80,000 ops.

Struct-of-arrays record (Float32Array columns x, y, w, h, z, r, g, b+a packed) = 32 B/op:
  E: 31,500 × 32 B = 1.008 MB. Worst: 80,000 × 32 B = 2.56 MB, + node-index Uint32Array (4 B/op) = 320 KB → z-list ≤ 2.88 MB.
(A JS object-per-op at ~128 B would cost 4.0-10.2 MB — rejected; SoA mandated.)

Sort: 80,000 ops × log₂(80,000) ≈ 80,000 × 17 ≈ 1.36M key comparisons — low-ms in V8, screenshot-time only.

*PNG transient.* Raw scanlines = 720·(1 + 4·1280) = 3,687,120 B. Stored blocks: ⌈3,687,120/65,535⌉ = 57 blocks × 5 B = 285 B; zlib header+adler = 6 B; chunks = 8 (sig) + 25 (IHDR) + 12 (IEND) + 12 (IDAT hdr) → **PNG ≈ 3,687,456 B**; base64 = ⌈4/3·PNG⌉ ≈ 4,916,608 B.

*Peak.* fb 3.52 MB + z-list 2.88 MB (worst) + PNG buffer 3.69 MB + b64 string 4.92 MB ≈ **14.7 MB worst-case, ~13 MB typical** — all transient, freed after capture. Without the typed-array rewrite, the current plain-array encoder holds the 3.7M-element `raw` array plus `concat` copies (minidom.js:13285-13307): a packed-Smi generic array ≈ 4 B/elem ≈ 15 MB, plus concat assembly ≈ another 3.7-7.4 MB, plus the += base64 string ≈ 4.9 MB×2 — **~30-60 MB transient and O(n) copy overhead: the rewrite is a hard prerequisite, not a polish item.**

### H2 — Paint order: a z-list sorted by (stacking-context path, z-class, z, DOM seq) reproduces CSS2 App. E for the engine's subset; today's document-order painter is provably wrong

**Mechanism.** Emit ops with key K = (ctxPath, class(z), z, domSeq), where class(z) ∈ {0: z<0, 1: z=0/auto, 2: z>0} and ctxPath is the chain of stacking-context ancestors (context root = html, plus positioned elements with z-index ≠ auto; the engine's supported subset: position static/relative/absolute/fixed + z-index). Paint back-to-front: root background → per context: [negative-z child contexts, ascending-negative] → block backgrounds/borders (tree order) → floats → inline/text ops → z:0/auto positioned (tree order) → positive-z child contexts ascending. Top layer last, each `::backdrop` painted immediately below its owner (promotion model already exists, minidom.js:4010-4030).

**Predicted outcome.** The class of "modal invisible / menu under hero" bugs disappears at the paint level; occlusion reported by `__inspectLayers` (which already compares zIndex-then-order, minidom.js:14516) finally agrees with what pixels show.

**What the naive fix gets wrong (derived).** A *flat global* sort by (class, z, DOM seq) is insufficient once z-index chains nest. Counterexample: parent A (`position:relative; z-index:auto`) with child A1 (`position:absolute; z-index:10`); sibling parent B (`position:relative; z-index:1`). Per CSS, B's whole subtree paints above A's whole subtree — B(z:1) > A(auto context), so A1(z:10) is *below* B. A flat sort puts A1 (z=10, class 2) above B (z=1, class 2): wrong. The context path in K is what makes it right; this is exactly the mistake the naive one-line "sort by z-index" patch would ship.

**Math (a) — source-over algebra and the ordering/associativity constraint.**

*Operator.* Each op writes source (Cs, αs) over framebuffer (Cd, αd). `setPx` (minidom.js:5442-5458) implements, for 0 < αs < 1:

  αo = αs + αd·(1−αs);  Co = (Cs·αs + Cd·αd·(1−αs)) / αo.

Derivation that this is Porter-Duff *over*: in premultiplied space P = C·α, over is Po = Ps + (1−αs)·Pd, αo = αs + (1−αs)·αd. De-premultiply: Co = Po/αo = (Cs·αs + (1−αs)·Cd·αd)/αo — identical to the code (αs=1 collapses to Co=Cs; αo=0 skipped). ∎

*Associativity (grouping-independence).* Premultiplied over for two layers f (front), m (middle), d (back):
  f over (m over d):  P = Pf + (1−αf)Pm + (1−αf)(1−αm)Pd;  α = αf + (1−αf)αm + (1−αf)(1−αm)αd.
  (f over m) over d:  Pfm = Pf + (1−αf)Pm, αfm = αf + (1−αf)αm; note 1−αfm = (1−αf)(1−αm), so P = Pfm + (1−αfm)Pd = Pf + (1−αf)Pm + (1−αf)(1−αm)Pd and α = αfm + (1−αfm)αd = the same. ∎
Since each composite is an affine map P ↦ (1−αi)P + Pi on premultiplied values, and affine compositions are associative (function composition), **any regrouping of a back-to-front op sequence that preserves the total order yields the identical framebuffer.**

*Consequences (the ordering/associativity constraint for the proposed paint order):*
1. **Exact dirty-rect repaint:** compositing is per-pixel, so re-running the same ordered op list clipped to a region R is pixel-identical to a full repaint inside R — the screencast (H6) is exact, not approximate, *provided* R's op set is reconstructible and no group-opacity boundary crosses R (see 3).
2. **Group tiles are licensed:** a stacking context's ops form a contiguous subsequence of the total order, so painting them into a scratch tile and compositing the tile once is equivalent (associativity) — this is what makes `opacity < 1` on positioned subtrees tractable.
3. **The constraint on opacity:** group opacity g must multiply the *result's* alpha, not each op's αs. Counterexample: two overlapping opaque children in a group with g = 0.5 — per-op folding gives overlap α = 1−(1−0.5)² = 0.75; group-correct is 0.5. So the painter's contract is: per-element `opacity` MAY fold into source alpha only for leaf ops; any element with opacity < 1 **and painted descendants** requires a scratch tile. (If T1 ships without group tiles, elements with opacity<1 that have painted descendants must be disclosed as a tier limit — the honest statement, not silent wrongness.)

**Feasibility.** Effort: ~2-3 days (z-class walk + key emit ~1, sort + context path ~1, fixtures ~1). Risk: low — the engine's positioning subset is small; the one open audit item is whether transitions/`transform` create contexts in this engine (researcher must grep; if yes, context detection adds one clause).

**Evidence that would prove/disprove.** Proven by fixture tests whose expected pixel rows are hand-derived: (i) fixed overlay early in DOM paints over later content; (ii) negative z-index paints under in-flow blocks; (iii) the nested A/B counterexample above; (iv) float-under-inline ordering. Disproven if any fixture's CSS-correct expectation (per CSS2 App. E) mismatches the raster.

### H3 — (Rejection-leaning alternative) Rust-side rasterizer over serialized layout — predicted to lose on drift, kept to prove the trade-off

**Mechanism.** Extend `sync_butterfly_layout`-style serialization (runtime.rs:1341-1383) to carry colors/borders/text, rasterize in Rust over `DoshButterflyRect`-packed memory (24 B/rect, protocol.rs:200-209), PNG via a Rust deflate crate.

**Predicted outcome (why it loses).** (1) The payload is no longer rects: a faithful paint needs bg color, 4 border widths+colors, per-line text with font-size/weight/color, image refs — i.e., a second CSS engine consumer in Rust; the JS side still computes all of it, so serialization (~1 MB JSON per frame at ~100 B/box) dominates and you pay double maintenance. (2) The drift evidence is already in the repo: the strata-name mismatch (runtime.rs:1346 vs minidom.js:14349-14350) shows the *only* existing Rust-side layout consumer silently reads zero rects for 2 of 5 strata — a second renderer multiplies exactly this bug class. (3) The speed argument is weak at screenshot cadence: JS paint of 31.5k ops is low-ms (math b); screenshots are invoked at human/agent cadence, not 60 fps. (4) The no-Chromium/home-grown rule is satisfied by both options — but the repo's architecture reward (one shared file, one engine, both lanes) is H1's.

**Feasibility.** Effort: 2-3 weeks realistic (payload schema, Rust painter, double tests), risk high (permanent dual-maintenance). **This hypothesis deserves testing only as a *measurement*: bench the JS painter at 10k elements; if a screenshot exceeds ~500 ms wall, the hybrid H3′ (JS paint → hand raster to Rust via a zero-copy seam for encode+capture) is the fallback that keeps semantics in ONE place.** The measurement, not the architecture, is what this hypothesis contributes.

### H4 — Text rasterization: variable-advance microfont with per-glyph clipping gives zero cumulative drift; the honest Latin-only/uppercase-ink cap is derivable, not vibes

**Mechanism.** The page painter blits the existing 5×7 microfont (scaled s = max(1, round(fs/7))) but advances each glyph by the *layout engine's* advance A_L(ch) = k(ch)·fs (+ kern pair + letterSpacing, minidom.js:2683-2700), placing the cell at x_i = round(Σ_{j<i} A_L(ch_j)) with baseline y + fs·0.82 (the same convention `__screenshotSVG` uses for SVG text, minidom.js:13413). Ink is clipped to the advance cell where it overflows.

**Math (d) — text-metric fidelity bound.**

*Model.* Layout advance A_L(ch) = k(ch)·fs; k ∈ [0.22, 1.01] from `__CHAR_ADVANCES` (space 0.28, i/l/j 0.22, m 0.83, W 0.94, digits 0.55). Current raster advance: A_R = 6·s fixed, uppercase-only glyph set (43 glyphs: A-Z, 0-9, space, ! ? . − + :), ink width inkW(ch) ∈ [1, 5] px-cell columns (e.g. 'i' ink is 1 column, 'm' 5).

*Fixed-advance drift (the naive path, quantified).* Per-glyph error δ(ch) = A_R − A_L(ch). At fs=16: s=2, A_R=12 → δ ∈ [12−1.01·16, 12−0.22·16] = [−4.16, +8.48] px. Cumulative placement error after n glyphs: D(n) = Σ_{i≤n} δ(ch_i). For typical lowercase-heavy English, E[k] ≈ 0.50 → E[A_L] ≈ 8.0 px → E[δ] ≈ +4.0 px/glyph. **Fidelity criterion** |D(n)| ≤ 1 px (glyph must stay inside its hit box) is violated at n = ⌈1/4⌉ = 1: the *first glyph* already misplaces; D(30) ≈ 120 px — beyond half a 240-px card. Conclusion: fixed-advance page text is not "approximately right," it is categorically broken. ∎

*Variable-advance bound (the proposed path).* Set A_R(ch) := A_L(ch). Then placement error e_i = Σ_{j<i}(A_R − A_L) ≡ 0 by construction — **zero cumulative drift**; residual error = subpixel rounding only, |e| ≤ 0.5 px, constant (non-cumulative). Line breaks agree with layout automatically because layout wrapped on Σ A_L. Remaining error source — ink overflow: overlap iff inkW(ch)·s > A_L(ch) ⇔ inkW(ch) > 7·k(ch)·(fs/(7s)) ≈ 7·k(ch) for fs ≥ 7 (since s = round(fs/7) → s/fs → 1/7). Enumerating the 43-glyph table: worst violators are 4-5-column digits/'#' with k = 0.55 → 7k = 3.85 < inkW 4-5 → per-glyph ink truncation T = inkW·s − 0.55·fs, maximized at the s-jump (fs=7: T = 4−3.85 = 0.15 px; fs=14: T = 8−7.7 = 0.3 px; fs=16: T = 8−8.8 < 0 → fits). **So with clipping, worst-case ink loss ≤ ~0.5 px on a 4-5 px glyph — visually negligible and exactly disclosable.** ∎

*The honest capability statement (derived, tier T1).* "Text renders as a deterministic 5×7 bitmap (scaled), Latin A-Z/0-9/basic punctuation only; **ink is uppercase-only** (case preserved in DOM/text output, not in ink — `fillText` uppercases, minidom.js:5559); per-glyph advance equals the layout engine's proportional advance+kern, so glyph positions match hit boxes within 0.5 px; narrow-glyph right-edge ink may be clipped ≤ 0.5 px; no shaping, no non-Latin scripts (non-Latin chars paint their layout-width box empty — visible placeholder policy TBD by researcher)."

**Predicted outcome.** A click-target correspondence test passes: the element whose ink covers pixel (x,y) is the element layout says occupies (x,y). Text in screenshots becomes machine-checkable (vision models read 5×7 bitmap text at s≥2 reliably).

**Feasibility.** Effort: ~1-2 days (variable-advance blit + clip ~1 day, tests 0.5-1). Risk: low. The microfont remains what it is — a *disclosed* bitmap, not a font rasterizer; the honesty win is that its placements now obey layout truth.

**Evidence that would prove/disprove.** Proven by: (i) golden pixel rows for a fixture with mixed narrow/wide text; (ii) property test — for random Latin strings, every glyph's ink cell ⊂ its layout advance box ± 0.5 px (the bound above); (iii) hit-box test: `document.elementFromPoint`-equivalent on the raster matches `node.__box` occupancy. Disproven if any prefix-sum of raster advances ≠ layout's (would indicate a missed kern/letterSpacing term).

### H5 — Coverage honesty ladder: tiered caps-manifest + PNG metadata block; "never lie with pixels" is enforceable, not aspirational

**Mechanism.** Tiers: **T1** = boxes + solid backgrounds/borders/radius + Latin bitmap text + form-control labels (the H2/H4 painter output). **T2** = canvas 2D + WebGL rasters composited at their layout boxes — *already true pixels today* (R1/R2/R3; embed path exists at minidom.js:13375-13395). **T3** = images fetched-and-drawn — blocked on topic 11 (subresource loading); until then `<img>` paints the disclosed neutral placeholder (as `__screenshotSVG` already does for blank canvases, minidom.js:13396-13399) plus URL in metadata, never a faked image. **T4** = iframe compositing — iframe boxes paint as disclosed decomposition placeholders with frame URLs; pixels await frame-doc compositing (out of T1 scope). Each screenshot result carries a `metadata` JSON: `{tier: "T1", rastered: ["boxes","solid-colors","borders","latin-bitmap-text","canvas2d","webgl"], decomposed: {"images": [urls…], "iframes": [urls…], "scripts_hidden": true}, text: "uppercase-5x7-bitmap, latin-only, advance-faithful"}`. The caps manifest (shell.rs:1719 today) flips from "pixel-faithful screenshot: unavailable" to the tier statement — *only when T1 ships*; the diagram mode keeps its own entry.

**Predicted outcome.** Vision-model verification of "did the checkout page render" becomes possible *with a truthful contract*: the model knows the screenshot is layout-faithful, color-faithful, text-bitmap-faithful, and that images are placeholders. AGENTS.md Canvas/SVG rows update once, in the tier language.

**Feasibility.** Effort: ~1 day (metadata assembly is a walk-side counter + caps strings). Risk: minimal — it's disclosure plumbing; the only real risk is *overclaiming* in prose (Critic C should attack exactly this).

**Evidence that would prove/disprove.** Proven if every test fixture's metadata block exactly matches what the painter did (counter-checked by decoding the PNG and asserting non-rastered regions show placeholders), and if a red-team test — page with an image, an iframe, CJK text — shows the metadata says all three are decomposed/absent. Disproven by any pixel that lies (e.g., an image URL painted as stretched pixels of another image, or CJK painted as Latin).

### H6 — (Stretch) Screencast: dirty-rect frame-diff stream over `/v1/attach`, fed by the `__wrWatch` mutation lane; full frames are mathematically infeasible, dirty rects are mandatory and exact

**Mechanism.** Add `__wrDirtyRects(afterSeq)` next to the existing watch lane (`__wrWatch*`, minidom.js:761-800 — shared by both hosts already: shell.rs:1933-1974, shell.py:1455-1470): drain mutation records, map targets → `node.__box` after a layout pass, union/merge per policy, re-run the H2 op list clipped to each rect (exact by H2's associativity corollary), PNG each rect (typed-array encoder), emit frames at 1-3 fps.

**Math (c) — dirty-rect screencast bandwidth (worked).**

*PNG cost model (stored blocks — verified: no compression, minidom.js:13281-13296):*
  bytes(w, h) ≈ h·(1 + 4w) + 6 + 5·⌈h·(1+4w)/65,535⌉ + 57 — i.e., ≈ raw RGBA + 0.01%.

*Full frame (why naive streaming is dead):* raw = 720·(1+5120) = 3,687,120 B → PNG ≈ 3,687,456 B → base64 ≈ 4,916,608 B. At 1 fps: **39.3 Mbit/s; at 3 fps: 118 Mbit/s — infeasible over the attach WS.** ∎ (This number alone justifies the dirty-rect design as a requirement, not an optimization.)

*Steady-state worked example (feed page, from bench-class pages — reddit/youtube-class reads at 0.1-0.78 s, mutations capped at 500 by `__wrWatch`):* per 1-s frame: 4 replaced feed cards (240×160 each), 1 ticker strip (1280×28), 1 badge (48×24) — 6 rects.
  card: 160·(1+960) = 153,760 raw → ≈ 153,826 B PNG
  ticker: 28·(1+5120) = 143,388 → ≈ 143,454 B
  badge: 24·(1+192) = 4,632 → ≈ 4,688 B
  Frame total ≈ 4·153,826 + 143,454 + 4,688 ≈ **763,446 B ≈ 0.73 MB → 6.1 Mbit/s at 1 fps, 18.3 Mbit/s at 3 fps.** Loopback-fine; heavy remotely → cap fps and rect count (≤ 8 rects/frame).

*Union/merge policy (derived):* merge rects r1, r2 when area(bbox) ≤ γ·(area(r1)+area(r2)), γ = 1.25 — for two adjacent cards with an 8-px gap: bbox 240×328 = 315,208 B raw vs 2×153,760 = 307,520 → +2.5% bytes for one fewer PNG frame; merge is byte-neutral, op-count-positive. **Fallback rule:** when Σ h_i(1+4w_i) ≥ 0.25·3,687,120 ≈ 0.92 MB (e.g., a modal's full-viewport backdrop), send one full frame instead — simpler and cheaper than 30 rects. Full-frame 4.9 MB one-offs are acceptable; sustained full-frame is not.

*Exactness:* by H2 math (a)-corollary 1, clipped re-paint is pixel-identical to full repaint — the stream never lies. Dirty-rect *count* per frame is bounded by mutation drain (≤ 500 records/frame → ≤ 500 boxes → after merge ≤ 8 enforced).

**Predicted outcome.** A 1-3 fps attach-stream where a human-in-the-loop sees page state change with honest latency; bandwidth profiled and capped as derived above.

**Feasibility.** Effort: ~3-5 days (collector 1, rect-from-node mapping 0.5, frame assembly + WS protocol 1-2, tests 1). Risk: moderate — depends on the attach WS protocol evolution (out of this topic's file list unless stretch is funded); recommends shipping T1 stills first, screencast behind a flag.

**Evidence that would prove/disprove.** Proven by: (i) a scripted feed fixture where the sum of streamed rects, re-composited, equals the full-frame PNG byte-for-byte (the exactness test); (ii) bandwidth measurement within 2× of the worked example. Disproven if clipped repaint diverges from full repaint (would indicate an op with cross-rect state — group opacity violation, see H2 constraint 3).

---

## Rejection candidates

- **H3 (Rust-side rasterizer)** — I expect this to lose, and I kept it mainly as a *measurement* hypothesis: its value is the 10k-element JS-paint benchmark that either vindicates H1 or forces the H3′ hybrid (JS semantics, Rust encode). If the bench shows < 500 ms screenshots, H3 should be rejected outright on drift evidence (the runtime.rs:1346 strata mismatch is already the disease in miniature). It deserves the bench, not the build.
- **H2's full context-path key** may be over-engineered for T1: if the researcher's audit finds that pages in the engine's current site corpus never nest positioned z-index chains, a two-level key would suffice and ship faster. I still propose the full key because the counterexample is cheap to support correctly and expensive to discover in the wild (silently wrong pixels under a dropdown).
- **H6 (screencast)** is the most likely to be deferred: it touches the WS protocol (lane outside this topic's file list) and its value depends on topic 11 (images) for realistic frames. The bandwidth math stands on its own and should survive into whatever wave picks it up; the rect-collector seam (`__wrDirtyRects`) is small enough to build now as dead-cheap option value.
- **H4's visible-placeholder policy for non-Latin text** (paint empty layout-width box vs. hatched "unsupported" texture) is a genuine product call inside an honesty constraint — I've left it to the researcher with a lean toward the hatched placeholder, because an empty box reads as "invisible text" to a vision model, which is a pixel that lies by omission.

## Verification trail

Checks performed this turn (file:line evidence):

1. `dosh-browser-core/src/shell.rs:1719` — caps `engine_gaps` entry: `"pixel-faithful screenshot" / "SVG layout diagram only"` — brief claim VERIFIED.
2. `dosh-browser-core/src/shell.rs:1743` — `"screenshot" =>` arm; `__screenshotSVG()` evaluated at 1750 (frame) / 1760 (main) on the live realm — brief claim VERIFIED (1743-1764 range).
3. `webresearch/engine/minidom.js:14338` — `global.__inspectLayers`; strata `L0_FLOW/L1_CHROME/L2_SCROLLER/L3_OVERLAY/L4_HIDDEN` at 14346-14350 (+`TOP_LAYER`/`BACKDROPS`); per-stratum caps (≤80/≤40/≤60 entries) at 14433/14461/14483 — inspector is *capped*, so it cannot itself be the painter's op source.
4. `webresearch/engine/minidom.js:13313` — `__screenshotSVG`: pure document-order `paint()` walk (13343+), text emitted as SVG `<text>` (13413), canvas PNG embed 13375-13395, blank-canvas placeholder 13396-13399 — the "approximate diagram" claim VERIFIED.
5. R1 raster: `makeContext2D` pixel buffer 5428-5440, source-over `setPx` 5442-5458 (algebra matches math (a)), `fillRectPx` 5461, `strokeRectPx` 5468, `fillText` 5×7 uppercase-only fixed-advance 5547-5573 (`toUpperCase()` at 5559), `getImageData` 5650, `putImageData` 5670 — VERIFIED.
6. R3 PNG encoder: `__crc32` 13235, `__adler32` 13246, `__pngChunk` 13254, stored-block zlib 13281-13296, `__rasterToPngDataURL` 13265-13310 (**plain JS arrays + concat** — the math (b) memory hazard) — VERIFIED.
7. z-index today: computed-style default `zIndex: null` (2527); flat auto→0 mapping only inside `__inspectLayers` (14407-14408); occlusion tiebreak zIndex-then-order (14516); top-layer promotion + `__backdropBox` 4010-4030; **no stacking-context sort anywhere; the painter is document order** — brief's audit item VERIFIED.
8. Text metrics: `__CHAR_ADVANCES` 2642-2660 (k table incl. digits 0.55), `__KERN_PAIRS` 2664+, `__advance`/`__textWidth` 2683-2700, engine disclosure at 2252-2266, `__layoutInfo` at 3288 — VERIFIED (with one brief correction: `__layoutInfo.boxes` is a *count*; the per-node boxes are `node.__box` {x,y,width,height} at 2760 et seq., text lines `node.__lines` {x,y,h,text} at 2991-3008 — the painter consumes node state, not a serialized array).
9. Tests: `tests/test_r1_canvas_raster.py` (10 tests incl. true-pixel roundtrips), `tests/test_r3_pixel_screenshot.py` (PNG magic/IHDR/crc decode + roundtrip) — VERIFIED; note both import the banned `quickjs` (drift flagged in benchmarks/bench-heavy-sites-v8-20261107.md:88).
10. Python lane: `webresearch/shell.py:1365-1379` — same `__screenshotSVG()` call + honest note — VERIFIED.
11. Engine convergence: Rust boots minidom.js in doshgentv8-core (`dosh-browser-core/src/runtime.rs:3`, Cargo.toml:9); Python uses `DoshContext` (`webresearch/engine/runtime.py:62,439`); QuickJS banned (`webresearch/config.py:117-121`); `DoshButterflyRect` = {element_id, x, y, w, h, z, stratum, flags} only (`doshgentv8/core/src/protocol.rs:200-209`) — VERIFIED (no color/text fields: option (b) would need a second CSS consumer).
12. **Lane-drift live evidence:** `dosh-browser-core/src/runtime.rs:1346` reads strata `"L3_POPOVER","L4_OVERLAY"` vs minidom.js:14349-14350 emitting `"L3_OVERLAY","L4_HIDDEN"` → Rust silently receives zero L3/L4 rects; plus `.venv/.../minidom.js` differs from the repo copy (diff run this turn).
13. Mutation lane: `__wrWatch` records {seq, type, target(selector), attribute, added[], removed[]} — no coordinates (minidom.js:761-800); shared drain across hosts (shell.rs:1933/1951/1974, shell.py:1455/1462/1470) — VERIFIED (dirty-rect mapping step is real work, not free).
14. Disclosure text today: AGENTS.md:176-177 (Canvas/iframe pixels + SVG diagram honesty rows) — VERIFIED.
15. Benchmarks: `benchmarks/bench-heavy-sites-v8-20261107.md` — page-class read times 0.1-1.1 s, QuickJS ban record; no existing mutation-rate bench (the math (c) example is therefore worked from the watch cap + typical feed geometry, stated as a model).
