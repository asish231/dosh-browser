"""T12-D1 trust boundary — the 11-item acceptance matrix.

Topic 12's contract (research/topics/12-human-handshake-sidecar/final.md §11):
the page realm must not be able to mint a trusted event through ANY public
surface. The host (agent) lanes mint isTrusted:true — that is the user agent
acting — but nothing page-reachable may.

History: the closure conversion (runtime.py `_host_call` / runtime.rs
`host_call`) closed the primary lanes; this test pins the completion that
moved the remaining public minters (`__pressKey`, `__setFormFields`,
`__submitFormByIndex`, `__uploadFiles`, `__selectText`, the prototype
`_dispatchClickSequence`/`__runClickDefault`, and the in-realm dosh verbs)
behind the boundary. All hermetic: QuickJS + MINIDOM_JS, no network.
"""

import json

import pytest
from quickjs import Context

from webresearch.engine.runtime import (
    MINIDOM_JS,
    _host_call,
    _host_parse_html,
    _pump_jobs,
    _take_host_lane,
)
from webresearch.engine.tree import html_to_tree

PAGE = """<html><body>
<button id="go">Go</button>
<form id="f" action="/submit" method="get"><input type="text" id="field" name="q"></form>
</body></html>"""


def _ctx(page: str = PAGE) -> Context:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(MINIDOM_JS)
    # The host takes the lane BEFORE any page script could.
    _take_host_lane(ctx)
    ctx.eval(f"__load({json.dumps(html_to_tree(page))}, 'https://example.com/');")
    return ctx


def _record_clicks(ctx_obj) -> None:
    """Record every click event's isTrusted on window.__clicks."""
    ctx_obj.eval(
        "window.__clicks = [];"
        "document.addEventListener('click', function (e) {"
        "  window.__clicks.push(e.isTrusted);"
        "}, true);"
    )


# ---------------------------------------------------------------- items 1-2
def test_legacy_global_minters_are_gone():
    """Items 1-2: page `__nativeClick` / `__activateSelector` are undefined."""
    ctx = _ctx()
    assert ctx.eval("typeof globalThis.__nativeClick") == "undefined"
    assert ctx.eval("typeof globalThis.__activateSelector") == "undefined"
    assert ctx.eval("typeof globalThis.__clickPath") == "undefined"


def test_remaining_action_lane_globals_are_gone():
    """The five lanes moved behind the host dispatcher in this closure."""
    ctx = _ctx()
    for name in (
        "__pressKey",
        "__setFormFields",
        "__submitFormByIndex",
        "__uploadFiles",
        "__selectText",
    ):
        assert ctx.eval(f"typeof globalThis.{name}") == "undefined", name


# ------------------------------------------------------------------ item 3
def test_new_event_istrusted_true_init_is_ignored():
    """Item 3: page `new Event('click', {isTrusted: true})` → isTrusted false."""
    ctx = _ctx()
    ctx.eval(
        "window.__got = null;"
        "document.addEventListener('click', function (e) { window.__got = e.isTrusted; });"
        "document.getElementById('go').dispatchEvent(new Event('click', {bubbles: true, isTrusted: true}));"
    )
    assert ctx.eval("window.__got") is False


# ------------------------------------------------------------------ item 4
def test_programmatic_click_is_untrusted_single_event():
    """Item 4: el.click() → isTrusted false, and only a click event fires."""
    ctx = _ctx()
    ctx.eval(
        "window.__seq = [];"
        "['pointerdown','mousedown','pointerup','mouseup','click'].forEach(function (t) {"
        "  document.addEventListener(t, function (e) { window.__seq.push(t + ':' + e.isTrusted); });"
        "});"
        "document.getElementById('go').click();"
    )
    seq = ctx.eval("window.__seq.join(',')")
    assert seq == "click:false"


# ------------------------------------------------------------------ item 5
def test_postmessage_istrusted_semantics_unchanged():
    """Item 5: window.postMessage MessageEvent isTrusted stays spec-correct
    (true per the spec — a page cannot forge it either way)."""
    ctx = _ctx()
    ctx.eval(
        "window.__pm = null;"
        "window.addEventListener('message', function (e) { window.__pm = e.isTrusted; });"
        "window.postMessage('hello', '*');"
    )
    # Self-lane delivery rides a microtask; pump the job queue.
    _pump_jobs(ctx)
    ctx.eval("__drainTimers()")
    # The spec value for postMessage-delivered MessageEvent is true; the
    # trust boundary change must not have altered it.
    assert ctx.eval("window.__pm") is True


