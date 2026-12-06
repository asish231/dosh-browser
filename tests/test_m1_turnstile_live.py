"""Topic 05 M1 — the live-issuance transport-only harness, honest verdicts.

The contract: NOTHING fabricates a clearance. The verdict is computed from
observed state only (cookies that landed, DOM that stands, refusals that
happened). All hermetic — httpx.MockTransport drives the widget flow shape.

Verdicts: issued | stale_clearance | needs_human | refused | unresolved |
no_challenge.
"""

import httpx
import pytest

from webresearch.engine.turnstile import (
    ClearanceVault,
    attempt_turnstile,
    detect_turnstile,
)
from webresearch.session import Session

BASE = "https://wall.test"

WIDGET_PAGE = """<html><body>
<div class="cf-turnstile" data-sitekey="0x4AAAAAAAtest"><h1>Verify you are human</h1></div>
</body></html>"""

PLAIN_PAGE = "<html><body><h1>hello</h1></body></html>"


def _client(pages: dict[str, str], cookies_on: str | None = None):
    def handler(request: httpx.Request) -> httpx.Response:
        path = request.url.path
        if path in pages:
            resp = httpx.Response(200, text=pages[path],
                                   headers={"content-type": "text/html"})
            if cookies_on and path == cookies_on:
                resp.headers["set-cookie"] = (
                    "cf_clearance=real-clearance-from-transport; "
                    "Path=/; Domain=wall.test; Max-Age=3600"
                )
            return resp
        return httpx.Response(403, text="blocked", headers={"content-type": "text/plain"})

    return httpx.AsyncClient(transport=httpx.MockTransport(handler))


@pytest.mark.asyncio
async def test_no_challenge_on_a_plain_page(tmp_path):
    s = Session(_client({"/plain": PLAIN_PAGE}), "s_m1_plain")
    vault = ClearanceVault(str(tmp_path / "clearances.sqlite"))
    out = await attempt_turnstile(s, f"{BASE}/plain", vault=vault)
    assert out["verdict"] == "no_challenge"
    assert out["widget"]["present"] is False


@pytest.mark.asyncio
async def test_issued_only_when_the_transport_actually_lands_a_clearance(tmp_path):
    """The mock sets cf_clearance ON the widget page — the harness may
    report `issued` because the cookie ACTUALLY landed on the jar."""
    s = Session(_client({"/wall": WIDGET_PAGE}, cookies_on="/wall"), "s_m1_issued")
    vault = ClearanceVault(str(tmp_path / "clearances.sqlite"))
    out = await attempt_turnstile(s, f"{BASE}/wall", vault=vault)
    assert out["verdict"] == "issued", out
    assert "cf_clearance" in out["clearance_cookies"]
    # The vault recorded it — sha256 prefix only, never the value.
    recs = vault.lookup(BASE)
    assert recs and recs[0]["cookie_name"] == "cf_clearance"
    assert len(recs[0]["cookie_sha256"]) == 24
    assert "real-clearance-from-transport" not in str(recs)


@pytest.mark.asyncio
async def test_needs_human_when_the_wall_stands_and_nothing_landed(tmp_path):
    s = Session(_client({"/wall": WIDGET_PAGE}), "s_m1_human")
    vault = ClearanceVault(str(tmp_path / "clearances.sqlite"))
    out = await attempt_turnstile(s, f"{BASE}/wall", vault=vault)
    assert out["verdict"] == "needs_human", out
    assert "will not fabricate" in out["reason"]


@pytest.mark.asyncio
async def test_unresolved_on_transport_refusal(tmp_path):
    """A 403 wall (no page at all) is an honest refusal — not a fake pass."""
    s = Session(_client({}), "s_m1_refused")
    vault = ClearanceVault(str(tmp_path / "clearances.sqlite"))
    out = await attempt_turnstile(s, f"{BASE}/never", vault=vault)
    assert out["verdict"] in {"unresolved", "refused", "needs_human"}, out
    assert out["verdict"] != "issued", "no clearance landed — issued is impossible"


def test_stale_clearance_lifecycle(tmp_path):
    """Vault records expire honestly: stale → the attempt reports
    stale_clearance instead of reusing a dead cookie."""
    vault = ClearanceVault(str(tmp_path / "clearances.sqlite"))
    vault.record(BASE, "cf_clearance", "v1", verdict="issued",
                 expires_ms=1000)  # long expired
    recs = vault.lookup(BASE)
    assert len(recs) == 1
    assert vault.is_stale(recs[0]) is True
    vault.record(BASE, "cf_clearance", "v2", verdict="issued",
                 expires_ms=None)  # no expiry = not stale
    recs = vault.lookup(BASE)
    assert vault.is_stale(recs[0]) is False


def test_detect_turnstile_probe():
    got = detect_turnstile(WIDGET_PAGE)
    assert got["present"] is True
    assert got["sitekey"] == "0x4AAAAAAAtest"
    assert detect_turnstile(PLAIN_PAGE)["present"] is False
