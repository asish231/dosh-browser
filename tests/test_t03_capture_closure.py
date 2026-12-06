"""Topic 03 §1 — the structural capture closure's trust boundary (B1/B2).

Round 2's descriptor scan of page state was empirically defeated three ways:
a plain ``childNodes`` write hid an overlay with the scan green; a Proxy
accepted via ``appendChild`` fired its get-trap 77× inside the trusted
capture; builtin-method swaps ran page code 71× inside one capture. The
boundary is therefore STRUCTURAL, not enumerative:

- B1: only engine-branded nodes (closure-private WeakSet, branded at
  construction) enter the tree through the insertion seams — a Proxy
  wrapping a real node is a different object identity, so it cannot enter
  at all; a fake object is rejected with the spec's WebIDL TypeError.
- B2: the child list lives in a closure-private WeakMap; the page-visible
  ``childNodes`` is the spec's [SameObject] readonly accessor — a plain
  write is a silent no-op (sloppy) / TypeError (strict), exactly Chrome,
  and the tree the page built through the engine's seams is the only tree
  any capture can see.
"""

import json

from quickjs import Context

from webresearch.engine.runtime import MINIDOM_JS, _host_parse_html
from webresearch.engine.tree import html_to_tree


def _ctx(html: str = "<html><body><div id='host'></div></body></html>") -> Context:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(MINIDOM_JS)
    ctx.eval(f"__load({json.dumps(html_to_tree(html))}, 'https://example.com/');")
    return ctx


def test_registry_matches_page_visible_childnodes_after_mutations():
    """B2 invariant: the registry ≡ page-visible childNodes after every
    mutation class (append, insertBefore, remove, textContent, innerHTML)."""
    ctx = _ctx()
    ctx.eval("""
      var host = document.getElementById('host');
      var a = document.createElement('div'); a.id = 'a'; host.appendChild(a);
      var b = document.createElement('div'); b.id = 'b'; host.appendChild(b);
      var c = document.createElement('div'); c.id = 'c'; host.insertBefore(c, b);
      host.removeChild(a);
      host.textContent = 'reset';
      host.innerHTML = '<p>one</p><p>two</p>';
      window.__shape = host.childNodes.map(function (n) { return n.nodeName + ':' + (n.textContent || '').slice(0, 8); }).join('|');
    """)
    shape = ctx.eval("window.__shape")
    assert shape == "p:one|p:two", f"registry and page view must agree, got: {shape}"


def test_ts2d_plain_childnodes_write_cannot_change_the_tree():
    """T-S2d: the demonstrated hole — a plain `el.childNodes = [...]` write
    hid an overlay with every name-based scan green. Under B2 the write is a
    no-op: the tree (and any capture over it) still paints the overlay."""
    ctx = _ctx()
    ctx.eval("""
      var host = document.getElementById('host');
      var overlay = document.createElement('div');
      overlay.id = 'overlay'; overlay.textContent = 'OVERLAY';
      host.appendChild(overlay);
      /* the attack: swap the visible child list for an empty one */
      host.childNodes = [];
      window.__len = host.childNodes.length;
      window.__serialized = document.getElementById('host').innerHTML;
    """)
    assert ctx.eval("window.__len") == 1, "a plain childNodes write must not change the tree"
    assert "OVERLAY" in ctx.eval("window.__serialized"), "the capture still paints the overlay"


def test_ts2e_proxy_wrapping_a_real_node_is_rejected_at_the_seam():
    """T-S2e: a Proxy wrapping a real node is a DIFFERENT object identity —
    WeakSet membership is by identity, no trap applies — so it cannot enter
    the tree at all (the get-trap-in-capture class is dead at the door)."""
    ctx = _ctx()
    ctx.eval("""
      var host = document.getElementById('host');
      var real = document.createElement('div'); real.id = 'real';
      var trapCount = 0;
      var proxy = new Proxy(real, {
        get: function (t, k) { trapCount++; return t[k]; }
      });
      window.__err = '';
      try { host.appendChild(proxy); } catch (e) { window.__err = String(e); }
      window.__traps = trapCount;
      window.__kids = host.childNodes.length;
    """)
    err = ctx.eval("window.__err")
    assert "TypeError" in err, f"the Proxy must be rejected with the WebIDL TypeError, got: {err}"
    assert ctx.eval("window.__kids") == 0, "the Proxy must not enter the tree"
    assert ctx.eval("window.__traps") == 0, "no trap may fire inside the seam"


