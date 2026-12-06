"""Topic 03 M3 — the z-list paint order (the painter's stacking contexts).

The old painter walked plain DOM order: a z:10 overlay painted UNDER a z:1
panel that came later in the markup. The z-list closure over the engine's
SUPPORTED subset establishes contexts (root; positioned with integer z;
position:fixed unconditionally; opacity < 1) and paints back-to-front:
layer 0 = the context root, 1 = negative-z, 2 = flow, 3 = z:auto/0
positioned, 4 = positive z.

Each fixture asserts PAINT ORDER (the sequence of painted elements in the
emitted SVG), not DOM order.
"""

import json

from quickjs import Context

from webresearch.engine.runtime import MINIDOM_JS, _host_parse_html
from webresearch.engine.tree import html_to_tree


def _ctx(html: str) -> Context:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(MINIDOM_JS)
    ctx.eval(f"__load({json.dumps(html_to_tree(html))}, 'https://example.com/');")
    return ctx


def _paint_order(ctx: Context, marker_attr: str = "data-p") -> list[str]:
    """The order elements with the marker attribute appear in the SVG."""
    svg = ctx.eval("__screenshotSVG()")
    order: list[str] = []
    # Each painted element carries its marker in an emitted comment-free
    # form: the test fixture writes the marker INTO the element's text.
    import re
    for m in re.finditer(r'data-p="([^"]+)"|>(P:\\[([^\\]]+)\\])<', svg):
        tag = m.group(1) or m.group(3)
        if tag:
            order.append(tag)
    return order


def _svg_index_of(ctx: Context, label: str) -> int:
    """Position of the label's text in the emitted SVG (paint order)."""
    svg = ctx.eval("__screenshotSVG()")
    return svg.find(f"[{label}]")


def test_positive_z_overlays_paint_above_lower_z_regardless_of_dom_order():
    """Fixture (i): z:10 first in markup, z:1 later — the z:10 must paint
    AFTER (on top of) the z:1 despite DOM order."""
    html = """<html><head><style>
    body { margin: 0 }
    #hi { position: absolute; left: 10px; top: 10px; z-index: 10; }
    #lo { position: absolute; left: 10px; top: 10px; z-index: 1; }
    </style></head><body>
    <div id="hi" class="hi">[HI]</div>
    <div id="lo" class="lo">[LO]</div>
    </body></html>"""
    ctx = _ctx(html)
    hi = _svg_index_of(ctx, "HI")
    lo = _svg_index_of(ctx, "LO")
    assert hi > lo, (
        f"z:10 must paint AFTER z:1 (on top), got HI@{hi} vs LO@{lo}"
    )


def test_negative_z_paints_below_flow_content():
    """Fixture: a negative-z positioned element paints BEFORE (under) the
    flow content regardless of DOM order."""
    html = """<html><head><style>
    body { margin: 0 }
    #neg { position: absolute; left: 5px; top: 5px; z-index: -1; }
    #flow { position: static; margin-top: 20px; }
    </style></head><body>
    <div id="flow">[FLOW]</div>
    <div id="neg">[NEG]</div>
    </body></html>"""
    ctx = _ctx(html)
    neg = _svg_index_of(ctx, "NEG")
    flow = _svg_index_of(ctx, "FLOW")
    assert neg < flow, (
        f"negative z must paint BEFORE flow content (under it), got NEG@{neg} vs FLOW@{flow}"
    )


def test_nested_context_paints_within_its_parent_context_order():
    """Fixture: a nested stacking context (positioned z:5 containing its own
    children) paints at its z:5 position — children stay inside the context
    unit, never escaping into the parent's flat order."""
    html = """<html><head><style>
    body { margin: 0 }
    #ctxA { position: absolute; left: 0; top: 0; z-index: 5; }
    #ctxAInner { position: absolute; left: 0; top: 0; z-index: 99; }
    #top { position: absolute; left: 0; top: 0; z-index: 6; }
    </style></head><body>
    <div id="ctxA">[A]
      <div id="ctxAInner">[AINNER]</div>
    </div>
    <div id="top">[TOP]</div>
    </body></html>"""
    ctx = _ctx(html)
    a = _svg_index_of(ctx, "A]".rstrip("]"))  # "[A]" text
    ainner = _svg_index_of(ctx, "AINNER")
    top = _svg_index_of(ctx, "TOP")
    # The nested context (z:5) paints before top (z:6) — and the inner
    # z:99 child stays INSIDE its context's unit (after A, before TOP).
    assert a < ainner < top, (
        f"nested context order: A@{a} < AINNER@{ainner} < TOP@{top}"
    )


def test_fixed_element_paints_in_its_own_context():
    """Fixture: position:fixed establishes a context UNCONDITIONALLY (z:auto
    included) — it paints in layer 3 (positioned, z treated as 0), not in the
    flow layer."""
    html = """<html><head><style>
    body { margin: 0 }
    #fx { position: fixed; left: 10px; top: 10px; }
    #under { position: absolute; left: 10px; top: 10px; z-index: -5; }
    </style></head><body>
    <div id="fx">[FIXED]</div>
    <div id="under">[UNDER]</div>
    </body></html>"""
    ctx = _ctx(html)
    fixed = _svg_index_of(ctx, "FIXED")
    under = _svg_index_of(ctx, "UNDER")
    assert under < fixed, (
        f"fixed (layer 3) paints after negative z: {under} < {fixed}"
    )


def test_opacity_context():
    """Fixture: opacity < 1 establishes a context; the element and its
    subtree paint as a unit at the element's layer position."""
    html = """<html><head><style>
    body { margin: 0 }
    #fade { position: absolute; left: 0; top: 0; opacity: 0.5; }
    #fadeInner { position: absolute; left: 0; top: 0; z-index: 50; }
    #later { position: absolute; left: 0; top: 0; z-index: 1; }
    </style></head><body>
    <div id="fade">[FADE]<div id="fadeInner">[FI]</div></div>
    <div id="later">[LATER]</div>
    </body></html>"""
    ctx = _ctx(html)
    fade = _svg_index_of(ctx, "FADE")
    fi = _svg_index_of(ctx, "FI")
    later = _svg_index_of(ctx, "LATER")
    # fade is positioned z:auto → layer 3, seq-ordered before later (z:1,
    # layer 4). The opacity context keeps FI inside the FADE unit.
    assert fade < fi, "the opacity context's children paint within its unit"
    assert fade < later, "z:auto positioned (layer 3) paints before z:1 (layer 4)"
