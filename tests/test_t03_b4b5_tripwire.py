"""Topic 03 §1 B4+B5 — snapshotted builtins + the descriptor tripwire.

Round 2's attack three: builtin-method swaps ran page code 71× inside one
trusted capture. B4 snapshots the builtins the capture machinery, the
mutation seams, and the detector use — a page swap can neither subvert the
tree nor blind the detector. B5 demotes the descriptor scan to a TRIPWIRE:
truthful by construction under B1–B4, the detector is defense-in-depth
firing the terminal `screenshot_unavailable {reason: "layout_tampered"}`
verdict on the named attack classes — an accessor install on a
watch-listed legacy name, or a swap of the detector's own tools. Never
substitute pixels; the diagram lane is not a fallback after denial.
"""

import json

from quickjs import Context

from webresearch.engine.runtime import MINIDOM_JS, _host_parse_html
from webresearch.engine.tree import html_to_tree


def _ctx(html: str = "<html><body><div id='t'>hello</div></body></html>") -> Context:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(MINIDOM_JS)
    ctx.eval(f"__load({json.dumps(html_to_tree(html))}, 'https://example.com/');")
    return ctx


def _capture(ctx: Context) -> str:
    return ctx.eval("__screenshotSVG()")


def test_ts2f_builtin_swaps_run_zero_page_code_inside_the_capture():
    """T-S2f: the capture must invoke ZERO page-swapped builtin methods —
    a COUNTER must read 0, not 'the output looks right'. WeakMap.get,
    WeakSet.has, and the array iteration the capture machinery uses are
    all snapshotted (B4)."""
    ctx = _ctx()
    ctx.eval("""
      globalThis.__swaps = 0;
      var realWmGet = WeakMap.prototype.get;
      WeakMap.prototype.get = function (k) { globalThis.__swaps++; return realWmGet.call(this, k); };
      var realWsHas = WeakSet.prototype.has;
      WeakSet.prototype.has = function (v) { globalThis.__swaps++; return realWsHas.call(this, v); };
    """)
    svg = _capture(ctx)
    assert svg.startswith("<svg"), "the capture must still produce the SVG"
    swaps = ctx.eval("globalThis.__swaps")
    assert swaps == 0, (
        f"page-swapped builtins must run ZERO times inside the capture, got {swaps}"
    )


def test_ts2f_seam_mutations_survive_array_swaps():
    """The mutation seams push/splice/indexOf through the snapshots — a
    page swap of Array.prototype.push cannot corrupt tree mutations, and
    the seam's own calls never run the swap."""
    ctx = _ctx()
    ctx.eval("""
      globalThis.__pushSwaps = 0;
      var realPush = Array.prototype.push;
      Array.prototype.push = function (v) { globalThis.__pushSwaps++; return realPush.call(this, v); };
      var host = document.getElementById('t');
      var child = document.createElement('span');
      host.appendChild(child);
    """)
    assert ctx.eval("document.getElementById('t').childNodes.length") == 2, (
        "the seam mutation must work through the snapshot (text + span)"
    )
    assert ctx.eval("globalThis.__pushSwaps") == 0, (
        "the seam's push goes through the snapshot — the swap never runs"
    )


def test_ts2g_detector_blinding_is_itself_a_hit():
    """T-S2g: blinding the detector (swapping Object.getOwnPropertyDescriptor
    or getPrototypeOf) is itself a tripwire hit — the verdict fires."""
    ctx = _ctx()
    ctx.eval("""
      var realGOPD = Object.getOwnPropertyDescriptor;
      Object.getOwnPropertyDescriptor = function (o, k) { return realGOPD(o, k); };
    """)
    out = _capture(ctx)
    assert out.startswith("{") and "screenshot_unavailable" in out, (
        f"a blinded detector must produce the verdict, got: {out[:120]}"
    )
    v = json.loads(out)
    assert v["screenshot_unavailable"]["reason"] == "layout_tampered"
    kinds = [h["kind"] for h in v["screenshot_unavailable"]["hits"]]
    assert "detector_integrity" in kinds, kinds


def test_accessor_install_on_a_legacy_name_fires_the_verdict():
    """The design's one-line page-controlled off-switch: an accessor on a
    watch-listed name. The denial is TERMINAL — no substitute pixels, the
    diagram lane is not a fallback (it reads the same state)."""
    ctx = _ctx()
    ctx.eval("""
      Object.defineProperty(Element.prototype, "__box", {
        get: function () { return { x: 0, y: 0, width: 99999, height: 99999 }; },
        configurable: true
      });
    """)
    out = _capture(ctx)
    assert "screenshot_unavailable" in out, "the accessor must trip the wire"
    v = json.loads(out)
    assert v["screenshot_unavailable"]["reason"] == "layout_tampered"
    assert v["screenshot_unavailable"]["persists_across_navigation"] is True
    hits = v["screenshot_unavailable"]["hits"]
    assert any(h["name"] == "__box" for h in hits), hits
    assert "<svg" not in out, "never substitute pixels after denial"
    assert "<rect" not in out, "the diagram lane is not a fallback after denial"


def test_engine_legit_data_writes_never_trip_the_wire():
    """The engine's own data writes of watch-listed names (inert under B3 —
    e.g. the top-layer stage names on dialogs) must NOT fire the verdict;
    only accessor installs do."""
    ctx = _ctx("""<html><body><div id="t">hello</div></body></html>""")
    # An engine-legit-shaped data property on an element (what __backdropBox
    # writes look like): plain data value, no accessor.
    ctx.eval("document.getElementById('t').__backdropBox = { x: 1, y: 1, w: 2, h: 2 };")
    out = _capture(ctx)
    assert out.startswith("<svg"), (
        f"a plain data write must not fire the tripwire, got: {out[:100]}"
    )


def test_tamper_persists_across_navigation_same_realm():
    """Prototype-class poison survives __load (the realm is reused): one
    hostile page's accessor flips subsequent captures in the same realm —
    the verdict carries persists_across_navigation, and the host does not
    auto-recycle (the agent decides)."""
    ctx = _ctx()
    ctx.eval("""
      Object.defineProperty(Element.prototype, "__lines", {
        get: function () { return []; },
        configurable: true
      });
    """)
    out1 = _capture(ctx)
    assert "screenshot_unavailable" in out1
    # A fresh navigation in the SAME realm: the prototype poison persists.
    ctx.eval(f"__load({json.dumps(html_to_tree('<html><body><div>benign</div></body></html>'))}, 'https://example2.com/');")
    out2 = _capture(ctx)
    assert "screenshot_unavailable" in out2, (
        "prototype-class poison must persist across __load in the same realm"
    )
    v = json.loads(out2)
    assert v["screenshot_unavailable"]["persists_across_navigation"] is True


def test_clean_page_captures_normally():
    """The honest baseline: a clean page's capture is unaffected by B4/B5 —
    the tripwire is defense-in-depth, not a tax on every capture."""
    ctx = _ctx()
    out = _capture(ctx)
    assert out.startswith("<svg") and "hello" in out, (
        f"a clean capture must produce the SVG with the page content, got {out[:100]}"
    )
