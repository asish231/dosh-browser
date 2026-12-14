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

import asyncio
import json
import re
from pathlib import Path

import httpx
from quickjs import Context

from webresearch.engine.runtime import MINIDOM_JS, _host_parse_html, run_scripts
from webresearch.engine.tree import html_to_tree
from webresearch.fetch import DEFAULT_UA, browser_client_hints


DDG_CHALLENGE = (Path(__file__).parent / "fixtures" / "ddg_anomaly_challenge.html").read_text(encoding="utf-8")

def _ctx(html: str = "<html><body></body></html>", *, ua: str | None = None, sec_ch_ua: str | None = None) -> Context:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    if ua is not None:
        ctx.eval(f"globalThis.__WR_UA = {json.dumps(ua)};")
    if sec_ch_ua is not None:
        ctx.eval(f"globalThis.__WR_SEC_CH_UA = {json.dumps(sec_ch_ua)};")
    ctx.eval(MINIDOM_JS)
    tree = html_to_tree(html)
    ctx.eval(f"__load({json.dumps(tree)}, 'https://example.com/');")
    return ctx


def _pump(ctx: Context, rounds: int = 100) -> None:
    for _ in range(rounds):
        try:
            if not ctx.execute_pending_job():
                break
        except Exception:
            break


def test_navigator_webdriver_is_inherited_and_unconstructible():
    ctx = _ctx(DDG_CHALLENGE, ua=DEFAULT_UA, sec_ch_ua=browser_client_hints(DEFAULT_UA)["sec-ch-ua"])
    got = json.loads(ctx.eval("""
        (function () {
          var descriptor = typeof Navigator === "function"
            ? Object.getOwnPropertyDescriptor(Navigator.prototype, "webdriver")
            : null;
          var illegal = false;
          if (typeof Navigator === "function") {
            try { new Navigator(); } catch (e) { illegal = e instanceof TypeError && e.message === "Illegal constructor"; }
          }
          var wrongReceiverThrows = function (receiver) {
            try { receiver.webdriver; return false; } catch (e) { return e instanceof TypeError; }
          };
          return JSON.stringify({
            constructor: typeof Navigator,
            tag: Object.prototype.toString.call(navigator),
            instance: typeof Navigator === "function" && navigator instanceof Navigator,
            ownWebdriver: Object.prototype.hasOwnProperty.call(navigator, "webdriver"),
            webdriver: navigator.webdriver,
            readonly: !!descriptor && typeof descriptor.get === "function" && typeof descriptor.set === "undefined",
            getterReturnsFalseOnNavigator: !!descriptor && descriptor.get.call(navigator) === false,
            prototypeGetterRejectsWrongReceiver: typeof Navigator === "function" && wrongReceiverThrows(Navigator.prototype),
            legacyPrototypeGetterRejectsWrongReceiver: wrongReceiverThrows(navigator.__proto__),
            illegalConstructor: illegal,
            extensible: Object.isExtensible(navigator),
            language: navigator.language,
            hasPermissions: typeof navigator.permissions.query === "function",
            challengeTitle: document.querySelector(".anomaly-modal__title").textContent,
            tileCount: document.querySelectorAll(".anomaly-modal__check").length
          });
        })()
    """))
    assert got["constructor"] == "function"
    assert got["tag"] == "[object Navigator]"
    assert got["instance"] is True
    assert got["ownWebdriver"] is False
    assert got["webdriver"] is False
    assert got["readonly"] is True
    assert got["getterReturnsFalseOnNavigator"] is True
    assert got["prototypeGetterRejectsWrongReceiver"] is True
    assert got["legacyPrototypeGetterRejectsWrongReceiver"] is True
    assert got["illegalConstructor"] is True
    assert got["extensible"] is True
    assert got["language"] == "en-US"
    assert got["hasPermissions"] is True
    assert got["challengeTitle"] == "Unfortunately, bots use DuckDuckGo too."
    assert got["tileCount"] == 9


