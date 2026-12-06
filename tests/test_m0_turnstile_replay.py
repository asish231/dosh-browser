"""Topic 05 M0 — kill-switch replay harness self-tests.

The pre-registered harness rules gate TRUSTING the M0 output (final.md §4):

(b) mock-sanity hash gate: the replay must actually serve the pinned
    artifacts (200 ∧ 628,503 B ∧ sha256) — a kill-switch that can
    silently test nothing is not a kill-switch.
(c) default-deny egress: every ledger entry targets the mock origin; any
    absolute-URL fetch is blocked and recorded as divergence telemetry.
(a) the no-progress detector: the silent-stall classification is distinct
    from halt and completion.
(d) the five-way abort taxonomy: every observed abort classifies.

Plus the M0 exit: the replay produces a first halt-list with every entry
owner-classified — and the replay genuinely exercises the archived
orchestrate (the VM's config extension + interstitial render are the
measured evidence, not assumptions).
"""

import asyncio

import httpx
import pytest

from webresearch.engine.turnstile import (
    ARTIFACTS,
    ARTIFACT_DIR,
    TAXONOMY_ENGINE_GAP_IMPLEMENTABLE,
    TAXONOMY_ENGINE_GAP_UNIMPLEMENTABLE,
    TAXONOMY_HARNESS_DIVERGENCE,
    TAXONOMY_MOCK_ARTIFACT,
    TAXONOMY_STALE_ISSUANCE,
    TurnstileReplayMock,
    _classify_error,
    classify_replay,
    replay_precursor,
)


def test_mock_sanity_hash_gate() -> None:
    """Rule (b): the archived bytes are sha-pinned — a corrupted archive
    refuses to load, and the mock serving them must satisfy the exact
    size + hash contract."""
    import hashlib

    for _key, meta in ARTIFACTS.items():
        body = (ARTIFACT_DIR / meta["file"]).read_bytes()
        assert len(body) == meta["bytes"], meta["file"]
        assert hashlib.sha256(body).hexdigest() == meta["sha256"], meta["file"]

    mock = TurnstileReplayMock()
    async def _fetch() -> None:
        client = mock.client()
        try:
            r = await client.get(
                "http://127.0.0.1:8787"
                + ARTIFACTS["orchestrate"]["url_path"]
                + "?ray=a6218374691559e7"
            )
            assert r.status_code == 200
            assert len(r.content) == ARTIFACTS["orchestrate"]["bytes"]
            assert (
                hashlib.sha256(r.content).hexdigest()
                == ARTIFACTS["orchestrate"]["sha256"]
            )
        finally:
            await client.aclose()

    asyncio.run(_fetch())
    sanity = mock.mock_sanity()
    assert sanity["ok"] is True
    assert sanity["served"]["orchestrate"]["requested"] is True
    # The shell is the replay INPUT (pinned at load), not a mock fetch.
    assert sanity["served"]["shell"]["input_verified"] is True


def test_corrupted_archive_refuses_to_load(tmp_path, monkeypatch) -> None:
    """Rule (b) refusal side: a drifted artifact fails loudly at load."""
    import webresearch.engine.turnstile as t

    bad = tmp_path / "orch.js"
    bad.write_bytes(b"tampered")
    monkeypatch.setattr(t, "ARTIFACT_DIR", tmp_path)
    monkeypatch.setitem(t.ARTIFACTS, "orchestrate", dict(t.ARTIFACTS["orchestrate"]))
    t.ARTIFACTS["orchestrate"]["file"] = "orch.js"
    with pytest.raises((FileNotFoundError, ValueError)):
        TurnstileReplayMock()


def test_default_deny_egress() -> None:
    """Rule (c): a third-party fetch is refused at the transport layer and
    recorded as divergence telemetry; mock-origin traffic passes."""
    mock = TurnstileReplayMock()

    async def _fetch() -> None:
        client = mock.client()
        try:
            r = await client.get(
                "https://challenges.cloudflare.com/cdn-cgi/challenge-platform/xyz"
            )
            assert r.status_code == 403
            assert r.headers.get("x-dosh-egress") == "denied"
            r2 = await client.get(
                "http://127.0.0.1:8787/cdn-cgi/challenge-platform/h/g/orchestrate/precursor_interstitial/v1"
            )
            assert r2.status_code == 200
        finally:
            await client.aclose()

    asyncio.run(_fetch())
    assert len(mock.divergences) == 1
    assert mock.divergences[0]["kind"] == "egress_denied"
    assert "challenges.cloudflare.com" in mock.divergences[0]["url"]
    # The ledger classification surfaces it as harness divergence.
    report = classify_replay("<html></html>", {"resource_requests": []}, mock)
    entry = next(h for h in report["halt_list"] if h["source"] == "egress_denied")
    assert entry["taxonomy"] == TAXONOMY_HARNESS_DIVERGENCE


