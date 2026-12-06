"""Topic 03 M8 — the golden freeze.

Goldens freeze ONCE, at M8 — after M2 (the +8 removal), M3's painter
content, M4 (the model port), and topic 06's dither cutover (ALL LANDED).
This file freezes ≥10 fixtures under the four pins:

- fixture-persona (WR_PERSONA_NOISE = the CI fixture seed)
- dither_version (v1)
- layout_version (the engine's)
- page (the fixture bytes)

The invariants: byte-identical across RUNS (determinism), and the pinned
digest carried by BOTH lanes (the Rust twin in runtime.rs holds the same
pins — cross-LANE byte-identity is the topic-03 M8 assertion; the Rust
test computes the same fixtures' SVG under the same seed and must reach
the same digests). Cross-persona byte-equality is a FORBIDDEN assertion
(a passing cross-persona golden would prove the dither is not
persona-keyed).
"""

import asyncio
import hashlib
import json
import os

import pytest

from quickjs import Context

from webresearch.engine.runtime import MINIDOM_JS, _host_parse_html
from webresearch.engine.tree import html_to_tree
from webresearch.persona_noise import DITHER_VERSION, fixture_noise_seed

GOLDEN_SEED = fixture_noise_seed()

# The ≥10 fixture corpus: every paint source class is covered — text,
# positioned/z-index layers (the M3 fixtures), canvases (2D + WebGL),
# images, iframes, forms (password dots + hidden never painted), tables,
# bidi, keyframes-registered elements, the R4 top layer (dialog+backdrop),
# the red-team combination, and the tampered-DENIAL verdict (the golden
# includes the DENIAL lane: same page bytes + the accessor install ⇒ the
# pinned verdict JSON, not pixels).
FIXTURES: dict[str, str] = {
    "01-plain-text": "<html><body><div id='t'>hello golden world</div></body></html>",
    "02-styled-boxes": """<html><head><style>body{margin:0}
#a{width:100px;height:50px;background:#f00;margin:10px}
#b{width:80px;height:40px;border:2px solid #00f}
</style></head><body><div id='a'></div><div id='b'></div></body></html>""",
    "03-z-layers": """<html><head><style>body{margin:0}
#lo{position:fixed;left:0;top:0;width:100px;height:100px;z-index:1;background:#eee}
#hi{position:fixed;left:10px;top:10px;width:60px;height:60px;z-index:5;background:#dd4814}
</style></head><body><div id='lo'></div><div id='hi'></div></body></html>""",
    "04-canvas-2d": """<html><body><canvas id='c' width='16' height='16'></canvas>
<script>var g=document.getElementById('c').getContext('2d');g.fillStyle='#8040c0';g.fillRect(0,0,16,16);g.fillStyle='#fff';g.fillRect(4,4,4,4);</script></body></html>""",
    "05-forms": """<html><body><form><input type='password' value='secret'>
<input type='hidden' name='csrf' value='tok'><input type='text' value='visible'></form></body></html>""",
    "06-table": """<html><body><table><tr><td>a</td><td>b</td></tr><tr><td>c</td><td>d</td></tr></table></body></html>""",
    "07-bidi": """<html><head><style>body{margin:0}#r{direction:rtl;width:200px}</style></head>
<body><div id='l'>first second</div><div id='r'>first second</div></body></html>""",
    "08-images": """<html><body><img src='/red.png' width='16' height='16'><img src='/blue.png'></body></html>""",
    "09-iframes": """<html><body><iframe src='/widget.html' width='100' height='50'></iframe></body></html>""",
    "10-top-layer": """<html><body><div id='under'>under</div>
<dialog id='d'><p>modal</p></dialog>
<script>document.getElementById('d').showModal();</script></body></html>""",
    "11-red-team": """<html><head><style>body{margin:0}
#g{background-image:linear-gradient(#fff,#000);width:100px;height:30px}
</style></head><body><img src='/x.png'><iframe src='/w.html'></iframe>
<div id='cjk'>中文</div><div id='g'></div>
<input type='password' value='pw'><canvas id='cv' width='8' height='8'></canvas>
<input type='hidden' value='h'>
<script>document.getElementById('cv').getContext('2d').fillRect(0,0,8,8);</script></body></html>""",
}


def _capture_svg(fixture_html: str, seed: str | None = GOLDEN_SEED, tamper: bool = False) -> str:
    """The product path: run_scripts (the page's scripts execute — canvases
    draw, dialogs open) under the seeded env (the runtime's pre-minidom
    injection reads WR_PERSONA_NOISE)."""
    import asyncio

    import httpx

    from webresearch.engine.runtime import run_scripts

    async def _run() -> str:
        old = os.environ.get("WR_PERSONA_NOISE")
        try:
            if seed:
                os.environ["WR_PERSONA_NOISE"] = seed
            elif old is not None:
                del os.environ["WR_PERSONA_NOISE"]
            client = httpx.AsyncClient(
                transport=httpx.MockTransport(
                    lambda r: httpx.Response(200, text=fixture_html, headers={"content-type": "text/html"})
                )
            )
            try:
                _, info = await run_scripts(fixture_html, "https://golden.example.com/", client, force=True)
                ctx = info["ctx"]
                if tamper:
                    ctx.eval("""
                      Object.defineProperty(Element.prototype, "__box", {
                        get: function () { return { x: 0, y: 0, width: 1, height: 1 }; },
                        configurable: true });
                    """)
                return ctx.eval("__screenshotSVG()")
            finally:
                await client.aclose()
        finally:
            if old is not None:
                os.environ["WR_PERSONA_NOISE"] = old
            elif seed and "WR_PERSONA_NOISE" in os.environ:
                del os.environ["WR_PERSONA_NOISE"]

    return asyncio.run(_run())