def test_user_agent_data_matches_transport_header_and_full_versions():
    ua = DEFAULT_UA
    sec_ch_ua = browser_client_hints(ua)["sec-ch-ua"]
    ctx = _ctx(DDG_CHALLENGE, ua=ua, sec_ch_ua=sec_ch_ua)
    ctx.eval("""
        globalThis.__p0FullVersionList = null;
        navigator.userAgentData.getHighEntropyValues(["fullVersionList", "uaFullVersion"]).then(function (v) {
          __p0FullVersionList = {brands: v.fullVersionList, uaFullVersion: v.uaFullVersion};
        });
    """)
    _pump(ctx)
    got = json.loads(ctx.eval("JSON.stringify({brands: navigator.userAgentData.brands, high: __p0FullVersionList})"))
    low_expected = [
        {"brand": brand, "version": version}
        for brand, version in re.findall(r'"([^"]+)";\s*v="([^"]+)"', sec_ch_ua)
    ]
    chrome_full = re.search(r"Chrome/([0-9.]+)", ua).group(1)
    full_expected = [
        {
            "brand": item["brand"],
            "version": chrome_full if item["brand"] in {"Chromium", "Google Chrome"}
            else item["version"] + (".0.0.0" if item["version"].isdigit() else ""),
        }
        for item in low_expected
    ]
    assert got["brands"] == low_expected
    assert got["high"]["brands"] == full_expected
    assert got["high"]["uaFullVersion"] == re.search(r"Chrome/([0-9.]+)", ua).group(1)
    assert {item["brand"]: item["version"] for item in got["brands"]}["Not-A.Brand"] == "24"
    assert {item["brand"]: item["version"] for item in got["high"]["brands"]}["Not-A.Brand"] == "24.0.0.0"


def test_user_agent_data_tracks_custom_persona_version():
    ua = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.2.3.4 Safari/537.36"
    sec_ch_ua = browser_client_hints(ua)["sec-ch-ua"]
    ctx = _ctx(DDG_CHALLENGE, ua=ua, sec_ch_ua=sec_ch_ua)
    ctx.eval("""
        globalThis.__p0CustomFull = null;
        navigator.userAgentData.getHighEntropyValues(["fullVersionList", "uaFullVersion"]).then(function (v) {
          __p0CustomFull = {brands: v.fullVersionList, uaFullVersion: v.uaFullVersion};
        });
    """)
    _pump(ctx)
    got = json.loads(ctx.eval("JSON.stringify({brands: navigator.userAgentData.brands, high: __p0CustomFull})"))
    assert got["brands"] == [
        {"brand": "Chromium", "version": "150"},
        {"brand": "Not-A.Brand", "version": "24"},
        {"brand": "Google Chrome", "version": "150"},
    ]
    assert got["high"]["uaFullVersion"] == "150.2.3.4"
    assert got["high"]["brands"] == [
        {"brand": "Chromium", "version": "150.2.3.4"},
        {"brand": "Not-A.Brand", "version": "24.0.0.0"},
        {"brand": "Google Chrome", "version": "150.2.3.4"},
    ]


def test_malformed_client_hints_use_persona_fallback():
    ctx = _ctx(DDG_CHALLENGE, ua=DEFAULT_UA, sec_ch_ua="not a structured client-hint list")
    got = json.loads(ctx.eval("JSON.stringify(navigator.userAgentData.brands)"))
    assert got == [
        {"brand": "Chromium", "version": "146"},
        {"brand": "Not-A.Brand", "version": "24"},
        {"brand": "Google Chrome", "version": "146"},
    ]


