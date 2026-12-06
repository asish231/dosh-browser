"""Header-rule application: additive on the owned fetch lane, PST binding
real, block/mock navigation boundary preserved.

Pins the re-audit fixes: ALL matching header rules attach (no first-match
shadowing), the PST registration writes a verifiable rule with the correct
add_rule signature, and block/mock rules still do NOT intercept navigation
(the shell contract test pins that boundary).
"""

import httpx
import pytest

from webresearch.fetch import fetch as owned_fetch
from webresearch.session import Session
from webresearch.telemetry import NetworkLedger, apply_header_rules, rule_matches

BASE = "https://rules.test"


@pytest.fixture(autouse=True)
def _fresh_cache(monkeypatch):
    from webresearch import cache
    from webresearch.cache import HttpCache

    monkeypatch.setattr(cache, "CACHE", HttpCache())


def _client_with_rules(rules):
    client = httpx.AsyncClient(transport=httpx.MockTransport(lambda r: httpx.Response(200, text="ok")))
    client._dosh_network_rules = rules
    return client


# ---------------------------------------------------------------- unit


def test_header_rules_are_additive_not_first_match():
    rules = [
        {"id": "r1", "action": "header", "pattern": "/api", "method": "*", "headers": {"X-One": "1", "X-Shared": "first"}},
        {"id": "r2", "action": "header", "pattern": "/api", "method": "*", "headers": {"X-Two": "2", "X-Shared": "second"}},
        {"id": "r3", "action": "header", "pattern": "/other", "method": "*", "headers": {"X-Nope": "1"}},
    ]
    client = _client_with_rules(rules)
    merged, applied = apply_header_rules(client, BASE + "/api/x", "GET", {"Accept": "*/*"})
    assert merged["X-One"] == "1"
    assert merged["X-Two"] == "2"
    assert merged["X-Shared"] == "second"  # later rule wins on the same name
    assert merged["Accept"] == "*/*"
    assert "X-Nope" not in merged
    assert applied == ["r1", "r2"]


def test_header_rules_respect_enabled_method_and_pattern():
    rules = [
        {"id": "off", "action": "header", "pattern": "", "method": "*", "enabled": False, "headers": {"X": "1"}},
        {"id": "post-only", "action": "header", "pattern": "", "method": "POST", "headers": {"X": "2"}},
        {"id": "bad-regex", "action": "header", "pattern": "[invalid", "method": "*", "headers": {"X": "3"}},
        {"id": "ok", "action": "header", "pattern": "", "method": "*", "headers": {"X": "4"}},
    ]
    client = _client_with_rules(rules)
    merged, applied = apply_header_rules(client, BASE + "/", "GET", {})
    assert merged == {"X": "4"}
    assert applied == ["ok"]
    merged_post, _ = apply_header_rules(client, BASE + "/", "POST", {})
    assert merged_post["X"] == "4"  # post-only attaches too, then ok overrides
    assert rule_matches(rules[1], BASE + "/", "POST") is True
    assert rule_matches(rules[1], BASE + "/", "GET") is False


def test_block_and_mock_rules_never_attach_headers():
    rules = [
        {"id": "b", "action": "block", "pattern": "", "method": "*"},
        {"id": "m", "action": "mock", "pattern": "", "method": "*", "status": 200, "body": "{}"},
    ]
    client = _client_with_rules(rules)
    merged, applied = apply_header_rules(client, BASE + "/", "GET", {})
    assert merged == {}
    assert applied == []


# ---------------------------------------------------------------- fetch lane


@pytest.mark.asyncio
async def test_fetch_lane_attaches_header_rules_with_evidence():
    seen = []

    def handler(request):
        seen.append(dict(request.headers))
        return httpx.Response(200, text="ok", headers={"content-type": "text/plain"})

    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as client:
        ledger = NetworkLedger(client)
        r1 = ledger.add_rule("header", "/api", "*", headers={"X-PST": "token-a"})
        r2 = ledger.add_rule("header", "/api", "*", headers={"X-Extra": "b"})
        result = await owned_fetch(BASE + "/api/data", client=client)
        assert result.status == 200
        assert seen[-1].get("x-pst") == "token-a"
        assert seen[-1].get("x-extra") == "b"
        assert r1["id"] in result.headers.get("x-dosh-header-rules", "")
        assert r2["id"] in result.headers.get("x-dosh-header-rules", "")
        # Non-matching URL: no attachment, no marker.
        await owned_fetch(BASE + "/elsewhere", client=client)
        assert "x-pst" not in seen[-1]


@pytest.mark.asyncio
async def test_block_rule_does_not_intercept_navigation():
    def handler(request):
        return httpx.Response(200, text="content", headers={"content-type": "text/html"})

    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as client:
        ledger = NetworkLedger(client)
        ledger.add_rule("block", "/blocked", "*")
        result = await owned_fetch(BASE + "/blocked", client=client)
        assert result.status == 200  # runtime-only boundary, pinned by shell tests
        assert "content" in result.body


# ---------------------------------------------------------------- PST binding


@pytest.mark.asyncio
async def test_pst_registration_binds_and_unbinds_real_rule():
    from webresearch.attestation import register_private_state_token

    seen = []

    def handler(request):
        seen.append(dict(request.headers))
        return httpx.Response(200, text="<html><body>ok</body></html>",
                              headers={"content-type": "text/html"})

    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as client:
        session = Session(client, "pst")
        try:
            pst = register_private_state_token(
                session, origin=BASE, issuer="https://issuer.test", redemption_record="RR_SECRET"
            )
            assert pst["registered"] is True
            assert pst["bound"] is True
            rule_id = pst["network_rule_id"]
            assert isinstance(rule_id, str) and rule_id
            assert "RR_SECRET" not in str(pst)

            await owned_fetch(BASE + "/guarded", client=client)
            assert seen[-1].get("sec-private-state-token") == "RR_SECRET"
            assert seen[-1].get("sec-redemption-record") == "RR_SECRET"

            # Other origins are not bound.
            await owned_fetch("https://other.test/x", client=client)
            assert "sec-private-state-token" not in seen[-1]

            # Unbind through the product's rule API: header gone.
            ledger = NetworkLedger(client)
            assert ledger.remove_rule(rule_id) is True
            await owned_fetch(BASE + "/guarded", client=client)
            assert "sec-private-state-token" not in seen[-1]
        finally:
            await session.close()


@pytest.mark.asyncio
async def test_pst_without_client_is_honestly_unbound():
    from webresearch.attestation import register_private_state_token

    class Bare:
        url = BASE + "/"

    pst = register_private_state_token(Bare(), origin=BASE, redemption_record="RR")
    assert pst["registered"] is True
    assert pst["bound"] is False
    assert pst["network_rule_id"] is None
    assert "unbound" in pst["note"]
