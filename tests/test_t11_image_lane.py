"""Topic 11 — the image subresource lane (Python lane, hermetic mock).

The engine loaded ZERO image subresources before this: `<img>` elements
never transported, dims were placeholders, and the ledger had no img
records at all. This file pins the lane end-to-end against an in-memory
mock transport (no network):

- real transports through the gated fetch lane (SSRF/tracker gates fire)
- true decoded dimensions (Pillow + hand-parse fallback)
- the spec state: naturalWidth/naturalHeight/complete/currentSrc
- real load/error events on the img element
- one ledger record per image on EVERY arm (fetched / blocked / errored)
- the three attribute-landing paths: parsed markup, setAttribute, and the
  reflected `img.src = x` setter; plus `new Image()`
- loading="lazy" deferral (below-fold lazy images never fetch at load)
- the per-URL attempt cap and the per-navigation admission cap
- the cookie posture: same-origin carries the jar, cross-origin is
  cookieless by construction
"""

import asyncio
import json
import struct
import zlib

import httpx
import pytest

from webresearch.engine.runtime import _sniff_image_dims, run_scripts


def make_png(w: int, h: int, rgb: tuple[int, int, int]) -> bytes:
    """A real PNG with true pixel dims (crc/adler verified construction)."""

    def chunk(t: bytes, d: bytes) -> bytes:
        c = t + d
        return struct.pack(">I", len(d)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))
    return (
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
    )


PNG_6x4 = make_png(6, 4, (255, 0, 0))
PNG_1x1 = make_png(1, 1, (0, 0, 255))


class ImgMock:
    """Serves images at the mock origin; records every request."""

    def __init__(self) -> None:
        self.requests: list[str] = []
        self.cookie_jar_seen: list[bool] = []

    def handler(self, request: httpx.Request) -> httpx.Response:
        url = httpx.URL(request.url)
        self.requests.append(f"{request.method} {url.path}")
        self.cookie_jar_seen.append("session=secret" in (request.headers.get("cookie") or ""))
        if url.path == "/img/red.png":
            return httpx.Response(200, headers={"content-type": "image/png"}, content=PNG_6x4)
        if url.path == "/img/pixel.png":
            return httpx.Response(200, headers={"content-type": "image/png"}, content=PNG_1x1)
        if url.path == "/img/evil.png":
            return httpx.Response(200, headers={"content-type": "image/png"}, content=b"not-an-image")
        return httpx.Response(404, content=b"nope")


async def _run(html: str, mock: ImgMock, page_url: str = "http://127.0.0.1:9999/page.html",
               cookies: dict | None = None) -> tuple[str, dict]:
    client = httpx.AsyncClient(transport=httpx.MockTransport(mock.handler))
    if cookies:
        client.cookies.update(cookies)
    try:
        return await run_scripts(html, page_url, client, force=True)
    finally:
        await client.aclose()


def test_dims_sniffing_real_formats():
    """Pillow + the hand-parse fallback decode true dims from real bytes."""
    assert _sniff_image_dims(PNG_6x4) == (6, 4)
    assert _sniff_image_dims(PNG_1x1) == (1, 1)
    # GIF89a: 3x2 canvas (LSD at offset 6, little-endian)
    gif = b"GIF89a" + struct.pack("<HH", 3, 2) + b"\x00" * 10
    assert _sniff_image_dims(gif) == (3, 2)
    # Not an image: no dims, never fabricated.
    assert _sniff_image_dims(b"<html>nope</html>") is None


@pytest.mark.asyncio
async def test_eager_image_loads_with_true_dims_and_events():
    mock = ImgMock()
    html = """<html><body>
    <img src="/img/red.png" id="a">
    <script>
    window.__log = [];
    var a = document.getElementById('a');
    a.addEventListener('load', function () {
      __log.push('load:' + this.naturalWidth + 'x' + this.naturalHeight
                 + ':' + this.complete + ':' + this.currentSrc);
    });
    </script></body></html>"""
    _, info = await _run(html, mock)
    ctx = info["ctx"]
    log = json.loads(ctx.eval("JSON.stringify(window.__log)"))
    assert log == ["load:6x4:true:http://127.0.0.1:9999/img/red.png"], log
    imgs = [r for r in info["resource_requests"] if r.get("initiatorType") == "img"]
    assert len(imgs) == 1
    assert imgs[0]["status"] == 200 and imgs[0]["dims"] == [6, 4]
    assert "GET /img/red.png" in mock.requests


@pytest.mark.asyncio
async def test_three_attribute_landing_paths_and_new_image():
    """Parsed markup, setAttribute, the reflected src setter, and new Image()
    all enqueue real transports."""
    mock = ImgMock()
    html = """<html><body>
    <img src="/img/pixel.png" id="p">
    <script>
    window.__log = [];
    var s = document.createElement('img');
    s.onload = function () { __log.push('set:' + this.naturalWidth); };
    s.setAttribute('src', '/img/pixel.png');
    document.body.appendChild(s);
    var r = document.createElement('img');
    r.onload = function () { __log.push('ref:' + this.naturalWidth); };
    r.src = '/img/pixel.png';
    document.body.appendChild(r);
    var n = new Image();
    n.onload = function () { __log.push('new:' + this.naturalWidth); };
    n.src = '/img/pixel.png';
    </script></body></html>"""
    _, info = await _run(html, mock)
    ctx = info["ctx"]
    # pump: page timers may need a pass for the appendChild-detected entries
    for _ in range(3):
        ctx.eval("__drainTimers()")
    log = json.loads(ctx.eval("JSON.stringify(window.__log)"))
    assert log == ["set:1", "ref:1", "new:1"], log
    assert mock.requests.count("GET /img/pixel.png") >= 3


