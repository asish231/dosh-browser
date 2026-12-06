"""Phase-5 integration tests — REAL hermetic end-to-end.

No MagicMock stores, no self-asserting literal dicts, no callable() checks.
Every test drives a real Session over MockTransport (captured markup from
testhtml/ where static conversion is the point), a real ShellStore on a temp
SQLite file, and asserts on persisted rows / actual command results.
"""

import hashlib
import json
from contextlib import asynccontextmanager
from pathlib import Path

import httpx
import pytest

from webresearch.cache import HttpCache
from webresearch.session import Session
from webresearch.shell import DoshShell

BASE = "https://phase5.test"
REPO = Path(__file__).resolve().parent.parent

# Live-realm fixture: a Turnstile wall plus a button that mutates the DOM.
WALL_PAGE = """<!doctype html><html><head><title>Guarded checkout</title></head><body>
<div class="cf-turnstile" data-sitekey="0x4AAA"></div>
<button id="pay">Pay Now</button>
<p id="out">ready</p>
<script>
document.getElementById('pay').addEventListener('click', function () {
  document.getElementById('out').textContent = 'paid';
  var b = document.createElement('button');
  b.textContent = 'Receipt';
  document.body.appendChild(b);
});
</script>
</body></html>"""

API_PAGE = """<!doctype html><html><body><p id="answer">pending</p><script>
fetch('/api/data').then(r => r.json()).then(d => {
  document.getElementById('answer').textContent = String(d.answer);
});
</script></body></html>"""

DIFF_PAGE = """<!doctype html><html><body>
<h1>Diff fixture</h1>
<p id="a">alpha paragraph stays the same across the mutation.</p>
<p id="b">beta paragraph will change.</p>
<button id="mutate">Mutate</button>
<script>
document.getElementById('mutate').addEventListener('click', function () {
  document.getElementById('b').textContent = 'gamma paragraph changed by the click.';
});
</script>
</body></html>"""


@pytest.fixture
def workspace(tmp_path, monkeypatch):
    from webresearch import cache

    monkeypatch.setattr(cache, "CACHE", HttpCache())

    @asynccontextmanager
    async def create(pages=None):
        routes = {
            BASE + "/": WALL_PAGE,
            BASE + "/wall": WALL_PAGE,
            BASE + "/api": API_PAGE,
            # Factory: a fresh Response per request (streams are single-use).
            BASE + "/api/data": lambda: httpx.Response(
                200, json={"answer": 42, "token": "PRIVATE_BODY"},
                headers={"cache-control": "no-store"},
            ),
            BASE + "/diff": DIFF_PAGE,
            BASE + "/probe": "<html><body><p>clear content</p></body></html>",
        }
        routes.update(pages or {})
        routes = {str(httpx.URL(url)): resp for url, resp in routes.items()}
        requests = []

        def handler(request):
            requests.append(request)
            url = str(request.url)
            assert url in routes, f"unexpected HTTP request: {request.method} {url}"
            resp = routes[url]
            if callable(resp):
                return resp()
            if isinstance(resp, httpx.Response):
                return resp
            return httpx.Response(200, text=resp, headers={
                "content-type": "text/html", "cache-control": "no-store",
            })

        async with httpx.AsyncClient(transport=httpx.MockTransport(handler), follow_redirects=True) as client:
            session = Session(client, "phase5")
            shell = DoshShell(session, database=tmp_path / "workspace.sqlite")
            try:
                yield shell, session, requests
            finally:
                shell.close()
                await session.close()

    return create


async def command(shell, operation, **arguments):
    response = await shell.execute(operation, arguments)
    assert response["ok"], response
    return response["result"]


async def fail(shell, operation, **arguments):
    response = await shell.execute(operation, arguments)
    assert not response["ok"], response
    return response["error"]


# ---------------------------------------------------------------- attestation


