"""Hermetic regression tests for the mini-DOM event model upgrade:
real stopPropagation / stopImmediatePropagation, capture phase, once /
passive / dedupe options, cancelable-aware preventDefault, and the
host-owned trust gate (page-realm JS can no longer forge isTrusted).

Runs through the product path (run_scripts -> doshgentv8 V8 realm), not a
hand-rolled VM, so it pins the shipped engine's behavior.
"""

from __future__ import annotations

import asyncio
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import httpx

from webresearch.engine.runtime import _host_eval
from webresearch.engine.runtime import run_scripts

URL = "https://events.example/page.html"
HTML = """<!doctype html><html><body>
<div id="outer"><div id="mid"><button id="btn" type="button">Go</button></div></div>
<script>window.__rec = [];</script>
</body></html>"""


def _client():
    c = httpx.Client()
    c.headers = {"user-agent": "test-event-model"}
    return c


async def _ctx():
    _, info = await run_scripts(HTML, URL, _client(), force=True)
    return info["ctx"]


def _eval(ctx, js):
    return ctx.eval(js)


def test_stop_propagation_halts_bubbling():
    async def run():
        ctx = await _ctx()
        _eval(ctx, """
          window.__hits = [];
          document.getElementById('btn').addEventListener('click', function (e) {
            window.__hits.push('btn'); e.stopPropagation();
          });
          document.getElementById('mid').addEventListener('click', function () { window.__hits.push('mid'); });
          document.getElementById('outer').addEventListener('click', function () { window.__hits.push('outer'); });
          document.getElementById('btn').dispatchEvent(new Event('click', { bubbles: true }));
        """)
        hits = json.loads(_eval(ctx, "JSON.stringify(window.__hits)"))
        assert hits == ["btn"], f"stopPropagation must halt bubbling: {hits}"
    asyncio.run(run())


def test_stop_immediate_propagation_halts_same_node_and_ancestors():
    async def run():
        ctx = await _ctx()
        _eval(ctx, """
          window.__hits = [];
          var b = document.getElementById('btn');
          b.addEventListener('click', function (e) { window.__hits.push('first'); e.stopImmediatePropagation(); });
          b.addEventListener('click', function () { window.__hits.push('second'); });
          document.getElementById('mid').addEventListener('click', function () { window.__hits.push('mid'); });
          b.dispatchEvent(new Event('click', { bubbles: true }));
        """)
        hits = json.loads(_eval(ctx, "JSON.stringify(window.__hits)"))
        assert hits == ["first"], f"stopImmediatePropagation must halt everything after: {hits}"
    asyncio.run(run())


def test_capture_phase_fires_root_down_before_target():
    async def run():
        ctx = await _ctx()
        _eval(ctx, """
          window.__order = [];
          document.getElementById('outer').addEventListener('click', function () { window.__order.push('outer-capture'); }, true);
          document.getElementById('mid').addEventListener('click', function () { window.__order.push('mid-capture'); }, { capture: true });
          document.getElementById('btn').addEventListener('click', function () { window.__order.push('btn-target'); });
          document.getElementById('outer').addEventListener('click', function () { window.__order.push('outer-bubble'); });
          document.getElementById('btn').dispatchEvent(new Event('click', { bubbles: true }));
        """)
        order = json.loads(_eval(ctx, "JSON.stringify(window.__order)"))
        assert order == ["outer-capture", "mid-capture", "btn-target", "outer-bubble"], order
    asyncio.run(run())


def test_once_listener_fires_exactly_once():
    async def run():
        ctx = await _ctx()
        _eval(ctx, """
          window.__n = 0;
          var b = document.getElementById('btn');
          b.addEventListener('click', function () { window.__n++; }, { once: true });
          b.dispatchEvent(new Event('click', { bubbles: true }));
          b.dispatchEvent(new Event('click', { bubbles: true }));
        """)
        assert _eval(ctx, "window.__n") == 1
    asyncio.run(run())


def test_passive_prevent_default_is_ignored():
    async def run():
        ctx = await _ctx()
        _eval(ctx, """
          var b = document.getElementById('btn');
          b.addEventListener('click', function (e) { e.preventDefault(); }, { passive: true });
          window.__ret = b.dispatchEvent(new Event('click', { bubbles: true, cancelable: true }));
        """)
        # passive listener's preventDefault is a no-op -> dispatch returns true
        assert _eval(ctx, "window.__ret") is True
    asyncio.run(run())


def test_prevent_default_respects_cancelable():
    async def run():
        ctx = await _ctx()
        _eval(ctx, """
          var b = document.getElementById('btn');
          b.addEventListener('click', function (e) { e.preventDefault(); });
          window.__nonCancelable = b.dispatchEvent(new Event('click', { bubbles: true, cancelable: false }));
          window.__cancelable = b.dispatchEvent(new Event('click', { bubbles: true, cancelable: true }));
        """)
        assert _eval(ctx, "window.__nonCancelable") is True   # not cancelable -> not prevented
        assert _eval(ctx, "window.__cancelable") is False     # cancelable -> prevented
    asyncio.run(run())


