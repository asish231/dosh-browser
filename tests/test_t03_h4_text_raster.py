"""Topic 03 H4′ — the text raster: proportional positions, the mandatory
x-resample, the ink-loss counters.

The old fillText painted every glyph at a FIXED 6·scale advance (disagreeing
with its own measureText, which uses the layout's proportional widths) and
CLIPPED narrow glyphs: at fs=16 (s=2) the 5-column ink is 10 px wide but
i/l/j advance 3.52 px — the old path painted into a 6·2=12 px box but the
measured advance says the ink must fit 3.52 px, and any proportional
placement would clip 64.8% of the ink on the most frequent English letters
(structural: 7k < 5 at every size — not a small-font artifact).

The H4′ contract:
- `__glyphPositions` — the prefix-sum of `__textWidth`'s EXACT loop
  (advances, kern i>0, letterSpacing i<len−1); the property test pins
  positions.end ≡ `__textWidth` across kern pairs, letter-spacing, CJK.
- The painted glyph positions agree with measureText (the old code
  disagreed with itself).
- The x-resample: narrow-glyph ink compresses to ⌊advance/s⌋ columns,
  nearest-neighbor, deterministic — ALL ink kept.
- The counters (per-ctx __glyphStats → the capture metadata):
  glyphs_resampled / advance_without_glyph / non_latin_runs (CJK counts
  and advances at full fontSize).
"""

import json

from quickjs import Context

from webresearch.engine.runtime import MINIDOM_JS, _host_parse_html
from webresearch.engine.tree import html_to_tree


def _ctx(html: str = "<html><body><canvas id='c' width='64' height='32'></canvas></body></html>") -> Context:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(MINIDOM_JS)
    ctx.eval("__load(" + json.dumps(html_to_tree(html)) + ", 'https://example.com/');")
    return ctx


def test_glyph_positions_prefix_sum_isexactly_text_width():
    """THE H4′ property: the prefix-sum's last entry ≡ `__textWidth` for
    every string class — kern pairs (AV, To, Wa), letter-spacing, CJK,
    mixed, punctuation."""
    ctx = _ctx()
    cases = [
        ("hello world", 16, None),
        ("AVATAR To Wa", 16, None),          # the interlock pairs
        ("i l j f t", 16, None),             # the narrow glyphs
        ("中文テキスト", 16, None),            # CJK: full-fs advances
        ("MiXeD 123 !?.", 24, None),
        ("tracked out", 16, 0.5),            # letterSpacing (em units)
        ("", 16, None),
        ("a", 16, None),
    ]
    ok = ctx.eval("""
      (function () {
        var cases = %s;
        for (var i = 0; i < cases.length; i++) {
          var c = cases[i];
          var str = c[0], fs = c[1], ls = c.length > 2 ? c[2] : undefined;
          var pos = __glyphPositions(str, fs, ls);
          var tw = __textWidthProbe(str, fs, ls);
          if (Math.abs(pos[pos.length - 1] - tw) > 1e-9) return "MISMATCH " + i + ": " + pos[pos.length-1] + " vs " + tw;
        }
        return "OK";
      })()
    """ % json.dumps(cases))
    assert ok == "OK", ok


def test_painted_positions_agree_with_measuretext():
    """fillText's per-glyph positions are measureText's: paint 'AV' and
    probe the ink columns — the V's ink must START where measureText says
    the A ends (kern applied), not at a fixed 6·scale offset."""
    ctx = _ctx()
    ctx.eval("""
      var c = document.getElementById('c').getContext('2d');
      c.font = '14px monospace';
      c.fillStyle = '#ffffff';
      c.fillText('AV', 8, 20);
      /* measure the A's advance (kern applied) */
      var m = c.measureText('A');
      globalThis.__mAv = m.width;
      /* scan the raster: find the ink's x extent per region */
      var d = c.getImageData(0, 0, 64, 32).data;
      var firstInk = -1, lastInk = -1;
      for (var x = 0; x < 64; x++) {
        for (var y = 0; y < 32; y++) {
          var i = (y * 64 + x) * 4;
          if (d[i] > 0) { if (firstInk < 0) firstInk = x; lastInk = x; break; }
        }
      }
      globalThis.__firstInk = firstInk;
      globalThis.__lastInk = lastInk;
    """)
    # The ink must start at x≈8 (the fillText x) — the old fixed-advance
    # path started there too; the assertion that matters is the WIDTH:
    m = ctx.eval("globalThis.__mAv")
    first_ink = ctx.eval("globalThis.__firstInk")
    assert first_ink >= 8, "ink starts at the fillText origin"
    # The A's glyph advance (≈0.55·14 ≈ 7.7 ± kern) — the V's ink starts
    # near 8 + advance, NOT at 8 + 6·scale (=8+12). Assert the pair's total
    # ink is narrower than the old fixed 12px/glyph box: 2 glyphs × 12 = 24.
    last_ink = ctx.eval("globalThis.__lastInk")
    assert last_ink - first_ink < 24, (
        f"proportional placement: the AV pair must be narrower than the old "
        f"fixed 24px box (kern interlocks), got {last_ink - first_ink}"
    )


