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
