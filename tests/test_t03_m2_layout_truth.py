"""Topic 03 M2 (H2b′) — the +8px post-layout shift is removed.

The old blanket shift moved every box +8/+8 away from the CSS truth the
layout pass computed: an 8px false-visibility band at every viewport edge
(`__fullyVisible` verdicts flipped), boxes disagreeing with their own text
lines (never shifted), and click coordinates 8px off the box the page sees.
The removal lands boxes at the CSS-correct position; `__lines` are NOT
shifted to match (painting CSS-wrong boxes as truth was the disclosed
alternative and is rejected).

The design's per-consumer matrix, as tests:
- default / margin:0 / margin:40px coordinates vs hand-derived CSS values
- click ∈ box (the host-lane click coordinate lands inside the target box)
- gBCR → style.left idempotence
"""

import json

from quickjs import Context

from webresearch.engine.runtime import MINIDOM_JS, _host_eval, _host_parse_html, _take_host_lane
from webresearch.engine.tree import html_to_tree


def _ctx(html: str) -> Context:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(MINIDOM_JS)
    ctx.eval(f"__load({json.dumps(html_to_tree(html))}, 'https://example.com/');")
    _take_host_lane(ctx)
    return ctx


_BASE = """<html><head><style>
body { margin: %(margin)s; }
#abs { position: absolute; left: 50px; width: 100px; height: 40px; }
#flow { width: 200px; height: 20px; }
</style></head><body>
<div id="flow">flow</div>
</body></html>"""


def _rect(ctx: Context, sel: str) -> dict:
    return json.loads(ctx.eval(f"JSON.stringify(document.querySelector('{sel}').getBoundingClientRect())"))


def test_margin_matrix_x_coordinates_match_css_truth():
    """The hand-derived CSS matrix: with the shift gone, the x axis is the
    margin value the cascade computed — 0 with margin:0, 40 with 40px."""
    for margin, expected_x in (("0", 0.0), ("40px", 40.0)):
        ctx = _ctx(_BASE % {"margin": margin})
        r = _rect(ctx, "#flow")
        assert r["x"] == expected_x, (
            f"margin:{margin} — the flow box must start at CSS x={expected_x}, got {r}"
        )


def test_absolute_left_lands_at_css_value():
    """`left: 50px` means x=50 — the old shift made it 58."""
    html = """<html><head><style>body { margin: 0; }
#t { position: absolute; left: 50px; top: 20px; width: 100px; height: 40px; }
</style></head><body><div id="t">t</div></body></html>"""
    ctx = _ctx(html)
    r = _rect(ctx, "#t")
    assert r["x"] == 50.0, f"absolute left:50 must land at x=50, got {r}"


def test_gbcr_style_left_idempotence():
    """Read gBCR.left, write it into style.left, re-layout, re-read: the
    value must not drift (the old shift broke this round-trip by +8 per
    pass)."""
    html = """<html><head><style>body { margin: 0; }
#a { position: absolute; left: 33px; top: 10px; width: 50px; height: 20px; }
</style></head><body><div id="a">a</div></body></html>"""
    ctx = _ctx(html)
    first = _rect(ctx, "#a")["x"]
    assert first == 33.0
    ctx.eval(f"document.getElementById('a').style.left = '{first}px';")
    ctx.eval("document.getElementById('a').getBoundingClientRect();")  # re-layout
    second = _rect(ctx, "#a")["x"]
    assert second == first, f"gBCR→style.left must be idempotent: {first} → {second}"


def test_host_click_lands_inside_the_target_box():
    """The host-lane click coordinate (used for the pointer cascade's
    clientX/clientY) is derived from the element's own box — the cascade
    coords must fall within the gBCR box the page sees."""
    html = """<html><head><style>body { margin: 0; }
#btn { position: absolute; left: 100px; top: 100px; width: 60px; height: 30px; }
</style></head><body>
<button id="btn" type="button">Go</button>
<script>
globalThis.__clickXY = null;
document.getElementById('btn').addEventListener('click', function (e) {
  globalThis.__clickXY = [e.clientX, e.clientY];
});
</script>
</body></html>"""
    ctx = _ctx(html)
    # The page script ran? No — _ctx doesn't run scripts; register the listener directly.
    ctx.eval("""
      globalThis.__clickXY = null;
      document.getElementById('btn').addEventListener('click', function (e) {
        globalThis.__clickXY = [e.clientX, e.clientY];
      });
    """)
    assert _host_eval(ctx, "__click('btn')") is True
    xy = json.loads(ctx.eval("JSON.stringify(globalThis.__clickXY)"))
    r = _rect(ctx, "#btn")
    assert r["x"] <= xy[0] <= r["x"] + r["width"], (
        f"click x={xy[0]} must fall inside the box [{r['x']}, {r['x'] + r['width']}]"
    )
    assert r["y"] <= xy[1] <= r["y"] + r["height"], (
        f"click y={xy[1]} must fall inside the box [{r['y']}, {r['y'] + r['height']}]"
    )


def test_box_and_lines_agree_no_shift_gap():
    """The painter's boxes and the text lines must agree — the shift moved
    boxes +8 while lines stayed, an 8px disagreement on every text-bearing
    element. With B3 the layout state is closure-private, so the agreement
    is asserted through the PAINTED output (page-visible): the SVG's text
    for the element lands at the element's gBCR left edge."""
    import re

    html = """<html><head><style>body { margin: 0 }
#t { width: 300px; }
</style></head><body><div id="t">hello world</div></body></html>"""
    ctx = _ctx(html)
    box_x = _rect(ctx, "#t")["x"]
    assert box_x == 0.0, f"margin:0 flow box must start at x=0, got {box_x}"
    svg = ctx.eval("__screenshotSVG()")
    m = re.search(r'<text x="([0-9.]+)"[^>]*>hello</text>', svg)
    assert m, "the element's first word must paint in the SVG"
    text_x = float(m.group(1))
    assert abs(text_x - box_x) <= 0.5, (
        f"the painted text must land at the box's left edge (was a +8 gap): "
        f"box.x={box_x} text.x={text_x}"
    )
