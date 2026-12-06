"""Phase 0 regression (topic 06, Persona Slice 0 — the store-free rows).

Slice 0 fixes the persona-coherence zero-support axes that need NO persona
store — each was a value a real Chrome-124 population cannot exhibit:

1. ``chrome.loadTimes``/``csi`` — removed from real Chrome long before 124;
   their presence alone dated the client (and they fabricated timing data
   next to the engine's honest resource-timing paths).
2. ``navigator.permissions.query`` granted EVERYTHING — a spec violation
   (unknown names must TypeError) and a probe-able lie (geolocation
   'granted' while navigator.geolocation denies every request).
3. ``navigator.userAgentData`` ABSENT under a Chrome/124 UA — spec-impossible
   (every Chrome >= 101 ships it).
4. The fallback UA claimed Chrome/128 while the transport claims Chrome/124
   — an internal mismatch a coherence probe reads in one line.
5. ``canvas.toBlob(cb)`` passed ``null`` — a cheap probe tell (real Chrome
   passes a Blob).
6. Unrequested high-entropy client hints (arch/bitness/model/
   platform-version/full-version-list) — spec-impossible; real Chrome sends
   only the low-entropy trio unrequested (the rest require Accept-CH).
7. The engine-claim fixes: /health and read.py's fallback claimed "quickjs"
   — a false engine claim on live endpoints (the engine is doshgentv8).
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


def _pump(ctx: Context, rounds: int = 100) -> None:
    for _ in range(rounds):
        try:
            if not ctx.execute_pending_job():
                break
        except Exception:
            break


def test_loadtimes_and_csi_absent():
    ctx = _ctx()
    got = json.loads(ctx.eval("""
        JSON.stringify({
            loadTimes: typeof window.chrome.loadTimes,
            csi: typeof window.chrome.csi,
            app: typeof window.chrome.app,
            runtime: typeof window.chrome.runtime
        })
    """))
    assert got["loadTimes"] == "undefined", "loadTimes was removed from real Chrome before the 124 persona"
    assert got["csi"] == "undefined", "csi was removed from real Chrome before the 124 persona"
    assert got["app"] == "object"
    assert got["runtime"] == "object"


def test_permissions_honest_registry():
    ctx = _ctx()
    ctx.eval("""
        var __p0 = {};
        navigator.permissions.query({ name: "geolocation" }).then(function (r) {
            __p0.geo = r.state;
            return navigator.permissions.query({ name: "clipboard-write" });
        }).then(function (r) {
            __p0.clip = r.state;
            return navigator.permissions.query({ name: "bogus-permission" });
        }).then(function () {
            __p0.bogus = "resolved";
        }).catch(function (e) {
            __p0.bogus = String(e);
        });
    """)
    _pump(ctx)
    got = json.loads(ctx.eval("JSON.stringify(__p0)"))
    assert got["geo"] == "denied", "geolocation is honestly denied (the engine denies every request)"
    assert got["clip"] == "granted", "clipboard-write is honestly granted (writeText resolves)"
    assert "TypeError" in got["bogus"], f"unknown permission names must TypeError per the spec, got: {got['bogus']}"


def test_user_agent_data_present():
    """A Chrome/124 UA without userAgentData is a zero-support axis — every
    real Chrome >= 101 ships it."""
    ctx = _ctx()
    got = json.loads(ctx.eval("""
        JSON.stringify({
            present: !!navigator.userAgentData,
            mobile: navigator.userAgentData && navigator.userAgentData.mobile,
            platform: navigator.userAgentData && navigator.userAgentData.platform,
            brands: navigator.userAgentData && navigator.userAgentData.brands.length,
            hasGetHighEntropy: typeof (navigator.userAgentData && navigator.userAgentData.getHighEntropyValues)
        })
    """))
    assert got["present"] is True
    assert got["mobile"] is False
    assert got["platform"] == "macOS"
    assert got["brands"] == 3, "the brand list has Chromium, Not;A=Brand, and Google Chrome"
    assert got["hasGetHighEntropy"] == "function"


def test_user_agent_data_high_entropy_opt_in():
    ctx = _ctx()
    ctx.eval("""
        var __p0 = {};
        navigator.userAgentData.getHighEntropyValues(["platformVersion", "bogusHint"]).then(function (v) {
            __p0.platformVersion = v.platformVersion;
            __p0.bogus = v.bogusHint;
            __p0.keys = Object.keys(v);
        });
    """)
    _pump(ctx)
    got = json.loads(ctx.eval("JSON.stringify(__p0)"))
    assert got["platformVersion"] == "14.0.0"
    assert "bogus" not in got["keys"], "unknown hints are omitted, never fabricated"
    assert set(got["keys"]) == {"platformVersion"}


def test_fallback_ua_matches_transport_persona():
    """The no-seam fallback UA must claim the same Chrome major as the
    transport (146) — the old /128 fallback was a one-line coherence probe; bumped to 146 with
    the Topic 01 persona-146 change-unit.
    No __WR_UA is injected in this context, so navigator.userAgent takes
    the hardcoded fallback."""
    ctx = _ctx()
    got = json.loads(ctx.eval("""
        JSON.stringify({
            ua: navigator.userAgent,
            uaDataMajor: (navigator.userAgentData.brands[0].version),
            major: (navigator.userAgent.match(/Chrome\\/(\\d+)/) || [])[1]
        })
    """))
    assert got["major"] == "146", f"the fallback UA must be Chrome/146 (the transport persona), got: {got['ua']}"
    assert got["uaDataMajor"] == "146", "userAgentData's brand version must match the UA major"


def test_toblob_passes_real_blob():
    ctx = _ctx()
    ctx.eval("""
        var __p0 = {};
        var c = document.createElement("canvas");
        c.width = 8; c.height = 8;
        var g = c.getContext("2d");
        g.fillStyle = "#ff0000";
        g.fillRect(0, 0, 8, 8);
        c.toBlob(function (blob) {
            __p0.isNull = blob === null;
            __p0.isBlob = blob instanceof Blob;
            __p0.type = blob && blob.type;
            __p0.size = blob && blob.size;
        });
    """)
    _pump(ctx)
    got = json.loads(ctx.eval("JSON.stringify(__p0)"))
    assert got["isNull"] is False, "toBlob must pass a Blob, not null (the cheap probe tell)"
    assert got["isBlob"] is True
    assert got["type"] == "image/png"
    assert got["size"] > 0


def test_engine_claims_honest():
    """/health and read.py's fallback must claim the real engine."""
    import inspect

    import webresearch.server as server
    import webresearch.shell  # noqa: F401 — import path check
    src = inspect.getsource(server)
    assert '"engine": "doshgentv8"' in src, "/health must claim doshgentv8"
    assert '"engine": "quickjs"' not in src, "the false quickjs claim must be gone from /health"