@pytest.mark.asyncio
async def test_attestation_lifecycle_real_session_and_binding(workspace):
    async with workspace() as (shell, session, requests):
        await command(shell, "open", url=BASE + "/wall")

        insp = await command(shell, "attestation.inspect")
        assert insp["status"] == "human_handshake_required"
        assert insp["wall"]["kind"] == "cloudflare:turnstile"
        # Live probes, not hardcoded constants.
        l2 = insp["layers"]["layer2_runtime"]
        assert l2["probe"] == "ok"
        assert l2["native_function_cloaking"] is True
        assert l2["contradictions"] == 0
        l3 = insp["layers"]["layer3_hardware"]
        assert l3["probe"] == "ok"
        assert isinstance(l3["v8_sin_1e10"], float)
        assert l3["canvas_2d_software_raster"] is True
        assert "Apple M2 Pro" not in json.dumps(l3)  # the old hardcoded renderer is gone
        assert insp["layers"]["layer1_transport"]["contradictions"] == 0

        hs = await command(shell, "attestation.handshake", reason="operator solve")
        assert hs["status"] == "human_handshake_required"
        assert hs["checkpoint_id"].startswith("cp_hs_")
        assert hs["checkpoint_saved"] is True
        # The shipping facade exposes no checkpoint_parena: honest, not fake 1.
        assert hs["parena_checkpoint_id"] is None
        assert "unavailable" in hs["parena_status"]
        assert session._virtual_clock_ms is not None
        # Durable checkpoint row really exists.
        row = shell.store.conn.execute(
            "SELECT id FROM checkpoints WHERE id = ?", (hs["checkpoint_id"],)
        ).fetchone()
        assert row is not None

        resumed = await command(
            shell, "attestation.resume",
            checkpoint_id=hs["checkpoint_id"], cookie="cf_clearance=SECRET_CF; Path=/",
        )
        assert resumed["status"] == "resumed"
        assert resumed["clearance"] == "ingested_unverified"
        assert resumed["ingested_cookie_names"] == ["cf_clearance"]
        assert "SECRET_CF" not in json.dumps(resumed)
        assert session.client.cookies.get("cf_clearance") == "SECRET_CF"
        assert resumed["document_epoch"] == insp["document_epoch"] + 1

        pst = await command(shell, "psta.register", origin=BASE, token="RR_SECRET_TOKEN")
        assert pst["registered"] is True
        assert pst["bound"] is True
        assert pst["network_rule_id"]
        assert "RR_SECRET_TOKEN" not in json.dumps(pst)
        # REAL binding: the next request through the OWNED FETCH lane carries
        # the PST header (the MockTransport handler records the request).
        from webresearch.fetch import fetch as owned_fetch

        await owned_fetch(BASE + "/probe", client=session.client)
        probe_req = requests[-1]
        assert probe_req.headers.get("sec-private-state-token") == "RR_SECRET_TOKEN"


@pytest.mark.asyncio
async def test_attestation_resume_probe_reopens_guarded_url(workspace):
    async with workspace() as (shell, session, _):
        await command(shell, "open", url=BASE + "/wall")
        hs = await command(shell, "attestation.handshake")
        resumed = await command(
            shell, "attestation.resume",
            checkpoint_id=hs["checkpoint_id"], cookie="cf_clearance=X", probe=True,
        )
        # The fixture still serves the wall: the probe must say so honestly.
        assert resumed["probe"]["wall_present"] is True
        assert resumed["probe"]["clearance"] == "still_walled"


@pytest.mark.asyncio
async def test_attestation_inspect_without_realm_is_honest(workspace):
    async with workspace() as (shell, session, _):
        await command(shell, "open", url=BASE + "/wall", js="never")
        insp = await command(shell, "attestation.inspect")
        l2 = insp["layers"]["layer2_runtime"]
        assert l2["probe"] == "unavailable"
        assert l2["contradictions"] is None
        assert "unavailable —" in l2["native_function_cloaking"]


# ---------------------------------------------------------------- sdk


@pytest.mark.asyncio
async def test_sdk_compile_list_call_remove_real_rows(workspace):
    async with workspace() as (shell, session, requests):
        await command(shell, "net.capture", enabled=True)
        await command(shell, "open", url=BASE + "/api")
        assert session.page is not None

        compiled = await command(shell, "sdk.compile")
        assert compiled["compiled"] >= 1
        names = [e["name"] for e in compiled["endpoints"]]
        assert "api_data" in names
        # Persisted rows, read straight from SQLite.
        rows = shell.store.conn.execute("SELECT name, method, url_template FROM sdk_endpoints").fetchall()
        assert any(r[0] == "api_data" and r[1] == "GET" for r in rows)

        listed = await command(shell, "sdk.list")
        assert any(e["name"] == "api_data" for e in listed["endpoints"])

        session.client.cookies.set("sid", "LIVE_COOKIE")
        called = await command(shell, "sdk.call", endpoint="api_data", args={})
        assert called["status"] == 200
        assert "42" in called["body"]
        # The replay rode the session transport with live cookies.
        replay_req = requests[-1]
        assert "sid=LIVE_COOKIE" in replay_req.headers.get("cookie", "")
        assert "PRIVATE_BODY" not in json.dumps(called["headers"])

        removed = await command(shell, "sdk.remove", name="api_data")
        assert removed["removed"] is True
        assert shell.store.conn.execute(
            "SELECT COUNT(*) FROM sdk_endpoints WHERE name='api_data'"
        ).fetchone()[0] == 0
        err = await fail(shell, "sdk.call", endpoint="api_data")
        assert "unknown SDK endpoint" in err