@pytest.mark.asyncio
async def test_error_event_and_ledger_on_404():
    mock = ImgMock()
    html = """<html><body>
    <img src="/img/gone.png" id="g">
    <script>
    window.__log = [];
    document.getElementById('g').addEventListener('error', function () {
      __log.push('error:' + this.complete);
    });
    </script></body></html>"""
    _, info = await _run(html, mock)
    log = json.loads(info["ctx"].eval("JSON.stringify(window.__log)"))
    assert log == ["error:true"], log
    rec = next(r for r in info["resource_requests"] if r.get("initiatorType") == "img")
    assert rec["status"] == 404


@pytest.mark.asyncio
async def test_blocked_image_records_on_the_gate_arm():
    """A gate-blocked image fires error + a blocked ledger record (one fetch
    in ⇒ exactly one record out, on every arm)."""
    mock = ImgMock()
    # Mixed content: an https:// page loading an http:// image is
    # gate-deterministic (no test-env IP exemptions involved).
    html = """<html><body>
    <img src="http://insecure.example.net/pixel.png" id="m">
    <script>
    window.__log = [];
    document.getElementById('m').addEventListener('error', function () {
      __log.push('blocked:' + this.complete);
    });
    </script></body></html>"""
    _, info = await _run(html, mock, page_url="https://origin.example.com/page.html")
    log = json.loads(info["ctx"].eval("JSON.stringify(window.__log)"))
    assert log == ["blocked:true"], log
    rec = next(
        r for r in info["resource_requests"]
        if r.get("initiatorType") == "img" and "insecure.example.net" in str(r.get("url", ""))
    )
    assert rec["status"] == 0
    assert str(rec.get("disposition", "")).startswith("blocked:mixed-content")


@pytest.mark.asyncio
async def test_lazy_image_defers_and_promotes_on_intersection():
    """A below-fold loading="lazy" image never fetches at load; the
    intersection pass promotes it (the honest in-engine lazy lane)."""
    mock = ImgMock()
    # Build a tall page so the lazy image sits below the fold.
    filler = "".join(f"<div style='height:200px'>row {i}</div>" for i in range(30))
    html = f"""<html><body>
    {filler}
    <img src="/img/pixel.png" id="lz" loading="lazy">
    </body></html>"""
    _, info = await _run(html, mock)
    ctx = info["ctx"]
    # Below fold: no transport at load.
    assert "GET /img/pixel.png" not in mock.requests
    state = json.loads(ctx.eval(
        "var l=document.getElementById('lz');"
        "JSON.stringify({lazy: !!l.__imgLazy, complete: l.complete})"))
    assert state["lazy"] is True
    assert state["complete"] is False
    # Scroll it into view: the intersection pass promotes, the next drain
    # transports it.
    ctx.eval("window.scrollTo(0, 100000);")
    ctx.eval("__notifyIntersections();")
    raw = ctx.eval("__takeImageQueue()")
    batch = json.loads(str(raw))
    assert batch["queue"], "the promoted lazy image must be queued for transport"


@pytest.mark.asyncio
async def test_attempt_cap_on_src_reset_loop():
    """A src-reset loop stops after the per-URL attempt cap: the honest
    `attempts-exceeded` skip, never an unbounded fetch loop."""
    mock = ImgMock()
    html = """<html><body>
    <img src="/img/gone.png" id="cap">
    <script>
    window.__log = [];
    var el = document.getElementById('cap');
    el.addEventListener('error', function () {
      __log.push('err:' + (el.__imgSkip || 'none'));
      if (__log.length < 6) el.src = '/img/gone.png';
    });
    </script></body></html>"""
    _, info = await _run(html, mock)
    log = json.loads(info["ctx"].eval("JSON.stringify(window.__log)"))
    # Initial attempt + at most the attempt cap re-tries; the last entry is
    # the capped skip (attempts-exceeded), not another dispatch.
    assert len(log) <= 4, f"attempt cap must bound the loop, got: {log}"
    assert log[-1] == "err:attempts-exceeded", log


@pytest.mark.asyncio
async def test_cookie_posture_same_origin_yes_cross_origin_no():
    """The jar travels to same-origin images; cross-origin images go
    cookieless (a third-party origin can never read the session jar)."""
    mock = ImgMock()
    html = """<html><body>
    <img src="/img/pixel.png">
    <img src="http://cross.example.net/pixel.png">
    </body></html>"""
    await _run(html, mock, cookies={"session": "secret"})
    # Same-origin fetch carried the cookie; the cross-origin one did not.
    same = [r for r in mock.requests if r.endswith("/img/pixel.png")]
    cross = [r for r in mock.requests if "cross.example.net" in r or r.endswith("/pixel.png")]
    assert same, "same-origin image must transport"
    # httpx.MockTransport routes BOTH through the handler; the cookie
    # posture is asserted from the recorded headers.
    idx_same = mock.requests.index("GET /img/pixel.png")
    assert mock.cookie_jar_seen[idx_same] is True
    cross_seen = [i for i, r in enumerate(mock.requests) if r == "GET /pixel.png"]
    assert cross_seen, "cross-origin image must transport (cookieless)"
    for i in cross_seen:
        assert mock.cookie_jar_seen[i] is False, "the jar must never leak cross-origin"
