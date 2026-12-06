"""Topic 01 — the persona-146 transport parity contract (Python lane).

The persona moves as ONE coherent change-unit: TLS profile, header UA, JS
persona, client hints, and the attestation report all claim the same major.
The pins are MEASURED (2026-11-30, tls.peet.ws/api/all, two independent
curl_cffi chrome146 firings — the design's cross-stack leg), and the
silent fallback is CLOSED: a fingerprint class-flip mid-session raises a
typed error instead of degrading invisibly.
"""

from __future__ import annotations

import asyncio
import socket

import httpx
import pytest

import webresearch.fetch as fetch_mod
from webresearch.fetch import (
    DEFAULT_IMPERSONATE,
    DEFAULT_UA,
    PERSONA_146_H2_FP,
    PERSONA_146_JA4,
    TransportImpersonationError,
    _is_transient_transport_error,
    browser_client_hints,
    fetch,
)
from webresearch.types import FetchResult


# ---------------------------------------------------------------------------
# The measured pins (topic 01 §1)
# ---------------------------------------------------------------------------

MEASURED_JA4 = "t13d1516h2_8daaf6152771_d8a2da3f94cd"
MEASURED_H2_FP = "1:65536;2:0;4:6291456;6:262144|15663105|0|m,a,s,p"
MEASURED_GREMLIN = '"Not-A.Brand";v="24"'


def test_persona_146_pins_match_the_measurement():
    """The shipped pins are the measured pins (the old b186095e22b6 constant
    had no preimage — a measured-looking field that was never a measurement;
    it is dead)."""
    assert DEFAULT_IMPERSONATE == "chrome146"
    assert PERSONA_146_JA4 == MEASURED_JA4
    assert PERSONA_146_H2_FP == MEASURED_H2_FP


def test_triple_coherence_tls_ua_hints_js_persona():
    """The triple-coherence contract: TLS profile = header UA = JS persona.
    Every surface claims the same major."""
    assert "chrome146" == DEFAULT_IMPERSONATE
    assert "Chrome/146.0.0.0" in DEFAULT_UA, DEFAULT_UA
    hints = browser_client_hints()
    assert '"Chromium";v="146"' in hints["sec-ch-ua"]
    assert f'"Google Chrome";v="146"' in hints["sec-ch-ua"]
    assert MEASURED_GREMLIN in hints["sec-ch-ua"], (
        "the gremlin brand must match the measured chrome146 profile echo"
    )
    assert hints["sec-ch-ua-mobile"] == "?0"
    assert hints["sec-ch-ua-platform"] == '"macOS"'


def test_attestation_layer1_publishes_measured_pins_with_label():
    """The layer-1 report carries the pin, the identity label (a stack-
    convergence claim, NOT a first-party capture), and the claim source."""
    from webresearch import attestation

    assert attestation.PERSONA_146_JA4 == MEASURED_JA4
    assert attestation.PERSONA_PROFILE == "chrome146"
    assert "NOT a first-party capture" in attestation.PERSONA_LABEL
    # The dead 124 name is gone from the module's namespace (the hex may
    # appear in prose documenting the graveyard — prose is not a pin).
    assert not hasattr(attestation, "CHROME_124_JA4")
    assert not hasattr(attestation, "CHROME_124_H2_FP")
    assert attestation.PERSONA_146_H2_FP == MEASURED_H2_FP


# ---------------------------------------------------------------------------
# The fallback contract (topic 01 §6.3): never a silent class-flip
# ---------------------------------------------------------------------------

class _Boom(Exception):
    pass


def _plain_result(url: str = "https://x.example/") -> FetchResult:
    return FetchResult(url=url, final_url=url, status=200, content_type="text/html", body="<html></html>")


