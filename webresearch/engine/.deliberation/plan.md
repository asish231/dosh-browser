# PLAN — real font rasterizer

Phases (ultra-code). Status updates go to todo.md.

## P1 Extraction (Python + fontTools, offline)
1. Inspect Helvetica.ttc faces; choose Helvetica Regular. Fallback Arial.ttf.
2. Extract for 0x20..0x7E: advance (hmtx), ink bbox (yMin/yMax/xMin from glyf),
   contours via BasePen subclass (BasePen resolves composite glyphs AND implied
   on-curve midpoints). Assert per contour: starts on-curve, no two adjacent
   off-curve points (normalized walk), ≥3 points or skipped (degenerate).
3. Extract kern pairs (kern format 0; check GPOS if no kern) ASCII×ASCII,
   em-normalized. Extract hhea asc/desc, upem, OS/2 capHeight/xHeight.
4. Cross-verify: print per-char advances vs the engine's current __CHAR_ADVANCES
   (expect small deltas); print H/O/o/n/e y-extremes (overshoot evidence);
   sanity: 'O' stem vs bow thickness differs (variable stroke evidence).
5. Emit /tmp/helvetica_ascii.json + a verification report.

## P2 Standalone module (/tmp/font_rasterizer.js, ES5-style, Node-run)
1. Header comment: INTEGRATION GUIDE (exact replacement points in minidom.js).
2. __FONT_DATA: upem, asc/desc, advances, kerns, per-glyph contours + ink boxes.
3. Rasterizer:
   - flatten quads adaptively (tol ~1/32 px) to segments (device px, y-down).
   - exact per-pixel winding coverage: for each segment, per pixel row j in
     span, per pixel col i in x-span: area = ∫ clamp(X(y)−i,0,1) dy via
     crossing-split trapezoids (helper __intClampLin), signed by dy; coverage
     = clamp(|Σ|,0,1).
   - composite through the engine's setPx (alpha = baseAlpha·coverage,
     skip < 0.02), preserving dither + source-over.
4. fillText replacement (same signature/structure as minidom's) + measureText
   ink-box upgrade (real yMax/yMin per string).
5. Harness (`node /tmp/font_rasterizer.js --test`):
   - T1 renders "Hamburgefonstiv 0123 !?." at 14/16/18px → ASCII art + PGM.
   - T2 brute-force reference: 16×16 supersampled point-in-polygon coverage
     per pixel vs analytic coverage for ALL 96 glyphs at 2 sizes; max abs
     error < 0.02 (proves analytic math; falsifiable).
   - T3 advances == font hmtx·fs/upem for all 96 (exact, data-driven).
   - T4 kern: width("AV") < width("A")+width("V") etc. for AV, To, Wa (+ real
     kern values applied).
   - T5 overshoot: ink(O) top above ink(H) top; ink(O/o) bottom below ink(n)
     bottom / baseline.
   - T6 variable stroke: measure rendered 'O' stem vs bow runs (data-driven
     cross-check too).
   - T7 AA: partial alpha pixels exist; interiors near-solid; no blocky runs
     of identical 5x7-style coverage.
   - T8 determinism: two runs byte-identical.
   - T9 falsifiability: run T2 against an intentionally broken rasterizer
     (winding sign flipped / no AA) and show it FAILS.
   - T10 perf: time 96-glyph string ×20 iterations (expect < few hundred ms).

## P3 Integration into minidom.js + tests
1. Swap __CHAR_ADVANCES → real Helvetica advances (ASCII keys), keep fallbacks.
2. Swap __KERN_PAIRS → real Helvetica ASCII kerns.
3. Delete __GLYPH_5x7; replace fillText body with outline raster loop routed
   through setPx; keep positions/parse/counter structure.
4. measureText: ink-box ascent/descent from per-glyph boxes; font box from hhea.
5. Update disclosure strings (R1 scope comment L6434, metadata text block
   L16702-16708, known_deviations L16712-16717).
6. Update tests/test_t03_h4_text_raster.py to the new contract (resample test →
   outline ink test; '~' → non-ASCII probe 'é' for advance_without_glyph;
   docstrings honest). Keep property test untouched.
7. Run: test_r1_canvas_raster, test_t03_h4_text_raster, test_minidom_layout_
   upgrades, test_category_a (+ broader suite sample) — all green.
8. git diff review as a stranger.

## P4 Verification gate + report
- Full checks per checklists; evidence.md; final challenge; report.

## Assumptions verified against disk
- minidom.js is the only place __GLYPH_5x7 is used (grep: L6453 def, L6653 use).
- Tests run minidom under QuickJS → ES5 required (conftest/tests import quickjs).
- __glyphStats counters are disclosure-only (not in rastered_total invariant).
- Baselines green: 34 passed (r1+t03+layout), 6 passed (category_a).