# ---------------------------------------------------------------- cost


@pytest.mark.asyncio
async def test_cost_ledger_real_rows_and_aggregation(workspace):
    async with workspace() as (shell, session, _):
        assert (await command(shell, "cost.record", origin=BASE, tokens_in=100, tokens_out=50,
                              compute_ms=10, bytes_in=1000, bytes_out=2000))["recorded"] is True
        await command(shell, "cost.record", origin=BASE, tokens_in=25, tokens_out=25)
        await command(shell, "cost.record", origin="https://other.test", tokens_in=5)

        rows = shell.store.conn.execute("SELECT COUNT(*) FROM cost_ledger").fetchone()[0]
        assert rows == 3

        summary = (await command(shell, "cost"))["summary"]
        top = summary[0]
        assert top["origin"] == BASE
        assert top["tokens_in"] == 125
        assert top["tokens_out"] == 75
        assert top["entry_count"] == 2
        assert top["network_bytes_in"] == 1000

        history = (await command(shell, "cost.history", origin=BASE))["entries"]
        assert len(history) == 2
        assert history[0]["timestamp"] >= history[1]["timestamp"]

        assert (await command(shell, "cost.reset", origin=BASE))["deleted"] == 2
        assert (await command(shell, "cost.reset"))["deleted"] == 1
        assert shell.store.conn.execute("SELECT COUNT(*) FROM cost_ledger").fetchone()[0] == 0


# ---------------------------------------------------------------- research


@pytest.mark.asyncio
async def test_research_plan_lifecycle_real_rows(workspace):
    async with workspace() as (shell, session, _):
        plan = await command(shell, "research.plan", topic="ghost tours",
                             queries=["munich ghosts", "berlin ghosts"])
        plan_id = plan["id"]
        assert plan_id.startswith("research_")
        row = shell.store.conn.execute(
            "SELECT topic, queries_json FROM research_plans WHERE id = ?", (plan_id,)
        ).fetchone()
        assert row[0] == "ghost tours"
        assert json.loads(row[1]) == ["munich ghosts", "berlin ghosts"]

        cp = await command(shell, "research.checkpoint", plan_id=plan_id,
                           url=BASE + "/a", content="page a", acd_summary="sum a")
        assert cp["checkpointed"] is True
        assert cp["content_hash"] == hashlib.sha256(b"page a").hexdigest()[:16]
        again = await command(shell, "research.checkpoint", plan_id=plan_id, url=BASE + "/a")
        assert again["already_visited"] is True
        assert shell.store.conn.execute(
            "SELECT COUNT(*) FROM research_checkpoints WHERE plan_id = ?", (plan_id,)
        ).fetchone()[0] == 1

        assert (await command(shell, "research.track", plan_id=plan_id,
                              finding={"note": "found a tour"}))["tracked"] is True
        resumed = await command(shell, "research.resume", plan_id=plan_id)
        assert resumed["visited_count"] == 1
        assert resumed["findings_count"] == 1
        assert resumed["next_query"] == "berlin ghosts"
        assert resumed["is_complete"] is False

        plans = (await command(shell, "research.list"))["plans"]
        assert any(p["id"] == plan_id for p in plans)

        assert (await command(shell, "research.delete", plan_id=plan_id))["deleted"] is True
        assert shell.store.conn.execute(
            "SELECT COUNT(*) FROM research_checkpoints WHERE plan_id = ?", (plan_id,)
        ).fetchone()[0] == 0
        missing = await command(shell, "research.resume", plan_id=plan_id)
        assert "error" in missing


# ---------------------------------------------------------------- contract


@pytest.mark.asyncio
async def test_contract_on_captured_markup(workspace):
    captured = (REPO / "testhtml" / "test1.html").read_text(errors="replace")
    async with workspace({BASE + "/captured": captured}) as (shell, session, _):
        await command(shell, "open", url=BASE + "/captured", js="never")
        # Derive templates from the REAL captured page, then assert them.
        template = await command(shell, "contract.template")
        assert template["total"] > 0
        result = await command(shell, "contract.assert", assertions=template["assertions"])
        assert result["passed"] is True, result
        assert result["failed_count"] == 0

        # Negative controls: a label that does not exist must fail.
        neg = await command(shell, "contract.assert", assertions=[
            {"name": "ghost button", "condition": "has_button", "expected": "NO_SUCH_BUTTON_LABEL"},
        ])
        assert neg["passed"] is False
        assert neg["failed_count"] == 1