def test_duplicate_listener_registers_once():
    async def run():
        ctx = await _ctx()
        _eval(ctx, """
          window.__n = 0;
          var b = document.getElementById('btn');
          function h() { window.__n++; }
          b.addEventListener('click', h);
          b.addEventListener('click', h);           // deduped (same fn+capture)
          b.addEventListener('click', h, true);     // distinct capture -> separate
          b.dispatchEvent(new Event('click', { bubbles: true }));
        """)
        # bubble handler once + capture handler once = 2
        assert _eval(ctx, "window.__n") == 2
    asyncio.run(run())


def test_page_js_cannot_forge_is_trusted():
    async def run():
        ctx = await _ctx()
        forged = _eval(ctx, "new Event('click', { isTrusted: true }).isTrusted")
        assert forged is False, "init.isTrusted from page JS must be ignored"
        forged2 = _eval(ctx, "new Event('click', { __trusted: true }).isTrusted")
        assert forged2 is False, "init.__trusted:true from page JS must be ignored"
        # programmatic dispatch is untrusted
        _eval(ctx, """
          window.__t = null;
          document.getElementById('btn').addEventListener('click', function (e) { window.__t = e.isTrusted; });
          document.getElementById('btn').dispatchEvent(new Event('click', { bubbles: true, isTrusted: true }));
        """)
        assert _eval(ctx, "window.__t") is False
        # isTrusted is locked: page cannot redefine it
        locked = _eval(ctx, """
          (function () { var e = new Event('x'); try { Object.defineProperty(e, 'isTrusted', { value: true }); return e.isTrusted; } catch (err) { return 'locked'; } })()
        """)
        assert locked in (False, "locked"), locked
    asyncio.run(run())


def test_host_action_lane_is_trusted():
    async def run():
        ctx = await _ctx()
        _eval(ctx, """
          window.__clickTrust = null;
          document.getElementById('btn').addEventListener('click', function (e) { window.__clickTrust = e.isTrusted; });
        """)
        _host_eval(ctx, "__click('btn')")
        assert _eval(ctx, "window.__clickTrust") is True, "host-lane click must be trusted"
        # programmatic el.click() is untrusted (spec)
        _eval(ctx, """
          window.__clickTrust = null;
          document.getElementById('btn').click();
        """)
        assert _eval(ctx, "window.__clickTrust") is False, "programmatic el.click() must be untrusted"
    asyncio.run(run())


_CASCADE_TYPES = (
    "pointerover", "mouseover", "pointerenter", "mouseenter",
    "pointermove", "mousemove", "pointerdown", "mousedown",
    "pointerup", "mouseup", "click",
    "pointerout", "mouseout", "pointerleave", "mouseleave",
)


def test_native_click_cascade_spec_order():
    async def run():
        ctx = await _ctx()
        types = json.dumps(list(_CASCADE_TYPES))
        _eval(ctx, f"""
          window.__seq = [];
          var b = document.getElementById('btn');
          {types}.forEach(function (t) {{
            b.addEventListener(t, function () {{ window.__seq.push(t); }});
          }});
        """)
        _host_eval(ctx, "__click('btn')")
        seq = json.loads(_eval(ctx, "JSON.stringify(window.__seq)"))
        assert seq == list(_CASCADE_TYPES), f"native cascade out of spec order: {seq}"
    asyncio.run(run())


def test_focus_fires_after_mousedown_not_before_pointerover():
    async def run():
        ctx = await _ctx()
        _eval(ctx, """
          window.__seq = [];
          var b = document.getElementById('btn');
          ['pointerover', 'mousedown', 'focus', 'click'].forEach(function (t) {
            b.addEventListener(t, function () { window.__seq.push(t); });
          });
        """)
        _host_eval(ctx, "__click('btn')")
        seq = json.loads(_eval(ctx, "JSON.stringify(window.__seq)"))
        if "focus" in seq:
            assert seq.index("focus") > seq.index("mousedown"), f"focus must follow mousedown: {seq}"
            assert seq.index("focus") > seq.index("pointerover"), seq
    asyncio.run(run())


def test_enter_and_leave_events_do_not_bubble():
    async def run():
        ctx = await _ctx()
        _eval(ctx, """
          window.__ancestorEnter = [];
          ['pointerenter', 'mouseenter', 'pointerleave', 'mouseleave'].forEach(function (t) {
            document.getElementById('mid').addEventListener(t, function () { window.__ancestorEnter.push('mid:' + t); });
            document.getElementById('outer').addEventListener(t, function () { window.__ancestorEnter.push('outer:' + t); });
          });
        """)
        _host_eval(ctx, "__click('btn')")
        hits = json.loads(_eval(ctx, "JSON.stringify(window.__ancestorEnter)"))
        assert hits == [], f"enter/leave must not bubble to ancestors: {hits}"
    asyncio.run(run())


def test_programmatic_click_fires_no_pointer_or_mouse_events():
    async def run():
        ctx = await _ctx()
        types = json.dumps(list(_CASCADE_TYPES))
        _eval(ctx, f"""
          window.__seq = [];
          var b = document.getElementById('btn');
          {types}.forEach(function (t) {{
            b.addEventListener(t, function () {{ window.__seq.push(t); }});
          }});
          b.click();
        """)
        seq = json.loads(_eval(ctx, "JSON.stringify(window.__seq)"))
        assert "click" in seq, f"programmatic click must fire click: {seq}"
        for forbidden in ("pointerover", "pointerdown", "pointerup", "mousedown", "mouseup", "pointermove"):
            assert forbidden not in seq, f"programmatic el.click() must not fire {forbidden}: {seq}"
    asyncio.run(run())
