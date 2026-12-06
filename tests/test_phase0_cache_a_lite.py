"""Phase 0 regression (topic 02, Cache A-lite: the :3242 pollution vector).

The keyframes registration walk read ``kf.__rules`` — a property no writer
ever set — so it (a) always missed and re-collected the document's style
rules PER NODE (the measured 2.9-3.4s of the 4.1-4.6s cold layout), and
(b) resolved through ``Object.prototype``, so a page could poison
``Object.prototype.__rules`` and inject a fake rule list into the trusted
layout pass: layout collapsed (2472->847ms) and the surrounding
``catch(e){}`` silently killed animation registration.

The fix collects the author rules ONCE into a closure-local variable
before the walk: nothing on any prototype chain is consulted, and the
per-node re-collection is gone.
"""

import json
import time

from quickjs import Context

from webresearch.engine.runtime import MINIDOM_JS, _host_parse_html
from webresearch.engine.tree import html_to_tree


HTML = """<html><head><style>
  @keyframes fade { from { opacity: 0; } to { opacity: 1; } }
  .fade { animation: fade 2s linear forwards; }
</style></head><body>
  <div class="fade" id="one">alpha</div>
  <div>plain</div>
  <div class="fade" id="two">beta</div>
</body></html>"""


def _ctx() -> Context:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(MINIDOM_JS)
    tree = html_to_tree(HTML)
    ctx.eval(f"__load({json.dumps(tree)}, 'https://example.com/');")
    return ctx


def test_animation_registers_under_prototype_poison():
    """Poisoning Object.prototype.__rules must NOT affect layout or
    animation registration — the read is gone; a closure-local cache
    replaced it."""
    ctx = _ctx()
    got = json.loads(ctx.eval("""
        (function() {
            // The exact poison the research demonstrated live.
            Object.prototype.__rules = "POISONED";
            var one = document.getElementById("one");
            var two = document.getElementById("two");
            // Force a fresh layout pass AFTER the poison.
            one.getBoundingClientRect();
            var regd = {
                oneAnim: !!(one.__animProps || one.__animSpec),
                twoAnim: !!(two.__animProps || two.__animSpec),
                active: (document.__activeAnimations || []).length,
                oneText: one.textContent,
                twoText: two.textContent,
                oneW: one.getBoundingClientRect().width,
            };
            delete Object.prototype.__rules;
            return JSON.stringify(regd);
        })()
    """))
    assert got["oneAnim"], "animation registration must survive Object.prototype.__rules poisoning"
    assert got["twoAnim"], "every animated element must register, not just the first"
    assert got["active"] >= 2, f"expected >=2 active animations, got {got['active']}"
    assert got["oneText"] == "alpha" and got["twoText"] == "beta"
    assert got["oneW"] > 0, "layout must still produce real boxes under poison"


def test_layout_time_not_quadratic_per_node():
    """The per-node style re-collection is gone: a page with keyframes and
    many nodes must lay out in linear-ish time, not the seconds-scale the
    per-node re-parse cost. Assert a generous bound — the point is the
    class change, not a precise number."""
    many = "<html><head><style>@keyframes f { from { opacity: 0; } to { opacity: 1; } } .a { animation: f 1s; }</style></head><body>"
    for i in range(400):
        many += f'<div class="a">n{i}</div><div>plain{i}</div>'
    many += "</body></html>"

    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    ctx.eval(MINIDOM_JS)
    tree = html_to_tree(many)
    t0 = time.perf_counter()
    ctx.eval(f"__load({json.dumps(tree)}, 'https://example.com/');")
    # __load runs scripts; force the layout pass explicitly:
    ctx.eval("document.documentElement.getBoundingClientRect();")
    elapsed = time.perf_counter() - t0
    # Before the fix this class of page took multiple seconds (the research
    # measured 2.9-3.4s of the walk on the 665-rule fixture; the per-node
    # re-collection scales with nodes x rules). With the once-per-walk cache
    # 400 nodes must stay well under a second even on a cold interpreter.
    assert elapsed < 1.0, f"layout of 800 nodes took {elapsed:.2f}s — the per-node re-collection may be back"
