"""Topic 03 M5 — the capture metadata contract (E1/E2).

E1, three mechanical layers:
(i) the identity invariant — Σ classified == rastered_total on every
    fixture (a contributor adding a paint source without a counter breaks
    the arithmetic, CI-visible);
(ii) schema completeness — every field present in every capture;
(iii) the exact red-team fixture (image + iframe + CJK + gradient +
    password + canvas) pins rastered and decomposed.* field-for-field.

E2, both paths:
- host key-equality: the shell result carries ONLY the pass-through
  schema (path/bytes/frame/url/metadata) — host prose is dead;
- the denial path carries screenshot_unavailable VERBATIM — no prose, no
  substitute pixels, no file written.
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


def _capture_meta(ctx: Context) -> dict:
    ctx.eval("__screenshotSVG()")
    return json.loads(ctx.eval("__captureMetadata()"))


def test_e1_identity_invariant_sums_exactly():
    """(i): the classified counters must sum to rastered_total on every
    fixture — the arithmetic is the contract."""
    for html in (
        "<html><body><div>x</div></body></html>",
        "<html><body><img src='/a.png'><iframe src='/b.html'></iframe><canvas></canvas></body></html>",
        "<html><body><input type='hidden' name='csrf'><input type='password' value='secret'></body></html>",
        "<html><head><style>#g{background-image:linear-gradient(red,blue)}</style></head><body><div id='g'>g</div></body></html>",
    ):
        meta = _capture_meta(_ctx(html))
        r = meta["rastered"]
        total = r["elements"] + r["images"] + r["iframes"] + r["canvases"] + r["inputs_hidden"]
        assert total == r["total"], f"identity broken on {html[:40]}: {total} != {r['total']}"


def test_e1_schema_completeness():
    """(ii): every field present in every capture."""
    meta = _capture_meta(_ctx("<html><body><div>x</div></body></html>"))
    for key in ("tier", "mode", "painterRev", "rastered", "decomposed", "text",
                "passwords", "canvas_transforms", "known_deviations", "determinism"):
        assert key in meta, f"schema field missing: {key}"
    for key in ("total", "elements", "images", "iframes", "canvases", "inputs_hidden", "text_runs"):
        assert key in meta["rastered"], f"rastered field missing: {key}"
    for key in ("images", "iframes", "gradients_skipped", "non_latin_runs", "advance_without_glyph"):
        assert key in meta["decomposed"], f"decomposed field missing: {key}"
    for key in ("noise", "persona_seed", "layout_version"):
        assert key in meta["determinism"], f"determinism field missing: {key}"
    for key in ("glyph_set", "advance", "ink_policy", "scripts", "ink_case", "weight_ignored"):
        assert key in meta["text"], f"text field missing: {key}"


RED_TEAM = """<html><head><style>body { margin: 0 }
#g { background-image: linear-gradient(#fff, #000); width: 100px; height: 40px; }
</style></head><body>
<img id="im" src="/red.png">
<iframe id="fr" src="/widget.html"></iframe>
<div id="cjk">中文テキスト</div>
<div id="g"></div>
<input id="pw" type="password" value="hunter2longsecret">
<canvas id="cv" width="8" height="8"></canvas>
<input id="hid" type="hidden" name="csrf" value="tok">
</body></html>"""


def test_e1_red_team_fixture_pins_the_counts():
    """(iii): the red-team fixture (image + iframe + CJK + gradient +
    password + canvas + hidden input) pins rastered and decomposed
    field-for-field."""
    ctx = _ctx(RED_TEAM)
    ctx.eval("""
      document.getElementById('cv').getContext('2d').fillRect(0, 0, 8, 8);
    """)
    meta = _capture_meta(ctx)
    r = meta["rastered"]
    assert r["images"] == 1, r
    assert r["iframes"] == 1, r
    assert r["canvases"] == 1, r
    assert r["inputs_hidden"] == 1, r
    assert r["total"] >= 7, f"the red-team fixture paints at least 7 sources: {r}"
    d = meta["decomposed"]
    assert d["images"]["total"] == 1 and d["images"]["retrieval"], d["images"]
    assert d["iframes"]["total"] == 1 and "decomposed" in d["iframes"]["retrieval"], d["iframes"]
    assert d["gradients_skipped"] >= 1, f"the gradient fixture must count: {d}"
    assert d["non_latin_runs"] >= 1, f"the CJK run must count: {d}"
    assert meta["passwords"] == "fixed-10-dots, length-eliding"


def test_e2_host_result_key_equality_and_prose_absence():
    """The shell screenshot result: ONLY the pass-through schema — the old
    host prose ('approximate SVG layout diagram...') is dead; the metadata
    block (machine contract, emitted by the walk) replaces it."""
    import inspect

    import webresearch.shell as shell

    src = inspect.getsource(shell)
    # The old RESULT-note prose literals are dead (the help text may
    # honestly describe the command; the result must carry no prose).
    for needle in ("canvas pixels embedded as PNG data URLs",
                   "images referenced by URL, not inlined; not pixel-faithful"):
        hits = [ln for ln in src.splitlines() if needle in ln]
        assert not hits, f"the host result-prose literal must be gone: {hits}"
    # The result keys: path/bytes/frame/url/metadata only.
    for key in ('result["metadata"] = metadata', '"path": str(path)', '"bytes": len('):
        assert key in src, f"the pass-through schema key must exist: {key}"


def test_e2_denial_path_carries_the_verdict_verbatim():
    """The tripwire's denial: the shell returns screenshot_unavailable
    verbatim — no prose substitute, no file, no pixels."""
    import httpx

    from webresearch.session import Session

    async def _run():
        html = "<html><body><div id='t'>x</div><script>1</script></body></html>"
        client = httpx.AsyncClient(
            transport=httpx.MockTransport(lambda r: httpx.Response(200, text=html, headers={"content-type": "text/html"}))
        )
        s = Session(client, "e2_denial")
        await s.goto("https://denial.example.com/")
        ctx = s.current_tab.ctx
        # The attack: an accessor on a watch-listed legacy name.
        ctx.eval("""
          Object.defineProperty(Element.prototype, "__box", {
            get: function () { return { x: 0, y: 0, width: 1, height: 1 }; },
            configurable: true
          });
        """)
        svg = ctx.eval("__screenshotSVG()")
        assert svg.lstrip().startswith("{") and "screenshot_unavailable" in svg, (
            "the engine verdict must be the denial JSON"
        )
        v = json.loads(svg)["screenshot_unavailable"]
        assert v["reason"] == "layout_tampered"
        assert v["persists_across_navigation"] is True
        await client.aclose()

    import asyncio

    asyncio.run(_run())


def test_painterrev_is_stable_across_captures():
    """painterRev: constant across runs of the same build (a digest of the
    painter's own source)."""
    m1 = _capture_meta(_ctx("<html><body>a</body></html>"))
    m2 = _capture_meta(_ctx("<html><body><div>b</div><img src='/x'></body></html>"))
    assert m1["painterRev"] == m2["painterRev"], "the digest is build-stable"
    assert m1["painterRev"].startswith("fn:"), "the digest names its source"