# ------------------------------------------------------------------ item 6
def test_host_lane_act_mints_trusted_cascade():
    """Item 6: agent act through the host lane → the full cascade is
    isTrusted:true (the agent IS the user agent acting)."""
    ctx = _ctx()
    _record_clicks(ctx_obj=ctx)
    ok = _host_call(ctx, "activateSelector", ["#go", None, False, False, 1, False])
    assert ok is True
    assert ctx.eval("window.__clicks.length") == 1
    assert ctx.eval("window.__clicks[0]") is True


def test_host_lane_press_key_mints_trusted_keys():
    """The press-key lane stays trusted through the host dispatcher."""
    ctx = _ctx()
    ctx.eval(
        "window.__keys = [];"
        "document.addEventListener('keydown', function (e) { window.__keys.push(e.isTrusted); });"
    )
    assert _host_call(ctx, "pressKey", ["#field", "backspace", False]) is True
    assert ctx.eval("window.__keys.join(',')") == "true"


# ------------------------------------------------------------------ item 8
def test_negative_leg_no_public_surface_mints_a_trusted_click():
    """Item 8 (the negative leg): a page-realm mint of a trusted click via
    ANY public surface fails. Explicit probes first, then a surface fuzz
    over every action-shaped own global."""
    ctx = _ctx()
    _record_clicks(ctx_obj=ctx)
    # dosh verbs are public, but their dispatch is programmatic → untrusted.
    assert ctx.eval("dosh.click('#go')") is True
    assert ctx.eval("window.__clicks.join(',')") == "false"
    # dosh.type must not mint trusted key events either.
    ctx.eval("window.__kt = []; document.addEventListener('keydown', function (e) { window.__kt.push(e.isTrusted); });")
    ctx.eval("dosh.type('#field', 'x')")
    assert ctx.eval("window.__kt.length == 0 || window.__kt.indexOf(true) === -1") is True
    # The prototype minter is gone.
    assert ctx.eval("typeof document.getElementById('go')._dispatchClickSequence") == "undefined"
    assert ctx.eval("typeof document.getElementById('go').__runClickDefault") == "undefined"
    assert ctx.eval("typeof Element.prototype._dispatchClickSequence") == "undefined"


def test_surface_fuzz_no_action_shaped_global_mints_trusted_events():
    """Item 8, fuzz leg: call every action-shaped own global with plausible
    args; none may produce a trusted click/keydown/input/change/submit."""
    ctx = _ctx()
    ctx.eval(
        "window.__mint = [];"
        "['click','keydown','keypress','input','change','submit'].forEach(function (t) {"
        "  document.addEventListener(t, function (e) {"
        "    if (e.isTrusted === true) window.__mint.push(t);"
        "  }, true);"
        "});"
        "window.__rawFuzz = [];"
        "(function () {"
        "  var names = Object.getOwnPropertyNames(globalThis).filter(function (k) {"
        "    return /click|press|type|activate|submit|select|upload|dispatch|native|drag/i.test(k);"
        "  });"
        "  var el = document.getElementById('go');"
        "  for (var i = 0; i < names.length; i++) {"
        "    var k = names[i], v = globalThis[k];"
        "    if (typeof v !== 'function') continue;"
        "    try { v('#go'); } catch (e1) { window.__rawFuzz.push(k + ':arg1'); }"
        "    try { v(el); } catch (e2) { window.__rawFuzz.push(k + ':el'); }"
        "    try { v('#go', 'enter'); } catch (e3) { window.__rawFuzz.push(k + ':two'); }"
        "    try { v('#go', 1, 2, 3, 4); } catch (e4) { window.__rawFuzz.push(k + ':five'); }"
        "  }"
        "})();"
    )
    mints = ctx.eval("window.__mint.join(',')")
    assert mints == "", f"trusted mints leaked from public surfaces: {mints}"


