"""DataDome solver drives the slider through the HOST ACTION LANE.

Trust contract regression: the solver must invoke the engine-internal
trusted dispatcher (__dragSelector) from host Python — never construct
events in page-realm JS with forged isTrusted/__trusted init bits. The
widget fixture records every event it receives and only passes when a
trusted drag actually moved the handle into the target zone.
"""

import asyncio
import json

import httpx
import pytest

from webresearch.cache import HttpCache
from webresearch.engine import datadome as dd
from webresearch.session import Session

BASE = "https://dd.test"
FRAME_URL = "https://geo.captcha-delivery.com/captcha/?t=fe"

WRAPPER = """<html><body class="dd-response-page--captcha" data-dd-response-page="captcha">
<script>var dd={'rt':'c','cid':'AHrlqTESTCID','hsh':'2F05TESTHASH','t':'fe','s':46694}</script>
<script data-cfasync="false" src="https://ct.captcha-delivery.com/c.js"></script>
<iframe src="%s" title="DataDome CAPTCHA"></iframe>
</body></html>""" % FRAME_URL

HARD_BLOCK_WRAPPER = """<html><body class="dd-response-page--hard-block" data-dd-response-page="hard-block">
<script>var dd={'rt':'c','cid':'AHrlqTESTCID','hsh':'2F05TESTHASH','t':'bv','s':46694}</script>
<script data-cfasync="false" src="https://ct.captcha-delivery.com/c.js"></script>
</body></html>"""

# The widget behaves like the real one: its OWN script moves the handle in
# response to pointermove and decides pass/fail on pointerup. Geometry is
# real layout (absolute boxes), so the host lane's measured drag distance
# is what reaches the target zone.
WIDGET = """<html><body>
<div class="sliderContainer" style="position:relative;width:300px;height:40px">
  <div class="sliderTarget" style="position:absolute;left:260px;top:0;width:40px;height:40px"></div>
  <div class="slider" style="position:absolute;left:0;top:0;width:40px;height:40px"></div>
</div>
<div id="analyticsCaptchaPassed" data-analytics-captcha-passed="false"></div>
<script>
window.__evts = [];
var handle = document.querySelector('.sliderContainer .slider');
var dragging = false, moved = 0;
function rec(t, e) {
  window.__evts.push({type: t, trusted: !!e.isTrusted, x: e.clientX || 0, mv: e.movementX || 0});
}
['pointerover', 'pointerdown', 'pointerup', 'mousedown', 'mouseup', 'click'].forEach(function (t) {
  handle.addEventListener(t, function (e) { rec(t, e); });
});
handle.addEventListener('pointerdown', function (e) { dragging = true; });
document.addEventListener('pointermove', function (e) {
  rec('pointermove', e);
  if (dragging) { moved += (e.movementX || 0); handle.style.left = Math.max(0, moved) + 'px'; }
});
handle.addEventListener('pointerup', function (e) {
  dragging = false;
  if (moved >= 255) {
    document.getElementById('analyticsCaptchaPassed').setAttribute('data-analytics-captcha-passed', 'true');
  }
});
</script>
</body></html>"""


class EvalRecorder:
    """Host-side spy on the frame realm's eval seam (records every call the
    solver makes; delegates everything to the real engine context)."""

    def __init__(self, real):
        self.real = real
        self.calls = []

    def eval(self, expr):
        self.calls.append(str(expr))
        return self.real.eval(expr)

    def execute_pending_job(self):
        return self.real.execute_pending_job()

    def __getattr__(self, name):
        return getattr(self.real, name)


@pytest.fixture
def env(tmp_path, monkeypatch):
    from webresearch import cache

    monkeypatch.setattr(cache, "CACHE", HttpCache())

    async def make(wrapper=WRAPPER, widget=WIDGET):
        routes = {BASE + "/": wrapper, FRAME_URL: widget}

        def handler(request):
            url = str(request.url)
            assert url in routes, f"unexpected request {url}"
            return httpx.Response(200, text=routes[url], headers={
                "content-type": "text/html", "cache-control": "no-store"})

        client = httpx.AsyncClient(transport=httpx.MockTransport(handler), follow_redirects=True)
        session = Session(client, "dd-host-lane")
        await session.goto(BASE + "/")
        return session, client

    return make


