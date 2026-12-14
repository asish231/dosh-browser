# SPEC — Real font rasterizer for minidom canvas fillText

## Original request (verbatim, anchor)

> TASK: Replace the 5x7 bitmap microfont in our browser's canvas fillText with a REAL font rasterizer that produces Chrome-like text pixels.
>
> CONTEXT: Our from-scratch browser (/Users/asishsharma/dosh-browser/webresearch/engine/minidom.js) draws canvas text using a 5x7 bitmap glyph table (__GLYPH_5x7). Cloudflare's turnstile widget draws text on a canvas, reads the pixels, and hashes them. Our microfont produces blocky, obviously-non-font pixels — a bot detection signal. We already have bilinear anti-aliasing in place (partial alpha at edges). What's needed: real glyph shapes.
>
> THE CURRENT IMPLEMENTATION (read it):
> - Read /Users/asishsharma/dosh-browser/webresearch/engine/minidom.js
> - Find the fillText function (search for "fillText: function")
> - Find the __GLYPH_5x7 object (the bitmap font)
> - Understand the bilinear AA path (partial alpha at glyph edges)
>
> WHAT TO BUILD: A real font rasterizer that:
> 1. Uses actual glyph outlines (vector curves, not bitmaps)
> 2. Produces pixel data at the canvas font size (14px, 16px, 18px etc)
> 3. Has proportional advance widths matching real fonts (Helvetica/Arial metrics)
> 4. Renders with proper anti-aliasing (already have bilinear AA — keep it)
>
> APPROACH (choose the most practical): Option A (embed pre-computed outlines as quadratic Bézier data + scanline rasterization in JS) is recommended by the user. Options B (host-rendered) and C (runtime TTF parser) noted.
>
> The KEY REQUIREMENT: the rendered text must produce pixel values that look like a real font rasterizer, not a bitmap enlargement. The text should have:
> - Variable stroke widths (thick/thin parts of each glyph)
> - Proper overshoot (rounded glyphs extend slightly above/below the baseline)
> - Kerning pairs (AV, To, etc.)
> - Realistic advance widths per character
>
> Save the glyph outline data and the new fillText implementation to /tmp/font_rasterizer.js with a clear integration guide. Test it renders correctly with a simple test harness.

## Goal

Replace the 5x7 bitmap microfont in minidom.js's canvas fillText with a scanline
rasterizer over REAL glyph outlines (Option A: embedded quadratic Bézier outline
data extracted from macOS Helvetica), producing Chrome-like AA'd pixels, and
deliver the self-contained module + integration guide at /tmp/font_rasterizer.js.

## Scope (in)

1. Extract outlines + advances + kern pairs for printable ASCII (0x20..0x7E)
   from a real system font (Helvetica.ttc preferred; Arial.ttf fallback) using
   fontTools (offline, local files only).
2. Embed the data in a standalone JS module (/tmp/font_rasterizer.js) with:
   - __FONT_OUTLINES (per-glyph contours, TrueType quadratic format, font units)
   - per-glyph advance widths, kern pairs, unitsPerEm, ascender/descender
   - a scanline rasterizer with analytic per-pixel coverage (AA)
   - a fillText replacement matching minidom's ES5/QuickJS-compatible style
   - a clear integration guide (exact lines/objects to replace in minidom.js)
   - a standalone test harness (node) rendering at 14/16/18px
3. Integrate into minidom.js: replace __GLYPH_5x7 painting path with the
   outline rasterizer; real Helvetica advances/kerns for canvas text
   (measureText + fillText stay consistent); update disclosure strings +
   affected tests.
4. Verify: standalone harness tests pass; engine tests (QuickJS) pass;
   rendered output inspected (ASCII art + PGM) for real-font look.

## Non-goals (out)

- Full Unicode coverage beyond printable ASCII (CJK fallback path stays: CJK
  advances at full fontSize, counts non_latin_runs).
- GPOS/OpenType shaping, ligatures, bidi in the canvas path.
- Runtime TTF parsing (Option C), host-side rendering (Option B).
- subpixel (LCD-RGB) AA; grayscale AA only (matches current engine contract).
- Weight-aware glyph sets beyond regular (weight still ignored; disclosed).
- Layout engine rework beyond what real advance tables change incidentally.

## Acceptance criteria (testable)

A1. /tmp/font_rasterizer.js exists, runs standalone under `node`, and contains
    glyph outline data for all 96 printable ASCII chars extracted from a real
    font file, the rasterizer, the fillText implementation, an integration
    guide, and a test harness.
A2. Rasterized pixels at 14/16/18px contain: partial-alpha edge pixels
    (AA), near-solid interiors, and NO uniform block pattern; glyph coverage
    matches a brute-force supersampled reference within tolerance (proves the
    analytic rasterizer correct).
A3. Advance widths equal Helvetica's hmtx advances scaled to the font size
    (verified against fontTools extraction, per char).
A4. Kerning pairs AV/To/Wa etc. reduce pair width vs char advance sum
    (real kern values from the font's kern table).
A5. Overshoot: rounded glyphs (O, o) ink extends above x-height/cap-height and
    below baseline relative to flat glyphs (H, n) — verified from rendered ink.
A6. Variable stroke width: rendered 'O' shows thicker left/right (stem) vs
    top/bottom (bow) measures within the glyph — real outlines give this.
A7. After integration into minidom.js: tests/test_r1_canvas_raster.py,
    tests/test_t03_h4_text_raster.py (updated to the new contract),
    tests/test_minidom_layout_upgrades.py, tests/test_category_a.py pass.
A8. The H4' property (painted glyph positions == measureText positions,
    positions.end == textWidth) still holds by construction.
A9. fillText stays deterministic (two identical draws → identical pixels).
A10. __glyphStats counters keep their metadata shape: advance_without_glyph
     counts chars with no outline, non_latin_runs counts CJK,
     glyphs_resampled stays present (0 — no resampling exists anymore);
     capture metadata disclosure strings updated honestly.

## Edge cases / failure modes

- Glyphs with consecutive off-curve points (implied on-curve midpoints) —
  extraction must normalize contours (start on-curve, no adjacent off pairs).
- Composite glyphs (components + transforms) — must resolve via fontTools pens.
- Chars absent from the font's cmap → advance_without_glyph path (pen moves).
- Baseline rounding: fractional y baselines; subpixel x positions preserved.
- Very small font sizes (7-10px): rasterizer must not crash or emit NaN.
- Zero-length contours / degenerate glyphs (e.g. space): must render as no ink.
- QuickJS compatibility: ES5 style, no Node APIs inside minidom.js code.
- Performance: rasterizing per call must stay fast enough for turnstile-style
  canvas workloads (many small strings); measure in harness.
