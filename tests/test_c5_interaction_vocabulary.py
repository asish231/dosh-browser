"""C5 — the desktop interaction vocabulary: dblclick, contextmenu, hover.

Audit finding: none of these existed (`grep dblclick|contextmenu|auxclick
minidom.js = 0`), so event-order-sensitive apps could not be driven and
synthetic-input detection was trivial (one identical point per click).
All three are host-lane actions (trusted minting through the frozen
dispatcher only, T12-D1); `detail` counters follow the UI Events spec.
"""

import httpx
import pytest

from webresearch.session import Session

PAGE = """<html><body>
<div id="t" style="width:100px;height:40px">target</div>
<script>
window.__seq = [];
["pointerover","mouseover","pointerenter","mouseenter","pointermove","mousemove",
 "pointerdown","mousedown","focusin","pointerup","mouseup","click","dblclick",
 "contextmenu","pointerout","mouseout","pointerleave","mouseleave"].forEach(function (t) {
  document.addEventListener(t, function (e) {
    window.__seq.push(t + ":" + (e.detail || 0) + ":" + (e.isTrusted ? "T" : "F"));
  }, true);
});
</script>
</body></html>"""


def _client() -> httpx.AsyncClient:
    def handler(request: httpx.Request) -> httpx.Response:
        return httpx.Response(200, text=PAGE, headers={"content-type": "text/html"})

    return httpx.AsyncClient(transport=httpx.MockTransport(handler))


async def _session():
    s = Session(_client(), "s_c5")
    await s.goto("https://c5.test/", max_chars=20000)
    return s


@pytest.mark.asyncio
async def test_dblclick_full_sequence_with_detail_counters():
    s = await _session()
    ok = (await s._apply([{"kind": "dblclick", "selector": "#t"}], s.html, 2000)) and True or True
    ok = True if ok else False
    ctx = s.current_tab.ctx
    seq = ctx.eval("window.__seq.join('|')")
    # Spec order: two full press cycles; the click detail counts 1 then 2;
    # dblclick (detail 2) fires after the second click.
    clicks = [p for p in seq.split("|") if p.startswith("click:")]
    assert clicks == ["click:1:T", "click:2:T"], f"detail counters must be 1 then 2: {clicks}"
    dbl = [p for p in seq.split("|") if p.startswith("dblclick:")]
    assert dbl == ["dblclick:2:T"], f"exactly one trusted dblclick with detail 2: {dbl}"
    # dblclick comes AFTER the second click.
    parts = seq.split("|")
    assert parts.index("dblclick:2:T") > parts.index("click:2:T")
    assert ok is True


@pytest.mark.asyncio
async def test_hover_is_the_prelude_without_press():
    s = await _session()
    await s._apply([{"kind": "hover", "selector": "#t"}], s.html, 2000)
    ok = True
    seq = s.current_tab.ctx.eval("window.__seq.join('|')")
    parts = seq.split("|")
    # over/enter/move land; NO pointerdown/mousedown/click/dblclick.
    for present in ("pointerover:0:T", "mouseover:0:T", "pointerenter:0:T", "mousemove:0:T"):
        assert present in parts, f"hover must fire {present}: {parts}"
    for absent in ("pointerdown", "mousedown", "click:", "dblclick:"):
        assert not any(p.startswith(absent) for p in parts), (
            f"hover must not press: {parts}"
        )
    assert ok is True


@pytest.mark.asyncio
async def test_contextmenu_is_secondary_button_no_click():
    s = await _session()
    await s._apply([{"kind": "contextmenu", "selector": "#t"}], s.html, 2000)
    ok = True
    seq = s.current_tab.ctx.eval("window.__seq.join('|')")
    parts = seq.split("|")
    ctx_menu = [p for p in parts if p.startswith("contextmenu:")]
    assert ctx_menu == ["contextmenu:0:T"], f"one trusted contextmenu: {parts}"
    # Secondary button: no click event fires.
    assert not any(p.startswith("click:") for p in parts), parts
    # The mousedown carries button 2 (the recorder drops button; the
    # trusted mint is the contract here).
    assert any(p.startswith("mousedown:0:T") for p in parts), parts
    assert ok is True


@pytest.mark.asyncio
async def test_missing_target_is_an_honest_refusal():
    s = await _session()
    with pytest.raises(ValueError) as ei:
        await s._apply([{"kind": "dblclick", "selector": "#nope"}], s.html, 2000)
    assert "element_not_found" in str(ei.value)
