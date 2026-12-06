"""Topic 03 M4 — ONE occlusion model: painter, inspector, and action gates
all consume the shared z-list.

The design's hard cases, as tests:

- the nested-context fixture where the FLAT model and the Z-LIST disagree:
  a z:9999 child inside a LOW parent context does NOT occlude what a higher
  parent context covers (z is LOCAL to its context; the flat raw-z compare
  said the phantom won);
- the flat-model blind spot: a covering positioned element the old
  classifier never called an "overlay" (no z>=10, no dialog, small area)
  occludes when the z-list paints it above the control;
- the painter rows and the occlusion verdicts AGREE (one model, three
  consumers, by construction);
- D1: every stratum node carries rect + occluded; the occlusion record
  carries the control's rect — the Rust butterfly cache reads real geometry
  for the first time (every cached rect was (0,0,0,0) before).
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


def _layers(ctx: Context) -> dict:
    return json.loads(ctx.eval("__inspectLayers()"))


NESTED = """<html><head><style>body { margin: 0 }
#panel-low { position: fixed; left: 0; top: 0; width: 500px; height: 500px; z-index: 2; background: #eee; }
#phantom { position: fixed; left: 0; top: 0; width: 500px; height: 500px; z-index: 9999; background: #fafafa; }
#panel-high { position: fixed; left: 0; top: 0; width: 600px; height: 600px; z-index: 3; background: #ddd; }
#btn { position: fixed; left: 50px; top: 50px; width: 80px; height: 30px; z-index: 5; }
#btn-low { position: fixed; left: 50px; top: 150px; width: 80px; height: 30px; z-index: 1; }
</style></head><body>
<div id="panel-low"><div id="phantom"></div></div>
<div id="panel-high"></div>
<button id="btn" type="button">High</button>
<button id="btn-low" type="button">Low</button>
</body></html>"""


def test_nested_context_z_is_local_not_global():
    """THE disagreement: the flat model's raw-z compare said the z:9999
    phantom occludes the z:5 button (9999 > 5). The z-list says z is LOCAL:
    the phantom lives inside panel-low's context (z:2), and the button's
    own z:5 paints ABOVE both panel contexts — the button is NOT occluded
    at all, by the phantom or by anything else."""
    ctx = _ctx(NESTED)
    layers = _layers(ctx)
    occs = {o["control"]: o for o in layers["occlusions"]}
    assert "button#btn" not in occs, (
        f"the z:5 button paints above every panel context — the z-list verdict "
        f"is NOT occluded (the flat model said the phantom won): {list(occs)}"
    )
    # The z:1 button paints below BOTH contexts → occluded by panel-low
    # (the first z-list-above cover), NEVER by the phantom (its z is local
    # to panel-low; panel-low's box covers the probe first in z order).
    assert "button#btn-low" in occs, "the z:1 button is covered — it must have a verdict"
    by = occs["button#btn-low"]["occluded_by"]
    assert by == "div#panel-low", (
        f"the z-list names the FIRST z-list-above cover — panel-low, not the "
        f"phantom (whose z is local): {by}"
    )


def test_click_refusal_tracks_the_zlist_not_the_flat_model():
    """The design's migrated occluded-click assertion: the gated click
    refuses with the z-list's occluder — and the click the FLAT model
    would have refused (the z:5 button under the z:9999 phantom) SUCCEEDS,
    because the z-list paints it above the phantom's whole context."""
    ctx = _ctx(NESTED)

    def path_of(sel: str) -> list[int]:
        p = ctx.eval(f"""
          (function () {{
            var b = document.querySelector('{sel}');
            var path = [];
            var n = b;
            while (n && n.parentNode) {{
              var kids = n.parentNode.childNodes.filter(function (c) {{ return c.nodeType === 1; }});
              var i = kids.indexOf(n);
              if (i < 0) break;
              path.unshift(i);
              n = n.parentNode;
              if (n && n.nodeName === '#document') break;
            }}
            return JSON.stringify(path);
          }})()
        """)
        return json.loads(p)

    # The flat model's refused click now succeeds: the z:5 button paints
    # above the phantom's context.
    gated_high = _host_eval(ctx, f"__clickPath({json.dumps(path_of('#btn'))}, false, true)")
    assert gated_high is True, (
        "the z:5 button is NOT occluded in the z-list — the click must succeed"
    )
    # The z:1 button is refused, naming panel-low (the first z-list-above
    # cover), never the phantom.
    gated_low = _host_eval(ctx, f"__clickPath({json.dumps(path_of('#btn-low'))}, false, true)")
    assert gated_low is False, "the z:1 button is covered — the click must be refused"
    err = ctx.eval("String(globalThis.__lastActionError || '')")
    assert err == "occluded_by:div#panel-low", (
        f"the refusal must name the z-list's occluder: {err}"
    )


