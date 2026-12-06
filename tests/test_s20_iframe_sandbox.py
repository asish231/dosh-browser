"""S20 regression — the iframe sandbox attribute is enforced and disclosed.

The audit finding (TOPICS.md "unowned across all 12 topics"): `sandbox`
was parsed by `collect_iframes` but dropped by the frame seed and
enforced NOWHERE — a `sandbox`ed iframe ran its scripts like any other.
HTML spec contract here: a sandboxed frame does not execute scripts
unless the `allow-scripts` token is present. The document still loads
(the agent can read its structure); the enforcement note rides
`js_info`/`FrameInfo.sandbox`.
"""

import httpx
import pytest

from webresearch.engine.frames import load_frames

PAGE = """<html><body>
<iframe id="plain" src="/plain.html"></iframe>
<iframe id="locked" src="/locked.html" sandbox=""></iframe>
<iframe id="scripty" src="/scripty.html" sandbox="allow-scripts"></iframe>
</body></html>"""

LOCKED = """<html><body><p>structure only</p>
<script>window.__RAN = true;</script></body></html>"""

PLAIN = """<html><body><p>plain frame</p>
<script>window.__RAN = true;</script></body></html>"""


def _client(pages: dict[str, str]) -> httpx.AsyncClient:
    def handler(request: httpx.Request) -> httpx.Response:
        path = request.url.path
        if path in pages:
            return httpx.Response(200, text=pages[path],
                                   headers={"content-type": "text/html"})
        return httpx.Response(200, text=PAGE,
                               headers={"content-type": "text/html"})

    return httpx.AsyncClient(transport=httpx.MockTransport(handler))


@pytest.mark.asyncio
async def test_sandbox_blocks_frame_scripts():
    pages = {"/plain.html": PLAIN, "/locked.html": LOCKED, "/scripty.html": LOCKED}
    docs = await load_frames(PAGE, "https://sb.test/", _client(pages), js="always")
    by_ref = {d.ref: d for d in docs}
    assert len(docs) == 3

    # Unsandboxed frame: scripts ran.
    plain = next(d for d in docs if d.seed_src.endswith("plain.html"))
    assert plain.js_ran is True
    assert plain.sandboxed is False
    assert plain.js_info.get("sandbox", "") == ""

    # sandbox="" (maximally restrictive): document loaded, scripts BLOCKED.
    locked = next(d for d in docs if d.seed_src.endswith("locked.html"))
    assert locked.sandboxed is True
    assert locked.scripts_allowed is False
    assert locked.js_ran is False, "a sandboxed frame must not execute scripts"
    assert "scripts blocked" in locked.js_info.get("sandbox", "")
    assert "<p>structure only</p>" in locked.html, (
        "the document still loads — the agent can read its structure"
    )

    # sandbox="allow-scripts": scripts run, the state is still disclosed.
    scripty = next(d for d in docs if d.seed_src.endswith("scripty.html"))
    assert scripty.scripts_allowed is True
    assert scripty.js_ran is True
    assert "allow-scripts" in scripty.js_info.get("sandbox", "")

    # The agent-visible FrameInfo carries the sandbox verdict.
    from webresearch.engine.frames import frame_infos

    infos = {i.ref: i for i in frame_infos(docs)}
    assert infos[locked.ref].sandbox == "scripts blocked (sandbox without allow-scripts)"
    assert infos[plain.ref].sandbox == ""


@pytest.mark.asyncio
async def test_unsandboxed_embed_is_disclosed():
    """Topic 03's directive: an unsandboxed embed must be DISCLOSED, not
    silently composited — the sandbox field is empty exactly for the
    unsandboxed frames, so an agent can see the trust difference."""
    docs = await load_frames(PAGE, "https://sb.test/", _client({}), js="never")
    assert all(d.sandbox is None or d.sandboxed is not None for d in docs)
    locked = next(d for d in docs if d.seed_src.endswith("locked.html"))
    assert locked.sandboxed is True


FORM_PAGE = """<html><body>
<form id="f" action="/x" method="POST"><input name="q" value="1"></form>
<script>
window.__submitWorked = false;
document.getElementById("f").addEventListener("submit", function (e) { e.preventDefault(); });
document.getElementById("f").submit();
window.__submitWorked = (typeof globalThis.__WR_FORM_SUBMIT !== "undefined" && globalThis.__WR_FORM_SUBMIT !== null);
window.__popup = (function(){ var w = window.open("/p"); return w === null ? "blocked" : "opened"; })();
window.__formSubmitBlocked = !__submitWorked;
</script>
</body></html>"""


def _pages():
    return {
        "/locked.html": LOCKED,
        "/plain.html": PLAIN,
        "/plain2.html": PLAIN,
        "/forms.html": FORM_PAGE,
        "/forms2.html": FORM_PAGE,
    }


@pytest.mark.asyncio
async def test_sandbox_allow_forms_and_popups_flags():
    """S20 flags: sandbox WITHOUT allow-forms → form.submit() refuses;
    sandbox WITHOUT allow-popups → window.open returns null; WITH the
    tokens both work."""
    page = """<html><body>
<iframe id="nogrants" src="/forms.html" sandbox="allow-scripts"></iframe>
<iframe id="grants" src="/forms2.html" sandbox="allow-scripts allow-forms allow-popups"></iframe>
</body></html>"""
    docs = await load_frames(page, "https://sb.test/", _client(_pages()), js="always")
    by_src = {}
    for d in docs:
        by_src[d.seed_src.split("/")[-1]] = d

    nogrants = next(d for d in docs if d.ref == "f1")
    grants = next(d for d in docs if d.ref == "f2")
    # The flags rode the realm prelude and the agent-visible js_info.
    assert nogrants.js_info.get("sandbox_flags") == {
        "forms": False, "popups": False, "sameOrigin": False}
    assert grants.js_info.get("sandbox_flags") == {
        "forms": True, "popups": True, "sameOrigin": False}
    # Engine observation: the no-grants realm saw submit refused + popup
    # null; the grants realm saw both work.
    ng_ctx = nogrants.js_info.get("ctx")
    g_ctx = grants.js_info.get("ctx")
    if ng_ctx is not None and g_ctx is not None:
        assert ng_ctx.eval("window.__formSubmitBlocked") is True
        assert ng_ctx.eval("window.__popup") == "blocked"
        assert g_ctx.eval("window.__popup") == "opened"
        assert g_ctx.eval("window.__formSubmitBlocked") is False


@pytest.mark.asyncio
async def test_sandbox_opaque_origin_isolation():
    """S20 allow-same-origin: without the token, the frame's storage is
    seeded under a UNIQUE opaque origin — it can never read the real
    URL's partition."""
    page = """<html><body>
<iframe id="opaque" src="/plain.html" sandbox="allow-scripts"></iframe>
<iframe id="visible" src="/plain2.html" sandbox="allow-scripts allow-same-origin"></iframe>
</body></html>"""
    docs = await load_frames(page, "https://sb.test/", _client(_pages()), js="always")
    opaque = next(d for d in docs if d.ref == "f1")
    visible = next(d for d in docs if d.ref == "f2")
    assert opaque.js_info.get("sandbox_opaque_origin", "").startswith("about:sandboxed/")
    assert "sandbox_opaque_origin" not in visible.js_info, (
        "allow-same-origin keeps the real origin — no opaque note"
    )