@pytest.mark.asyncio
async def test_solve_slider_uses_host_lane_and_trusted_events(env):
    session, client = await env()
    try:
        frame = dd._challenge_frame(session)
        assert frame is not None, "challenge frame must load through the native frame lane"
        real_ctx = frame.js_info.get("ctx")
        assert real_ctx is not None, "challenge frame must have a live realm"
        recorder = EvalRecorder(real_ctx)
        frame.js_info["ctx"] = recorder

        attempt = await dd.solve_slider(session, overshoot=1.0)

        # 1. The drag went through the engine-internal trusted dispatcher.
        # T12-D1: the lane is a frozen dispatcher now — the call shape is
        # globalThis["__hlXXX"]("dragSelector", "<secret>", [...]). The
        # dragSelector NAME inside the call is the recognition marker.
        drag_calls = [c for c in recorder.calls if '"dragSelector"' in c]
        assert drag_calls, f"no host-lane dragSelector dispatch; calls: {recorder.calls[:6]}"
        # 2. NO page-realm event construction was injected.
        for call in recorder.calls:
            assert "new PointerEvent(" not in call, call[:120]
            assert "new MouseEvent(" not in call, call[:120]
            assert "isTrusted: true" not in call and "__trusted: true" not in call, call[:120]
        # 3. The widget received a real trusted cascade and passed honestly.
        assert attempt.dragged is True
        assert attempt.passed is True, attempt.notes
        assert attempt.pass_signal == "true"
        assert "host-lane __dragSelector" in attempt.notes
        evts = json.loads(real_ctx.eval("JSON.stringify(window.__evts)"))
        assert evts, "widget received no events"
        assert all(e["trusted"] is True for e in evts), evts[:6]
        types = {e["type"] for e in evts}
        assert {"pointerover", "pointerdown", "pointermove", "pointerup", "mousedown", "mouseup"} <= types
        # The drag really moved the handle (cumulative movementX reached the zone).
        total_mv = sum(e["mv"] for e in evts if e["type"] == "pointermove")
        assert total_mv >= 255
        assert attempt.distance > 200
    finally:
        await session.close()
        await client.aclose()


@pytest.mark.asyncio
async def test_solve_end_to_end_ok_verdict(env):
    session, client = await env()
    try:
        report = await dd.solve(session, retries=1)
        assert report["ok"] is True, report
        assert report["detection"]["kind"] == "captcha"
        assert report["attempts"][0]["passed"] is True
        # No cookie was minted by the fixture: the report must not claim one.
        assert report["datadome_cookie"] is False
    finally:
        await session.close()
        await client.aclose()


@pytest.mark.asyncio
async def test_hard_block_needs_new_ip(env):
    session, client = await env(wrapper=HARD_BLOCK_WRAPPER)
    try:
        report = await dd.solve(session, retries=1)
        assert report["ok"] is False
        assert report["needs_new_ip"] is True
        assert report["attempts"] == []
    finally:
        await session.close()
        await client.aclose()


@pytest.mark.asyncio
async def test_missing_frame_needs_human(env):
    wrapper = WRAPPER.replace(f'<iframe src="{FRAME_URL}" title="DataDome CAPTCHA"></iframe>', "")
    session, client = await env(wrapper=wrapper)
    try:
        report = await dd.solve(session, retries=1)
        assert report["ok"] is False
        assert report["needs_human"] is True
    finally:
        await session.close()
        await client.aclose()


@pytest.mark.asyncio
async def test_unrendered_slider_is_honest(env):
    widget = WIDGET.replace('<div class="slider"', '<div class="notslider"')
    session, client = await env(widget=widget)
    try:
        attempt = await dd.solve_slider(session)
        assert attempt.dragged is False
        assert attempt.passed is False
        assert "no slider" in attempt.notes
    finally:
        await session.close()
        await client.aclose()
