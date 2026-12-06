# Brief 03 — Pixel-Raster Pipeline: CSS Paint Stage → PNG Screenshots

## Problem
Neither lane produces pixels. The Rust shell's `screenshot` runs `__screenshotSVG()` (an approximate SVG layout diagram — `shell.rs:1743-1764`) and its own caps manifest honestly lists "pixel-faithful screenshot" as unavailable (`shell.rs:1719`). AGENTS.md discloses: non-canvas paint stays an approximate diagram, Latin-only text metrics, images referenced by URL not inlined, iframe pixels never rastered. Consequence: no vision-model verification, no human-in-the-loop progress view, no "did the checkout page render" check — the single largest product-parity gap vs. every real agent browser.

## What already exists (build on this — verified)
- **A real Canvas 2D software raster** (R1): true pixel buffer, fill/stroke/clear/Bresenham lines/midpoint circles/drawImage/put+getImageData, source-over compositing (`tests/test_r1_canvas_raster.py`).
- **A spec-complete PNG encoder**: canvas pixels already embed as PNG data URLs in screenshots (stored-block deflate, crc32/adler32 verified — `tests/test_r3_pixel_screenshot.py`).
- **A real computed layout tree**: `__layoutInfo` exposes boxes (x/y/w/h), colors, text; the layout engine does block/flex/grid/floats/sticky (`AGENTS.md` Layer 2).
- **An occlusion/top-layer inspector**: 5-stratum `__inspectLayers` (`minidom.js:14338`), top layer + ::backdrop boxes (R4).
- **WebGL software framebuffer** (R2) and a 5×7 canvas microfont.

## What the research must answer
1. **Architecture:** where does a "paint stage" live? Options to compare: (a) a JS paint pass inside minidom.js that walks the layout tree and rasterizes into a canvas-backed buffer (reuses R1 raster + PNG encoder, one code path for both lanes); (b) a Rust-side rasterizer over serialized `__layoutInfo` JSON (faster, but a second renderer to keep in sync — lane drift risk); (c) hybrid: JS paint for content, Rust compositing for capture. The engine's two consumers (Python `browser_screenshot`, Rust `screenshot`) must converge on ONE pipeline — prove which choice avoids the repo's known lane-drift disease (reading filters already diverge).
2. **Paint-order correctness:** derive the required order (backgrounds/borders → block content → floats/inline → positioned/z-index/stacking contexts → top layer/dialogs/backdrops). Verify what `__inspectLayers` strata already model and what's missing (z-index handling must be audited — grep how the layout engine handles z-index today).
3. **Text rasterization honesty:** the 5×7 microfont is disclosed. For a first product-grade output: what's the honest capability statement? (Latin-only, monospace-ish metrics?) Prove the text-width fidelity problem: compare the layout engine's proportional advance metrics (`minidom.js:2263` disclosed) vs what a rasterized line would need — mismatch = glyphs drift from their hit boxes; derive the bound.
4. **Coverage honesty ladder:** define pixel-truth tiers (T1: layout boxes+solid colors+text blocks; T2: canvas/WebGL embeds — ALREADY true pixels; T3: images fetched-and-drawn — depends on image subresource loading (topic 11); T4: iframe compositing — depends on frame docs). Each tier needs an honest caps-manifest entry and a screenshot metadata block stating EXACTLY what is rastered vs decomposed (never lie with pixels).
5. **Screencast path (stretch):** the `/v1/attach` WS carries commands; design a frame-diff stream (dirty-rect tracking from the mutation stream — `__wrWatch*` exists) at 1–3 fps. Derive the expected bandwidth: dirty-rect count × PNG size per frame for a typical page (work a real number from `benchmarks/` data).
6. **Math to prove:** (a) compositing correctness — source-over algebra for the z-order pipeline (show the alpha compositing equations and prove associativity constraints for the chosen paint order); (b) dirty-rect union cost; (c) memory bound for a 1280×720 RGBA framebuffer + z-order list for a 10k-element DOM (derive the number).

## Success looks like
A tier-staged design (T1 → T4) with: the single-pipeline architecture decision (JS vs Rust vs hybrid) justified against lane-drift evidence, paint-order spec derivation, the honest caps-manifest contract for each tier, the file list that changes (minidom.js functions, shell.rs, runtime seams), test plan (hermetic fixtures + the PNG crc harness), and the disclosure text updates.
