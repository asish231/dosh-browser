"""Phase 0 regression (topic 05, the CryptoKey codec fix).

The W5 structuredClone codec dropped non-enumerable own data properties
(the for-in encode pass never sees them), and ``CryptoKey._raw`` is exactly
such a property — so EVERY ``crypto.subtle`` method that validates
``key._raw`` (sign/verify/exportKey/deriveBits/deriveKey...) threw
``TypeError: Invalid CryptoKey`` on a cloned key. The same codec carries the
``postMessage`` envelope, so Turnstile-class widget flows that clone or post
keys were dead on arrival.

The fix: the codec captures non-enumerable own DATA properties at encode
into a side channel and re-attaches them non-enumerably at decode, so the
clone's page-visible shape matches the original and the internal slots
survive.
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


def test_cloned_cryptokeey_keeps_internal_slots():
    """structuredClone(CryptoKey) must preserve _raw so crypto.subtle
    accepts the clone (before the fix this threw on every cloned key)."""
    ctx = _ctx()
    ctx.eval("""
        var __p0 = {};
        var enc = new TextEncoder();
        crypto.subtle.importKey(
            "raw", enc.encode("phase0-key-material-0123456789ab"),
            { name: "HMAC", hash: "SHA-256" }, false, ["sign", "verify"]
        ).then(function (key) {
            __p0.isKey = key instanceof CryptoKey;
            var clone = structuredClone(key);
            __p0.cloneIsKey = clone instanceof CryptoKey;
            __p0.type = clone.type;
            __p0.algo = clone.algorithm && clone.algorithm.name;
            __p0.extractable = clone.extractable;
            __p0.usages = clone.usages;
            /* AC3 vault: a NON-EXTRACTABLE key keeps its material in the
               closure-private vault — the object carries _vaultId, never
               _raw. The clone must preserve the internal slot (whichever
               lane the key uses) and stay non-enumerable. */
            var dRaw = Object.getOwnPropertyDescriptor(clone, "_raw");
            var dV = Object.getOwnPropertyDescriptor(clone, "_vaultId");
            __p0.rawPresent = !!(dRaw || dV);
            __p0.rawEnumerable = dRaw ? dRaw.enumerable : (dV ? dV.enumerable : null);
            __p0.rawAbsentFromKeys = Object.keys(clone).indexOf("_raw") === -1
                && Object.keys(clone).indexOf("_vaultId") === -1;
            // The make-or-break: a subtle method that resolves the material.
            return crypto.subtle.sign("HMAC", clone, enc.encode("payload"));
        }).then(function (sig) {
            __p0.sigLen = sig && sig.byteLength;
        }).catch(function (e) {
            __p0.signError = String(e);
        });
    """)
    _pump(ctx)
    got = json.loads(ctx.eval("JSON.stringify(__p0)"))
    assert got.get("cloneIsKey") is True, "the clone must be a CryptoKey instance"
    assert got["type"] == "secret"
    assert got["algo"] == "HMAC"
    assert got["extractable"] is False
    assert got["usages"] == ["sign", "verify"]
    assert got.get("rawPresent") is True, "the internal slot (_raw or _vaultId) must survive the clone"
    assert got.get("rawEnumerable") is False, "the internal slot must stay non-enumerable on the clone"
    assert got.get("rawAbsentFromKeys") is True, "the page-visible shape must not grow _raw"
    assert got.get("sigLen"), f"crypto.subtle.sign must accept the clone, got: {got.get('signError')}"


def test_clone_signs_identically_to_the_original():
    """The clone and the original must verify each other's signatures (the
    internal slot survived byte-for-byte, not as a stub)."""
    ctx = _ctx()
    ctx.eval("""
        var __p0 = {};
        var enc = new TextEncoder();
        crypto.subtle.importKey(
            "raw", enc.encode("phase0-same-key-material-456789"),
            { name: "HMAC", hash: "SHA-256" }, false, ["sign", "verify"]
        ).then(function (orig) {
            var clone = structuredClone(orig);
            return crypto.subtle.sign("HMAC", orig, enc.encode("same-msg")).then(function (sig) {
                __p0.origSigLen = sig.byteLength;
                // A clone signing the same message must produce a signature
                // the ORIGINAL's verify accepts (and vice versa).
                return crypto.subtle.verify("HMAC", orig, sig, enc.encode("same-msg"));
            }).then(function (verifiedByOrig) {
                __p0.verifiedByOrig = verifiedByOrig;
                return crypto.subtle.sign("HMAC", clone, enc.encode("same-msg"));
            }).then(function (cloneSig) {
                return crypto.subtle.verify("HMAC", orig, cloneSig, enc.encode("same-msg"));
            }).then(function (cloneVerified) {
                __p0.cloneSigVerified = cloneVerified;
            });
        }).catch(function (e) { __p0.err = String(e); });
    """)
    _pump(ctx)
    got = json.loads(ctx.eval("JSON.stringify(__p0)"))
    assert got.get("err") is None, f"unexpected error: {got.get('err')}"
    assert got.get("verifiedByOrig") is True
    assert got.get("cloneSigVerified") is True, "the clone's signature must verify against the original key"