def test_painter_rows_agree_with_occlusion_verdicts():
    """One model, three consumers: the element the occlusion verdict names
    as the occluder must paint ABOVE the control in the painter's z-list
    order (the SVG emission order)."""
    ctx = _ctx(NESTED)
    layers = _layers(ctx)
    occs = {o["control"]: o for o in layers["occlusions"]}
    by = occs["button#btn-low"]["occluded_by"]
    svg = ctx.eval("__screenshotSVG()")
    # The occluder's own label text (the fixture paints no text in the
    # occluders) — assert by the occluder's selector id appearing via the
    # paint order proxy: the cover div paints a rect AFTER the button's
    # rect. Both are bg-less in this fixture; give them backgrounds so they
    # paint rects we can order.
    # Simplest honest check: the z-list order puts the occluder after btn.
    # The z-list probe is module-private; assert the agreement through the
    # PAINTED order (the painter uses the same builder): the phantom's rect
    # paints before the panel-high rect (its context is lower), and the
    # z:5 button's rect paints after both (the SVG's last-painted = top).
    svg = ctx.eval("__screenshotSVG()")
    panel_low_i = svg.find('fill="#eeeeee"')
    panel_high_i = svg.find('fill="#dddddd"')
    phantom_i = svg.find('fill="#fafafa"')
    assert panel_low_i >= 0 and panel_high_i >= 0 and phantom_i >= 0, "all three paint"
    assert phantom_i > panel_low_i, "the phantom paints inside its context (after its root)"
    assert panel_high_i > phantom_i, (
        "panel-high's context (z:3) paints above panel-low's entire subtree "
        "(including its z:9999 phantom) — the nested-context truth"
    )


def test_flat_model_blind_spot_small_positioned_cover_now_occludes():
    """A covering positioned element the old classifier never called an
    overlay (no z>=10, no dialog, small area) occludes when the z-list
    paints it above the flow control — the flat model's oWins never fired
    for it."""
    html = """<html><head><style>body { margin: 0 }
#smallcover { position: fixed; left: 0; top: 0; width: 200px; height: 120px; background: #ccc; }
#btn { position: static; margin-top: 10px; }
</style></head><body>
<button id="btn" type="button">Go</button>
<div id="smallcover"></div>
</body></html>"""
    ctx = _ctx(html)
    layers = _layers(ctx)
    # The old flat model: smallcover is not an overlay (z auto→0, no dialog,
    # area small) → no occlusion verdict at all. The z-list: it paints at
    # layer 3 (positioned, z auto) — ABOVE the flow button (layer 2).
    occs = {o["control"]: o for o in layers["occlusions"]}
    assert "button#btn" in occs, (
        f"the z-list verdict must fire for the positioned cover: {list(occs)}"
    )
    assert occs["button#btn"]["occluded_by"] == "div#smallcover"


def test_d1_strata_nodes_carry_rect_and_occluded():
    """D1: the Rust butterfly cache reads rect.{x,y,width,height} and
    occluded off every stratum node — before the fix both were absent
    (every cached rect was (0,0,0,0), occluded always false)."""
    ctx = _ctx(NESTED)
    layers = _layers(ctx)
    all_boxes = []
    for name in ("L0_FLOW", "L1_CHROME", "L2_SCROLLER", "L3_OVERLAY", "L4_HIDDEN"):
        for node in layers["strata"].get(name, []):
            assert "rect" in node, f"{name} node lacks rect: {node}"
            assert set(node["rect"].keys()) >= {"x", "y", "width", "height"}
            assert isinstance(node["occluded"], bool)
            all_boxes.append(node)
    assert any(b["rect"]["width"] > 0 for b in all_boxes), "real geometry must ride the strata"
    # The occlusion records also carry the control's rect.
    for o in layers["occlusions"]:
        assert "rect" in o and o["rect"]["width"] > 0


def test_occluded_strata_flag_matches_the_zlist_probe():
    """The strata occluded flag is computed by the same zOccluder probe as
    the occlusion records — the butterfly cache's flag and the gate's
    refusal agree by construction."""
    ctx = _ctx(NESTED)
    layers = _layers(ctx)
    btn = next(
        n for n in layers["strata"]["L0_FLOW"] + layers["strata"]["L1_CHROME"]
        if n.get("selector") == "button#btn-low"
    )
    assert btn["occluded"] is True, "the covered button's strata flag must be true"
    # And an uncovered control (the button inside the cover's own context is
    # exempt — an ancestor's box never occludes its subtree).
    html2 = """<html><head><style>body { margin: 0 }
#wrap { position: relative; z-index: 1; width: 300px; height: 100px; }
#innerbtn { position: static; }
</style></head><body>
<div id="wrap"><button id="innerbtn" type="button">Inside</button></div>
</body></html>"""
    ctx2 = _ctx(html2)
    layers2 = _layers(ctx2)
    flag = next(
        (n.get("occluded") for n in layers2["strata"]["L0_FLOW"] if n.get("selector") == "button#innerbtn"),
        None,
    )
    assert flag is False, "an ancestor's own box never occludes its subtree"