@pytest.mark.asyncio
async def test_contract_has_text_ignores_script_content(workspace):
    html = """<html><body><p>visible words</p>
    <script>var secret = 'SCRIPT_ONLY_STRING';</script></body></html>"""
    async with workspace({BASE + "/script": html}) as (shell, session, _):
        await command(shell, "open", url=BASE + "/script", js="never")
        ok = await command(shell, "contract.assert", assertions=[
            {"condition": "has_text", "expected": "visible words"},
        ])
        assert ok["passed"] is True
        bad = await command(shell, "contract.assert", assertions=[
            {"condition": "has_text", "expected": "SCRIPT_ONLY_STRING"},
        ])
        assert bad["passed"] is False


# ---------------------------------------------------------------- step


@pytest.mark.asyncio
async def test_step_real_action_and_identity_delta(workspace):
    async with workspace() as (shell, session, _):
        await command(shell, "open", url=BASE + "/")
        surface = session.action_surface()
        pay = next(a for a in surface.actions if a.label == "Pay Now")

        result = await command(shell, "step", action={"ref": pay.ref}, done_condition="paid")
        assert result["delta"]["action_error"] is None
        assert result["delta"]["added_count"] >= 1  # the Receipt button really appeared
        assert any(a["label"] == "Receipt" for a in result["observation"]["actions_after"])
        assert result["done"] is True
        kinds = [r["kind"] for r in result["reward_events"]]
        assert "action_executed" in kinds and "done_condition_met" in kinds
        from webresearch.types import Page  # noqa: F401  (observation is real)
        assert session.page.view.count("paid") >= 1

        # A bad ref is an honest failure, not a fake success.
        bad = await command(shell, "step", action={"ref": "no-such-ref"})
        assert bad["delta"]["action_error"]
        assert any(r["kind"] == "action_failed" and r["signal"] == -5 for r in bad["reward_events"])

        reset = await command(shell, "step.reset", url=BASE + "/")
        assert reset["actions"]
        assert not any(a["label"] == "Receipt" for a in reset["actions"])


# ---------------------------------------------------------------- read diff


@pytest.mark.asyncio
async def test_read_diff_returns_only_changed_blocks(workspace):
    async with workspace() as (shell, session, _):
        await command(shell, "open", url=BASE + "/diff")
        first = await command(shell, "read", diff=True)
        assert first["diff"]["cursor"]
        assert any("alpha" in b["text"] for b in first["blocks"])

        mutate = next(a for a in session.action_surface().actions if a.label == "Mutate")
        await command(shell, "act", ref=mutate.ref)

        second = await command(shell, "read", diff=True, since_hashes=first["diff"]["cursor"])
        texts = " ".join(b["text"] for b in second["blocks"])
        assert "gamma" in texts
        assert "alpha" not in texts
        assert second["diff"]["unchanged"] >= 1

        # Nothing changed since the second cursor: empty, not the whole page.
        third = await command(shell, "read", diff=True, since_hashes=second["diff"]["cursor"])
        assert third["blocks"] == []


# ---------------------------------------------------------------- video honesty


@pytest.mark.asyncio
async def test_video_lanes_report_absence_and_policy_honestly(workspace, monkeypatch):
    async with workspace() as (shell, session, _):
        monkeypatch.setattr("webresearch.video._ytdlp_version", lambda: "")

        async def _no_subprocess(*a, **kw):
            raise AssertionError("absent yt-dlp must not spawn a subprocess")

        monkeypatch.setattr("webresearch.video.asyncio.create_subprocess_exec", _no_subprocess)
        tr = await command(shell, "video.transcript", url="https://www.youtube.com/watch?v=x")
        assert tr["verified"] is False
        assert "yt-dlp is not installed" in tr["error"]
        ao = await command(shell, "video.audio_only", url="https://www.youtube.com/watch?v=x")
        assert ao["verified"] is False
        assert "yt-dlp is not installed" in ao["error"]

        sw = await command(shell, "video.sweep", urls=["https://www.netflix.com/watch/1"])
        assert sw["refused"] == 1
        assert sw["results"][0]["verdict"] == "refused"
        assert "DRM" in sw["results"][0]["policy_reason"]
        # Audit row persisted in the real workspace DB.
        row = shell.store.conn.execute(
            "SELECT url, verdict FROM video_sweep_audit WHERE sweep_id = ?", (sw["sweep_id"],)
        ).fetchone()
        assert row[0] == "https://www.netflix.com/watch/1"
        assert row[1] == "refused"
