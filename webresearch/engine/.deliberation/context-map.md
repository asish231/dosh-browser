# CONTEXT MAP — minidom canvas text path

## Files

- `webresearch/engine/minidom.js` (18,899 lines) — THE file to change. ES5 style
  (var, no arrows), evaluated under QuickJS by tests and V8 facade at runtime.
  Loaded by `webresearch/engine/runtime.py:90` (MINIDOM_JS = read_text).
- `tests/test_r1_canvas_raster.py` — pins canvas raster behavior.
  `test_fill_text_draws_glyph_pixels` ('HI' 14px): ink present, max alpha ≥ 180,
  partial alpha exists, blank right of glyphs. COMPATIBLE with real outlines.
- `tests/test_t03_h4_text_raster.py` — pins the 5x7-era contract:
  - `test_glyph_positions_prefix_sum_isexactly_text_width` — PURE property
    (__glyphPositions end ≡ __textWidth across kern/ls/CJK). KEEP PASSING.
  - `test_painted_positions_agree_with_measuretext` — 'AV' ink narrower than
    old 24px fixed box; ink starts at origin. COMPATIBLE.
  - `test_x_resample_keeps_narrow_glyph_ink` — asserts glyphs_resampled == 1
    for 'i' at 16px. 5x7-ONLY CONCEPT → must be UPDATED (no resample exists).
  - `test_counters_advance_without_glyph_and_cjk` — asserts '~' counts
    advance_without_glyph (no 5x7 glyph for ~) and CJK counters. With full
    ASCII outlines '~' HAS a glyph → test must UPDATE its probe char to a
    non-covered one (e.g. 'é' or '§').
  - `test_glyph_counters_ride_the_capture_metadata` — same '~' issue.
  - `test_resample_is_deterministic` — determinism assertion still meaningful
    (rename semantics: outline raster must be deterministic).
- `tests/test_minidom_layout_upgrades.py` — relational text metrics only
  (AV < 2·A width; textMetric label string "proportional-advance+kern-pairs").
- `tests/test_category_a.py` — measureText relational (MMM > 2·iii width).
- `.deliberation/` — this artifact set.

## minidom.js internals (text path dependency graph)

- L3204 `__CHAR_ADVANCES` — em advance approximations (Inter/Roboto/Arial-ish).
  Consumed by `__advance` → `__textWidth` → layout (L3335, L3455, L3619, L3746),
  `measureText` (L6762), `__glyphPositions` (L3277).
- L3230 `__KERN_PAIRS` — Helvetica-class approximated kern pairs (em units).
  Consumed by `__textWidth` + `__glyphPositions` (i > 0 pairs).
- L3257 `__advance(ch, fontSize)` — table hit → ratio·fs; CJK → fs; else 0.55·fs.
- L3258 `__textWidth(s, fs, ls)` — Σ advances + kern + letterSpacing.
- L3277 `__glyphPositions(str, fs, ls)` — prefix-sum of __textWidth's EXACT
  loop; exported `global.__glyphPositions` + `global.__textWidthProbe` (tests).
  PROPERTY: positions[len] === __textWidth — must survive any table swap.
- L6453 `__GLYPH_5x7` — the bitmap font (A-Z 0-9 + 7 punctuation; else no glyph).
- L6495 `makeContext2D(canvas)` — raster closure:
  - `setPx(x,y,rgba)` — __applyDither(x,y) then source-over composite. fillText
    MUST keep routing through setPx (dither + compositing contract).
  - L6618 `fillText(text,x,y)` — font size parse `/(\\d+(?:\\.\\d+)?)px/`,
    positions via __glyphPositions(str, fs), per-glyph bilinear coverage from
    the 5x7 bitmap, cov > 0.02 threshold, alpha = baseAlpha·min(1,cov),
    counters into `this.__glyphStats`.
  - L6696 `strokeText` — delegates to fillText.
  - L6762 `measureText(t)` — width via __textWidth; ascent/descent are
    hardcoded fractions (0.8/0.2 actual, 0.9/0.25 font box).
- L16498 `__applyDither(x,y,rgba)` — persona-keyed ±1 RGB dither (skip when
  unseeded or __DITHER_SKIP).
- L16517 `__PAINT_COUNTS` / `__resetPaintCounts()` — includes glyphs_resampled,
  advance_without_glyph, canvas_non_latin_runs (pure disclosure counters, NOT
  part of the rastered_total sum invariant).
- L16875 painter walk — accumulates per-ctx __glyphStats into __PAINT_COUNTS.
- L16680 `__captureMetadata()` — decomposed block surfaces the 3 counters;
  `text` block + `known_deviations` disclose "5x7 glyph microfont" — must be
  updated to disclose the real outline rasterizer (honesty invariant).

## External resources

- `/System/Library/Fonts/Helvetica.ttc` — primary outline source (Regular face).
- `/System/Library/Fonts/Supplemental/Arial.ttf` (+ Bold) — fallback source.
- fontTools 4.63.0 (system python3), Node v25.9.0, pytest in .venv with quickjs.

## Consumers/contracts that must NOT break

1. `global.__glyphPositions` / `global.__textWidthProbe` property test.
2. fillText → setPx routing (dither, source-over, Uint8ClampedArray raster).
3. `__glyphStats` object shape (3 fields) + __PAINT_COUNTS accumulation +
   capture metadata keys (decomposed.glyphs_resampled/advance_without_glyph/
   non_latin_runs).
4. `textMetric` layout label "proportional-advance+kern-pairs" (only asserts
   label, but keep it true).
5. Determinism: no randomness in the raster (persona dither is seeded separate).
6. QuickJS ES5 compatibility of all minidom.js code.