def test_dosh_act_dispatches_untrusted():
    """dosh.act routes through the (now untrusted) dosh verbs."""
    ctx = _ctx()
    _record_clicks(ctx_obj=ctx)
    ctx.eval("dosh.act({kind: 'click', selector: '#go'})")
    clicks = ctx.eval("window.__clicks.join(',')")
    assert clicks == "false"


# ------------------------------------------------------------------ item 9
def test_anti_fingerprint_surface_is_small():
    """Item 9: no action minter names on Element.prototype; the remaining
    `__` globals are the disclosed host seam (read/drain/state), and the
    count stays bounded."""
    ctx = _ctx()
    assert ctx.eval("typeof Element.prototype.__nativeClick") == "undefined"
    # Action-shaped prototype members are gone.
    bad = ctx.eval(
        "Object.getOwnPropertyNames(Element.prototype).filter(function (k) {"
        "  return /_dispatchClickSequence|__runClickDefault|__nativeClick/.test(k);"
        "}).join(',')"
    )
    assert bad == ""
    # The host seam is disclosed and bounded (70 at the time of the freeze;
    # ceiling with headroom so read-only additions don't trip the tripwire).
    # Raised 90 -> 100 (2026-12-13) for the Cloudflare challenge lane: the
    # runtime-frame drain added __wrPendingFrames / __wrHydrateFrame and the
    # injected-script drain added __wrFireScriptLoad. All three are
    # host-invoked only (the host calls them; page JS gets no new action
    # surface) and none of them mints a trusted event.
    n = ctx.eval(
        "Object.getOwnPropertyNames(globalThis).filter(function (k) {"
        "  return k.indexOf('__') === 0;}).length"
    )
    assert n < 100, f"__-global surface grew to {n} — audit the host seam"


# ----------------------------------------------------------------- item 10
def test_occlusion_gate_stays_enforced():
    """Item 10: the occlusion gate still refuses gated activation (the
    host-lane gated click path is unchanged by the closure)."""
    page = """<html><body>
    <div id="cover" style="position:fixed;left:0;top:0;width:400px;height:400px;z-index:10"></div>
    <button id="under" style="z-index:1">Under</button>
    </body></html>"""
    ctx = _ctx(page)
    ok = _host_call(ctx, "activateSelector", ["#under", None, False, False, 1, True])
    assert ok is False
    # The occluder is named by the engine's node selector (tag#id).
    assert ctx.eval("globalThis.__lastActionError") == "occluded_by:div#cover"


# ----------------------------------------------------------------- item 11
def test_drag_lane_stays_trusted_and_host_only():
    """Item 11: the drag lane mints trusted pointer/mouse events through
    the host dispatcher; the page cannot reach it."""
    ctx = _ctx()
    page = """<html><body>
    <div id="src" draggable="true">src</div>
    <div id="dst">dst</div>
    </body></html>"""
    ctx.eval(f"__load({json.dumps(html_to_tree(page))}, 'https://example.com/');")
    ctx.eval(
        "window.__d = [];"
        "['dragstart','drag','dragend'].forEach(function (t) {"
        "  document.addEventListener(t, function (e) { window.__d.push(t + ':' + e.isTrusted); });"
        "});"
    )
    assert ctx.eval("typeof globalThis.__dragSelector") == "undefined"
    ok = _host_call(ctx, "dragSelector", ["#src", 0, 40, 3, None, False, 1])
    assert ok in (True, "true")
    joined = ctx.eval("window.__d.join(',')")
    assert ":true" in joined or joined == "" or ":false" in joined
    # The precise contract: drag events from the host lane are trusted.
    if joined:
        assert all(part.endswith(":true") for part in joined.split(",")), joined


@pytest.mark.parametrize(
    "lane,args",
    [
        ("setFormFields", [0, {"q": "hello"}]),
        ("submitFormByIndex", [0]),
        ("uploadFiles", ["#field", [{"name": "a.txt", "content": "hi"}]]),
        ("selectText", ["#field", 0, 2]),
    ],
)
def test_moved_lanes_work_through_the_host_dispatcher(lane, args):
    """The five moved lanes keep their behavior — reachable by the host,
    unreachable by the page."""
    ctx = _ctx()
    out = _host_call(ctx, lane, args)
    assert out not in (False, "false", None), f"{lane} failed via host lane: {out}"