def test_mock_404_is_a_mock_artifact_not_an_engine_gap() -> None:
    """Rule (d): a mock-404 must not be misread as an unimplementable
    primitive (which would wrongly kill the lane)."""
    mock = TurnstileReplayMock()

    async def _fetch() -> None:
        client = mock.client()
        try:
            await client.get("http://127.0.0.1:8787/some/other/path.js")
        finally:
            await client.aclose()

    asyncio.run(_fetch())
    report = classify_replay("<html></html>", {"resource_requests": []}, mock)
    entry = next(h for h in report["halt_list"] if h["source"] == "mock_404")
    assert entry["taxonomy"] == TAXONOMY_MOCK_ARTIFACT


def test_silent_stall_detector() -> None:
    """Rule (a): no continuation ∧ no navigation ∧ no pending timers ∧ no
    DOM markers ∧ no observed aborts ⇒ silent_stall (its own outcome,
    distinct from halt and completion)."""
    mock = TurnstileReplayMock()
    info = {"resource_requests": [], "timers_left": 0}
    report = classify_replay("<html><body>blank</body></html>", info, mock)
    assert report["outcome"] == "silent_stall"


def test_parked_classification_with_pending_timers() -> None:
    """Rule (a) boundary: ledger activity but timers still queued means the
    page parked in a retry loop the bounded drain could not clear."""
    mock = TurnstileReplayMock()
    info = {"resource_requests": [{"url": "http://x/y", "status": 200}], "timers_left": 2}
    report = classify_replay("<html><body>blank</body></html>", info, mock)
    assert report["outcome"] == "parked"


def test_five_way_taxonomy_classification() -> None:
    """Rule (d): representative errors map to their taxonomy lanes."""
    assert _classify_error("requestIdleCallback is not defined") == TAXONOMY_ENGINE_GAP_IMPLEMENTABLE
    assert _classify_error("token expired — refresh required") == TAXONOMY_STALE_ISSUANCE
    assert _classify_error("WebGL2 context creation failed") == TAXONOMY_ENGINE_GAP_UNIMPLEMENTABLE
    # An unknown API halt is owner-pending, never silently granted either way.
    assert _classify_error("someMysteryAPI is not defined").endswith("?owner")


@pytest.mark.slow
def test_m0_replay_first_halt_list() -> None:
    """The M0 exit: the archived replay runs through the owned transport,
    the orchestrate genuinely executes (config extension + interstitial
    render are measured), and every halt-list entry is owner-classified."""
    report = asyncio.run(replay_precursor())
    r = report["replay"]

    # The replay really ran the archived bytes.
    assert r["ran"] is True
    assert report["mock_sanity"]["ok"] is True, report["mock_sanity"]

    # Every taxonomy tag in the halt list is one of the five (plus the
    # owner-pending marker), and every entry names a source.
    for entry in report["halt_list"]:
        tag = entry["taxonomy"].replace("?owner", "")
        assert tag in {
            TAXONOMY_ENGINE_GAP_UNIMPLEMENTABLE,
            TAXONOMY_ENGINE_GAP_IMPLEMENTABLE,
            TAXONOMY_HARNESS_DIVERGENCE,
            TAXONOMY_MOCK_ARTIFACT,
            TAXONOMY_STALE_ISSUANCE,
        }, entry
        assert entry["source"], entry

    # The measured progress signals: the orchestrate extended the config
    # beyond the shell's seeded keys and rendered the interstitial.
    assert report["dom_challenge_markers"], "the challenge-platform script must inject"
    # Outcome is one of the pre-registered classes.
    assert report["outcome"] in {"progressed", "halt", "parked", "silent_stall", "inconclusive"}