async def _fetch_with(impersonated_impl, *, impersonate=None, url="https://x.example/"):
    client = httpx.AsyncClient()
    orig = fetch_mod._fetch_impersonated
    fetch_mod._fetch_impersonated = impersonated_impl
    try:
        return await fetch(url, client=client, impersonate=impersonate)
    finally:
        fetch_mod._fetch_impersonated = orig
        await client.aclose()


@pytest.mark.asyncio
async def test_impersonated_success_marks_the_result():
    """A healthy impersonated fetch carries transport: impersonated."""
    async def ok(*a, **k):
        return _plain_result()

    result = await _fetch_with(ok)
    assert result.transport == "impersonated"


@pytest.mark.asyncio
async def test_fatal_impersonation_failure_raises_typed_error():
    """A fatal (non-transient) failure: NO silent httpx fallback — the typed
    error surfaces (a class-flip's cookies die clearance verification while
    the ledger would record a healthy fetch)."""
    calls = {"n": 0}

    async def fatal(*a, **k):
        calls["n"] += 1
        raise _Boom("unknown impersonate target: chrome146")

    with pytest.raises(TransportImpersonationError) as ei:
        await _fetch_with(fatal)
    assert "unknown impersonate target" in str(ei.value)
    assert calls["n"] == 1, f"fatal class must not retry, got {calls['n']} attempts"


@pytest.mark.asyncio
async def test_transient_failure_retries_once_then_raises():
    """A transient failure earns exactly ONE retry, then the typed error."""
    calls = {"n": 0}

    async def flaky(*a, **k):
        calls["n"] += 1
        raise TimeoutError("connection timed out")

    with pytest.raises(TransportImpersonationError) as ei:
        await _fetch_with(flaky)
    assert "timed out" in str(ei.value)
    assert calls["n"] == 2, f"transient class must retry once (2 attempts), got {calls['n']}"


@pytest.mark.asyncio
async def test_plain_httpx_is_an_explicit_choice_not_a_fallback(monkeypatch):
    """WR_IMPERSONATE='' is the operator's opt-out: plain httpx runs BY
    CHOICE (marked plain_httpx), not because impersonation failed."""
    monkeypatch.setattr(fetch_mod, "DEFAULT_IMPERSONATE", "")
    client = httpx.AsyncClient(
        transport=httpx.MockTransport(
            lambda req: httpx.Response(200, text="<html></html>",
                                       headers={"content-type": "text/html"})
        )
    )
    try:
        result = await fetch("https://x.example/", client=client)
        assert result.transport == "plain_httpx"
    finally:
        await client.aclose()


def test_transient_classifier_boundaries():
    assert _is_transient_transport_error(TimeoutError("timed out")) is True
    assert _is_transient_transport_error(ConnectionError("connection reset by peer")) is True
    assert _is_transient_transport_error(_Boom("SSL certificate problem")) is False
    assert _is_transient_transport_error(ValueError("bad profile")) is False


# ---------------------------------------------------------------------------
# The live re-pin probe (the design's CI assert): measured == pinned.
# Skips when the network is unreachable — the hermetic pins above still hold.
# ---------------------------------------------------------------------------

def _tls_echo_reachable() -> bool:
    try:
        with socket.create_connection(("tls.peet.ws", 443), timeout=4):
            return True
    except OSError:
        return False


@pytest.mark.skipif(not _tls_echo_reachable(), reason="tls.peet.ws unreachable — live pin probe skipped")
def test_live_measured_ja4_equals_pinned_constant():
    """The maintenance contract's instrument: a stale pin fails loudly when
    the stack's profile arm changes. Two firings, both must equal the pin."""
    from curl_cffi import requests as cr

    for _ in range(2):
        r = cr.get("https://tls.peet.ws/api/all", impersonate="chrome146", timeout=25)
        d = r.json()
        assert d["tls"]["ja4"] == MEASURED_JA4, (
            f"the stack's chrome146 JA4 drifted from the pin: {d['tls']['ja4']}"
        )
        assert d["http2"]["akamai_fingerprint"] == MEASURED_H2_FP