def test_document_scripts_is_a_live_html_collection():
    ctx = _ctx(
        '<html><head><script id="head-script"></script></head>'
        '<body><script name="body-script"></script></body></html>'
    )
    got = json.loads(ctx.eval("""
        (function () {
          var scripts = document.scripts;
          var sameObject = scripts === document.scripts;
          var initialLength = scripts.length;
          var first = scripts.item(0);
          var firstItemMatchesIndex = first === scripts[0];
          var appended = document.createElement("script");
          appended.id = "appended-script";
          document.body.appendChild(appended);
          var liveLength = scripts.length;
          var last = scripts[2];
          var named = scripts.namedItem("body-script");
          var namedProperty = scripts["head-script"];
          var namedPropertyEnumerable = Object.getOwnPropertyDescriptor(scripts, "head-script").enumerable;
          var enumerableKeys = Object.keys(scripts).join(",");
          document.head.removeChild(first);
          return JSON.stringify({
            constructor: typeof HTMLCollection,
            instance: scripts instanceof HTMLCollection,
            tag: Object.prototype.toString.call(scripts),
            sameObject: sameObject,
            initialLength: initialLength,
            liveLength: liveLength,
            firstItemMatchesIndex: firstItemMatchesIndex,
            lastId: last && last.id,
            namedId: named && named.getAttribute("name"),
            namedPropertyId: namedProperty && namedProperty.id,
            namedPropertyEnumerable: namedPropertyEnumerable,
            enumerableKeys: enumerableKeys,
            afterRemovalLength: scripts.length,
            afterRemovalFirstName: scripts[0] && scripts[0].getAttribute("name"),
            missingItem: scripts.item(99),
            iterable: typeof scripts[Symbol.iterator],
            illegalConstructor: (function () {
              try { new HTMLCollection(); } catch (e) { return e instanceof TypeError && e.message === "Illegal constructor"; }
              return false;
            })()
          });
        })()
    """))
    assert got["constructor"] == "function"
    assert got["instance"] is True
    assert got["tag"] == "[object HTMLCollection]"
    assert got["sameObject"] is True
    assert got["initialLength"] == 2
    assert got["firstItemMatchesIndex"] is True
    assert got["liveLength"] == 3
    assert got["lastId"] == "appended-script"
    assert got["namedId"] == "body-script"
    assert got["namedPropertyId"] == "head-script"
    assert got["namedPropertyEnumerable"] is False
    assert got["enumerableKeys"] == "0,1,2"
    assert got["afterRemovalLength"] == 2
    assert got["afterRemovalFirstName"] == "body-script"
    assert got["missingItem"] is None
    assert got["iterable"] == "undefined"
    assert got["illegalConstructor"] is True


def test_run_scripts_bootstraps_navigator_from_transport_headers():
    # Use a non-fallback persona so this catches a regression that moves the
    # host injection back to after MINIDOM_JS has already initialized.
    ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.2.3.4 Safari/537.36"
    sec_ch_ua = browser_client_hints(ua)["sec-ch-ua"]

    async def run():
        async with httpx.AsyncClient(headers={"User-Agent": ua, "sec-ch-ua": sec_ch_ua}) as client:
            return await run_scripts(
                DDG_CHALLENGE,
                "https://duckduckgo.com/html/",
                client,
                force=True,
            )

    _html, info = asyncio.run(run())
    got = json.loads(info["ctx"].eval("""
        JSON.stringify({
          ua: navigator.userAgent,
          secChUa: globalThis.__WR_SEC_CH_UA,
          brands: navigator.userAgentData.brands,
          ownWebdriver: Object.prototype.hasOwnProperty.call(navigator, "webdriver"),
          webdriver: navigator.webdriver,
          prototypeGetterRejectsWrongReceiver: (function () {
            try { Navigator.prototype.webdriver; } catch (e) { return e instanceof TypeError; }
            return false;
          })()
        })
    """))
    expected = [
        {"brand": brand, "version": version}
        for brand, version in re.findall(r'"([^"]+)";\s*v="([^"]+)"', sec_ch_ua)
    ]
    assert got["ua"] == ua
    assert got["secChUa"] == sec_ch_ua
    assert got["brands"] == expected
    assert got["ownWebdriver"] is False
    assert got["webdriver"] is False
    assert got["prototypeGetterRejectsWrongReceiver"] is True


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