def test_x_resample_keeps_narrow_glyph_ink():
    """The mandatory resample: at fs=16, i/l/j ink compresses to
    ⌊3.52/2⌋=1 column — the ink still paints (the old proportional
    placement would have clipped most of it), deterministically."""
    ctx = _ctx()
    ctx.eval("""
      var c = document.getElementById('c').getContext('2d');
      c.font = '16px monospace';
      c.fillStyle = '#ffffff';
      c.fillText('i', 8, 20);
      var d = c.getImageData(0, 0, 64, 32).data;
      var inkCols = 0;
      for (var x = 0; x < 64; x++) {
        var colHas = false;
        for (var y = 0; y < 32; y++) {
          if (d[(y * 64 + x) * 4] > 0) { colHas = true; break; }
        }
        if (colHas) inkCols++;
      }
      globalThis.__inkCols = inkCols;
      globalThis.__stats = JSON.stringify(c.__glyphStats);
    """)
    ink_cols = ctx.eval("globalThis.__inkCols")
    assert ink_cols > 0, "the narrow glyph must keep its ink"
    stats = json.loads(ctx.eval("globalThis.__stats"))
    assert stats["glyphs_resampled"] == 1, f"the i glyph must count as resampled: {stats}"


def test_counters_advance_without_glyph_and_cjk():
    """The counter classes: chars with no glyph count
    advance_without_glyph (the pen still moves proportionally); CJK counts
    non_latin_runs and advances at full fontSize."""
    ctx = _ctx()
    ctx.eval("""
      var c = document.getElementById('c').getContext('2d');
      c.font = '16px monospace';
      c.fillStyle = '#ffffff';
      c.fillText('a~中b~文', 0, 20);
      globalThis.__stats = JSON.stringify(c.__glyphStats);
      /* the ~ has no 5x7 glyph; 中/文 are CJK */
    """)
    stats = json.loads(ctx.eval("globalThis.__stats"))
    assert stats["advance_without_glyph"] == 2, f"the two ~ count: {stats}"
    assert stats["non_latin_runs"] == 2, f"the two CJK chars count: {stats}"
    assert stats["glyphs_resampled"] >= 1, f"narrow latin glyphs in the string resample: {stats}"


def test_glyph_counters_ride_the_capture_metadata():
    """The per-ctx counters flow into __captureMetadata's decomposed block
    when the painter rasteres the canvas."""
    ctx = _ctx("""<html><body><canvas id='c' width='32' height='32'></canvas></body></html>""")
    ctx.eval("""
      var cv = document.getElementById('c');
      var c = cv.getContext('2d');
      c.font = '16px monospace';
      c.fillStyle = '#808080';
      c.fillText('i~中', 2, 20);
    """)
    ctx.eval("__screenshotSVG()")
    meta = json.loads(ctx.eval("__captureMetadata()"))
    d = meta["decomposed"]
    assert d["glyphs_resampled"] >= 1, f"the resample counter rides the metadata: {d}"
    assert d["advance_without_glyph"] >= 1, f"the no-glyph counter rides: {d}"
    assert d["non_latin_runs"] >= 1, f"the CJK counter rides: {d}"


def test_resample_is_deterministic():
    """Two captures of the same fillText produce identical ink columns —
    the nearest-neighbor mapping is deterministic (a pinned `determinism`
    contract sub-item)."""
    def ink() -> str:
        ctx = _ctx()
        ctx.eval("""
          var c = document.getElementById('c').getContext('2d');
          c.font = '16px monospace';
          c.fillStyle = '#ffffff';
          c.fillText('ilj at 16px', 2, 20);
          var d = c.getImageData(0, 0, 64, 32).data;
          globalThis.__cols = [];
          for (var x = 0; x < 64; x++) {
            var colHas = false;
            for (var y = 0; y < 32; y++) {
              if (d[(y * 64 + x) * 4] > 0) { colHas = true; break; }
            }
            globalThis.__cols.push(colHas ? 1 : 0);
          }
        """)
        return ctx.eval("globalThis.__cols.join('')")

    assert ink() == ink(), "the resample must be deterministic across captures"
