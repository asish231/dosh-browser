"""S6 regression — cookie scope survives checkpoint/restore; wildcard replay is dead.

The audit finding: `_live_cookie_map` collapsed cookies to name→value and
`_restore_cookie_map` re-set them domainless; http.cookiejar's
`endswith("")` matches EVERY host, so an origin-scoped session cookie
replayed to any site the session later visited. These tests pin the fix:
records keep domain/path/secure end to end, legacy maps scope to the
snapshot origin, and a cookie saved for one origin is NEVER sent to
another. Hermetic (httpx.MockTransport).
"""

import json

import httpx
import pytest

from webresearch.session import Session
from webresearch.shell import DoshShell, _cookie_name_value_map, _live_cookie_map, _restore_cookie_map

BASE = "https://scope.test"
OTHER = "https://other.test"


def _client(log=None):
    def handler(request: httpx.Request) -> httpx.Response:
        if log is not None:
            log.append(request)
        return httpx.Response(200, text="<html><body>ok</body></html>",
                              headers={"content-type": "text/html"})

    return httpx.AsyncClient(transport=httpx.MockTransport(handler))


@pytest.mark.asyncio
async def test_restore_replays_cookie_only_to_its_origin(tmp_path):
    """A cookie scoped to scope.test must not be sent to other.test after
    a checkpoint/restore roundtrip (the old code replayed it everywhere)."""
    seen = []

    async def run(tmp_path):
        log_b = []
        client = _client()
        s = Session(client, "s_s6_scope")
        await s.goto(f"{BASE}/", max_chars=2000)
        # A live session cookie for the first origin (host-scoped).
        client.cookies.set("sid", "abc123", domain="scope.test", path="/")
        db = tmp_path / "s6_workspace.sqlite"
        shell = DoshShell(s, database=db)
        cp = await shell._execute("checkpoint", {"id": "cp1"})
        assert cp["checkpoint"]

        # Restore into a FRESH client (the restart case) and visit the
        # OTHER origin: the scoped cookie must not ride along.
        client2 = _client(log_b)
        s2 = Session(client2, "s_s6_scope2")
        shell2 = DoshShell(s2, database=db)
        await shell2._execute("restore", {"id": "cp1"})
        await s2.goto(f"{OTHER}/", max_chars=2000)
        cookie_header_b = log_b[0].headers.get("cookie", "") if log_b else ""
        assert "sid" not in cookie_header_b, (
            f"restored scope.test cookie leaked to other.test: {cookie_header_b!r}"
        )
        # And the SAME origin still receives it (the retention case).
        client3 = _client()
        s3 = Session(client3, "s_s6_scope3")
        shell3 = DoshShell(s3, database=db)
        await shell3._execute("restore", {"id": "cp1"})
        await s3.goto(f"{BASE}/again", max_chars=2000)
        # client3's request to scope.test carries the cookie.
        jar_hosts = [c.domain for c in client3.cookies.jar]
        assert any("scope.test" in (d or "") for d in jar_hosts), (
            f"the restored cookie must survive for its own origin: {jar_hosts}"
        )

    await run(tmp_path)


@pytest.mark.asyncio
async def test_legacy_name_value_map_scopes_to_snapshot_origin():
    """Legacy snapshots (flat name→value) restore HOST-ONLY to the
    snapshot's origin — never domainless."""
    client = _client()
    s = Session(client, "s_s6_legacy")
    await s.goto(f"{BASE}/", max_chars=2000)
    # A legacy payload with NO scope information.
    _restore_cookie_map(s, {"legacy_sid": "v1"}, default_url=f"{BASE}/page")
    domains = {c.domain for c in client.cookies.jar}
    assert domains == {"scope.test"}, (
        f"legacy cookies must be host-scoped to the snapshot origin, got {domains}"
    )
    # No origin available at all → the honest action is SKIP, not wildcard.
    client2 = _client()
    s2 = Session(client2, "s_s6_noscope")
    _restore_cookie_map(s2, {"wild_sid": "v2"}, default_url="")
    assert len(list(client2.cookies.jar)) == 0, (
        "with no scope and no origin, a cookie must be skipped — never set domainless"
    )


def test_live_cookie_map_keeps_full_records():
    client = _client()
    s = Session(client, "s_s6_records")
    import http.cookiejar as _cj
    client.cookies.jar.set_cookie(_cj.Cookie(
        version=0, name="sid", value="abc", port=None, port_specified=False,
        domain="scope.test", domain_specified=False, domain_initial_dot=False,
        path="/app", path_specified=True, secure=True, expires=None,
        discard=False, comment=None, comment_url=None, rest={}, rfc2109=False))
    recs = _live_cookie_map(s)
    assert len(recs) == 1
    r = recs[0]
    assert r["name"] == "sid" and r["value"] == "abc"
    assert "scope.test" in (r["domain"] or "")
    assert r["path"] == "/app"
    assert r["secure"] is True


def test_cookie_name_value_map_accepts_both_formats():
    legacy = {"a": "1", "b": "2"}
    modern = [{"name": "a", "value": "1", "domain": "x.test", "path": "/",
               "secure": False, "expires": None}]
    assert _cookie_name_value_map(legacy) == {"a": "1", "b": "2"}
    assert _cookie_name_value_map(modern) == {"a": "1"}
    assert _cookie_name_value_map(json.loads(json.dumps(modern))) == {"a": "1"}