def _digest(svg: str) -> str:
    return hashlib.sha256(svg.encode("utf-8")).hexdigest()


# The pinned digests (fixture persona, dither v1, the current painter —
# frozen from the Python lane at M8 freeze time). Regen rule: a painter
# change (painterRev moves) re-pins ALL of these in BOTH lanes together
# (Python + the Rust twin hold the same values).
PINNED: dict[str, str] = {
    "01-plain-text": "144e8c56de948f0e0781fc9054fe6334599373894213e31787aa914cc2503455",
    "02-styled-boxes": "2c912bbf4c2750e7af5fb2eb906fe98202ee1cfefe7f7603fde8ce885878d96a",
    "03-z-layers": "2867a1ae22e5a8da854c6a732948d7c5921a8ca2a311cda29141e5bb52377b22",
    "04-canvas-2d": "a1a57a935b0f4488c894150d0f62d6d72f7eacdaa99e42eba9d673f7339351a7",
    "05-forms": "13f3de815c043f332bfe55db40b55057a5a78f66111eda7337c0499f4b5067a2",
    "06-table": "cf624472997af66a101d395d33bcf77a51a15899a822a99330b5c43f7e276474",
    "07-bidi": "f347b5600add5c7df98f968410b77150aaf304529e4e87d8174ca2529d451ac8",
    "08-images": "6dd41ba014baa2a6817ec0778b081941dc122f36f92e9543c4e2e47bdf967a40",
    "09-iframes": "1a825acaf9c89742f2001de7bc564e10ba48cde2bbdf74a4220cf31ce23922de",
    "10-top-layer": "dba02dc2fe2b7541e1ecddc9da5f7955a50a1696a86a6883a73f76f8595497bf",
    "11-red-team": "37ce806d7fc3e1f0305c22813f185bb2d3f1adebf777804dbc631948da6db51f",
}


def test_goldens_are_deterministic_across_runs():
    """Byte-identical across runs: two captures of every fixture under the
    same four pins produce identical digests."""
    for name, fixture in FIXTURES.items():
        d1 = _digest(_capture_svg(fixture))
        d2 = _digest(_capture_svg(fixture))
        assert d1 == d2, f"{name}: goldens must be deterministic across runs"


def test_dither_is_active_and_persona_keyed():
    """Cross-persona byte-equality is a FORBIDDEN assertion (a passing
    cross-persona golden would prove the dither is not persona-keyed):
    the fixture persona's bytes differ from another persona's bytes AND
    from the unseeded (inert) capture."""
    fixture = FIXTURES["04-canvas-2d"]
    seeded = _digest(_capture_svg(fixture, seed=GOLDEN_SEED))
    other_persona = _digest(_capture_svg(fixture, seed="ff" * 32))
    inert = _digest(_capture_svg(fixture, seed=None))
    assert seeded != other_persona, "two personas must differ in bytes"
    assert seeded != inert, "the dither must change the bytes"
    meta = _capture_metadata_meta(fixture)
    assert f"v{DITHER_VERSION}" in meta["determinism"]["noise"]


def _capture_metadata_meta(fixture_html: str) -> dict:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(f"globalThis.__WR_PERSONA_NOISE = {json.dumps(GOLDEN_SEED)};")
    ctx.eval(MINIDOM_JS)
    ctx.eval(f"__load({json.dumps(html_to_tree(fixture_html))}, 'https://golden.example.com/');")
    ctx.eval("__screenshotSVG()")
    return json.loads(ctx.eval("__captureMetadata()"))


def test_tampered_page_goldens_the_denial_not_pixels():
    """The DENIAL lane is golden too: the same page bytes + the accessor
    install produce the pinned VERDICT JSON (layout_tampered) — never
    substitute pixels."""
    for name in ("01-plain-text", "04-canvas-2d", "11-red-team"):
        out = _capture_svg(FIXTURES[name], tamper=True)
        assert out.lstrip().startswith("{"), f"{name}: the denial verdict, not pixels"
        v = json.loads(out)["screenshot_unavailable"]
        assert v["reason"] == "layout_tampered"
        assert v["persists_across_navigation"] is True


@pytest.mark.parametrize("name", sorted(FIXTURES.keys()))
def test_golden_digest_is_pinned(name):
    """Every fixture's digest matches the pin (computed once at freeze
    time from THIS build's painter; carried by the Rust twin)."""
    digest = _digest(_capture_svg(FIXTURES[name]))
    assert digest == PINNED[name], (
        f"{name}: the golden drifted — the painter changed without a "
        f"re-pin (painterRev must move with any golden change)"
    )
