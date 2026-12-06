"""Page Visibility API — found by the Topic 05 M0 kill-switch replay.

The archived Cloudflare orchestrate runs against a document where
``document.visibilityState`` read ``undefined`` — a zero-support probe axis
real Chrome 124 never shows (it is always at least "visible"). The M0
halt-list surfaced it; this file pins the native slice:

- ``document.visibilityState``: "visible" for a background-less document
- ``document.hidden``: the derived boolean
- ``document.hasFocus()``: true while visible (no second window to lose to)
- ``__setVisibility``: the host toggle that dispatches a REAL
  ``visibilitychange`` event (deduped — same-state toggles are no-ops)
"""

import json

from quickjs import Context

from webresearch.engine.runtime import MINIDOM_JS, _host_parse_html
from webresearch.engine.tree import html_to_tree


def _ctx() -> Context:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(MINIDOM_JS)
    tree = html_to_tree("<html><body></body></html>")
    ctx.eval(f"__load({json.dumps(tree)}, 'https://example.com/');")
    return ctx


def test_visibility_state_defaults_visible():
    ctx = _ctx()
    got = json.loads(ctx.eval("JSON.stringify({state: document.visibilityState, hidden: document.hidden, focus: document.hasFocus()})"))
    assert got["state"] == "visible"
    assert got["hidden"] is False
    assert got["focus"] is True
    # The types page JS probes: a string state, a function hasFocus.
    assert ctx.eval("typeof document.visibilityState") == "string"
    assert ctx.eval("typeof document.hasFocus") == "function"


def test_visibility_toggle_dispatches_real_event():
    ctx = _ctx()
    ctx.eval("""
        var __seen = [];
        document.addEventListener('visibilitychange', function () {
            __seen.push({ state: document.visibilityState, hidden: document.hidden });
        });
        __setVisibility('hidden');
        __setVisibility('hidden');   // same-state: no-op, no duplicate event
        __setVisibility('visible');
        __setVisibility('bogus');    // unknown value: coerced to visible
    """)
    seen = json.loads(ctx.eval("JSON.stringify(__seen)"))
    assert seen == [
        {"state": "hidden", "hidden": True},
        {"state": "visible", "hidden": False},
    ], f"exact visibility transitions expected, got: {seen}"


def test_page_js_reads_visibility():
    """A page script pattern (bot-VM style) reads coherent values."""
    ctx = _ctx()
    out = ctx.eval("""
        (function () {
            if (document.visibilityState !== 'visible') return 'parked-hidden';
            if (document.hidden) return 'parked-hidden-flag';
            if (!document.hasFocus()) return 'parked-unfocused';
            return 'runs';
        })()
    """)
    assert out == "runs", "a visible focused document must pass the VM-style gate"
