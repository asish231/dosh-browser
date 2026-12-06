"""AC3 vault — per-origin, closure-private key material for extractable:false.

The honest residual from the WebCrypto completion: non-extractable keys
kept their material in-realm. Now `extractable:false` keys store their raw
bytes in a closure-private, per-origin vault — the CryptoKey object carries
only an opaque keyId (no `_raw` property at all), ops resolve material at
use time, and a key minted under origin A is refused after the realm
navigates to origin B.
"""

import json

import httpx
import pytest

from webresearch.engine.runtime import _pump_jobs, run_scripts

PAGE = """<html><body><div id="out"></div>
<script>
var enc = new TextEncoder();
var res = {};
function step(name, p) {
    return p.then(function (v) { if (v instanceof ArrayBuffer) { var u = new Uint8Array(v); var s = ""; for (var i = 0; i < u.length; i++) { var h = u[i].toString(16); s += (h.length === 1 ? "0" : "") + h; } res[name] = "hex:" + s; } else { res[name] = v; } return v; })
           .catch(function (e) { res[name] = "ERR:" + String(e); return undefined; });
}
function hexToBytes(h) {
    return Uint8Array.from(String(h).match(/../g).map(function (c) { return parseInt(c, 16); }));
}
var chain = Promise.resolve();
%%JS%%
chain.then(function () {
    document.getElementById("out").textContent = JSON.stringify(res);
});
</script></body></html>"""


async def _run(js: str, url: str = "https://vault.test/") -> dict:
    html = PAGE.replace("%%JS%%", js)
    client = httpx.AsyncClient()
    _, info = await run_scripts(html, url, client, force=True)
    ctx = info["ctx"]
    return json.loads(ctx.eval("document.getElementById('out').textContent"))


@pytest.mark.asyncio
async def test_non_extractable_key_material_is_off_the_object():
    out = await _run("""
chain = crypto.subtle.importKey(
    "raw", enc.encode("secret-hmac-key-material-32-bytes!!"),
    { name: "HMAC", hash: "SHA-256" }, false, ["sign"]
).then(function (k) {
    globalThis.__K = k;
    /* The material must NOT be reachable as a property. */
    res.onObject = (k._raw === undefined) && (k._vaultId !== undefined);
    res.jsonLeak = JSON.stringify(k).indexOf("hmac-key-material") === -1;
    res.forInLeak = (function () { for (var p in k) { if (String(k[p]).indexOf("hmac-key-material") >= 0) return false; } return true; })();
    res.keysLeak = Object.keys(k).join(",").indexOf("raw") === -1;
    /* ...but the key still SIGNS (vault lookup at use time). */
    return crypto.subtle.sign("HMAC", k, enc.encode("payload"));
});
chain = step("sig", chain);
chain = chain.then(function () {
    /* A control: the same material as an EXTRACTABLE key produces the same
       signature — the vault lane is byte-identical, just private. */
    return crypto.subtle.importKey(
        "raw", enc.encode("secret-hmac-key-material-32-bytes!!"),
        { name: "HMAC", hash: "SHA-256" }, true, ["sign"]
    ).then(function (k2) { return crypto.subtle.sign("HMAC", k2, enc.encode("payload")); });
});
chain = step("sigExtractable", chain);
""")
    assert out["onObject"] is True, out
    assert out["jsonLeak"] is True, out
    assert out["forInLeak"] is True, out
    assert out["keysLeak"] is True, out
    assert str(out["sig"]).startswith("hex:")
    assert out["sig"] == out["sigExtractable"], (
        "vault-resident and in-object material must sign identically"
    )


@pytest.mark.asyncio
async def test_non_extractable_export_refused_but_ops_work():
    out = await _run("""
chain = crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, false, ["sign"])
  .then(function (kp) {
      globalThis.__KP = kp;
      return crypto.subtle.sign({ name: "ECDSA", hash: { name: "SHA-256" } }, kp, enc.encode("vault lane"));
  });
chain = step("sig", chain);
chain = chain.then(function () {
    return crypto.subtle.exportKey("jwk", __KP);
});
chain = step("exportAttempt", chain);
chain = chain.then(function () {
    return crypto.subtle.exportKey("spki", __KP);
});
chain = step("spkiAttempt", chain);
""")
    assert str(out["sig"]).startswith("hex:") and not str(out["sig"]).startswith("ERR"), out
    assert "ERR:" in str(out["exportAttempt"]) and "extractable" in str(out["exportAttempt"]), out
    # spki export of a PRIVATE key must also refuse (public-only format).
    assert "ERR:" in str(out["spkiAttempt"]), out


@pytest.mark.asyncio
async def test_per_origin_key_refused_after_cross_origin_load():
    """A vault key minted under origin A must not sign after __load to
    origin B — the per-origin scoping contract."""
    from quickjs import Context
    from webresearch.engine.runtime import MINIDOM_JS, _host_parse_html
    from webresearch.engine.tree import html_to_tree

    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(MINIDOM_JS)
    ctx.eval(
        "__load(%s, 'https://origin-a.test/');" % json.dumps(
            html_to_tree("<html><body></body></html>")
        )
    )
    ctx.eval("""
    globalThis.__done = false; globalThis.__err = "";
    var enc = new TextEncoder();
    crypto.subtle.importKey("raw", enc.encode("origin-a-secret-key-material!"),
        { name: "HMAC", hash: "SHA-256" }, false, ["sign"])
      .then(function (k) {
        globalThis.__K = k;
        return crypto.subtle.sign("HMAC", k, enc.encode("x"));
      })
      .then(function () {
        /* Navigate the SAME realm to origin B. */
        globalThis.__K_ORIGIN_B = globalThis.__K;
        return true;
      })
      .then(function () { globalThis.__done = true; })
      .catch(function (e) { globalThis.__err = String(e); globalThis.__done = true; });
    """ % ())
    _pump_jobs(ctx)
    ctx.eval("__drainTimers()")
    _pump_jobs(ctx)
    assert ctx.eval("globalThis.__done") is True
    # Now cross-origin navigation in the SAME realm:
    ctx.eval(
        "__load(%s, 'https://origin-b.test/');" % json.dumps(
            html_to_tree("<html><body></body></html>")
        )
    )
    ctx.eval("""
    globalThis.__cross = "";
    var enc2 = new TextEncoder();
    crypto.subtle.sign("HMAC", globalThis.__K_ORIGIN_B, enc2.encode("y"))
      .then(function () { globalThis.__cross = "LEAKED"; })
      .catch(function (e) { globalThis.__cross = "REFUSED:" + String(e); });
    """)
    _pump_jobs(ctx)
    ctx.eval("__drainTimers()")
    _pump_jobs(ctx)
    cross = ctx.eval("globalThis.__cross")
    assert str(cross).startswith("REFUSED"), (
        f"an origin-A vault key must be refused on origin B: {cross}"
    )
    assert "origin" in str(cross)