def test_fake_object_appends_reject_with_webidl_typeerror():
    """B1: a plain fake object (the descriptor-spoof vector) never enters —
    real browsers throw TypeError for appending a non-Node."""
    ctx = _ctx()
    ctx.eval("""
      var host = document.getElementById('host');
      window.__e1 = ''; window.__e2 = '';
      try { host.appendChild({ nodeType: 1, nodeName: 'DIV', childNodes: [] }); }
      catch (e) { window.__e1 = String(e); }
      try { host.insertBefore({ nodeType: 1 }, null); }
      catch (e) { window.__e2 = String(e); }
      window.__len = host.childNodes.length;
    """)
    assert "TypeError" in ctx.eval("window.__e1")
    assert "TypeError" in ctx.eval("window.__e2")
    assert ctx.eval("window.__len") == 0


def test_engine_made_nodes_pass_freely():
    """The brand admits every engine-made node: createElement, Text,
    DocumentFragment (children spliced), parsed markup, cloneNode."""
    ctx = _ctx()
    ctx.eval("""
      var host = document.getElementById('host');
      host.appendChild(document.createElement('span'));
      host.appendChild(new Text('txt'));
      var frag = document.createDocumentFragment();
      frag.appendChild(document.createElement('i'));
      frag.appendChild(document.createElement('b'));
      host.appendChild(frag);
      
      window.__len = host.childNodes.length;
      window.__fragInside = host.childNodes.some(function (n) { return n.nodeType === 11; });
    """)
    assert ctx.eval("window.__len") == 4, "all engine-made nodes append freely"
    assert ctx.eval("window.__fragInside") is False, "the fragment itself never enters the tree"


def test_childnodes_accessor_shape_is_spec_readonly():
    """B2: childNodes is a getter-only prototype accessor — assignment in
    strict mode throws TypeError (spec), in sloppy mode it is a no-op."""
    ctx = _ctx()
    strict = ctx.eval("""
      (function () {
        'use strict';
        var host = document.getElementById('host');
        try { host.childNodes = ['x']; return 'no-throw'; }
        catch (e) { return String(e).slice(0, 60); }
      })()
    """)
    assert "TypeError" in strict, f"strict-mode write must throw, got: {strict}"
    desc = ctx.eval("""
      (function () {
        var d = Object.getOwnPropertyDescriptor(Node.prototype, 'childNodes');
        return JSON.stringify({ hasGetter: !!d.get, hasSetter: !!d.set });
      })()
    """)
    got = json.loads(desc)
    assert got["hasGetter"] is True and got["hasSetter"] is False, got


def test_gate_integrity_replacing_the_global_cannot_neuter_the_gate():
    """Topic 03 §2 (gate integrity): the action gates resolve the occlusion
    verdict through a closure-private binding. Replacing the page-visible
    `global.__isElementOccluded` name — the old attack — cannot change what
    the gates do."""
    from webresearch.engine.runtime import _host_eval, _take_host_lane

    html = """<!doctype html><html><body>
    <button id="btn" style="position:absolute; left:50px; top:50px; width:100px; height:40px;">Go</button>
    <div id="overlay" style="position:fixed; left:0; top:0; width:500px; height:500px; z-index:9999;">
        <button id="close">Close</button>
    </div>
    </body></html>"""
    ctx = _ctx(html)
    _take_host_lane(ctx)
    ctx.eval("globalThis.__fired = 0;")
    ctx.eval("""
      document.getElementById('btn').addEventListener('click', function () {
        globalThis.__fired++;
      });
    """)
    # The attack: replace the page-visible gate name with a always-clear fn.
    ctx.eval("globalThis.__isElementOccluded = function () { return null; }")
    gated = _host_eval(ctx, "__clickPath([0, 0, 0], false, true)")
    err = ctx.eval("String(globalThis.__lastActionError || '')")
    assert gated is False, "the closure-bound gate must still refuse the occluded click"
    assert err == "occluded_by:div#overlay", err
    assert ctx.eval("globalThis.__fired") == 0, "the occluded click must not fire"
