"""Per-command tests for the newly wired Phase-5 surface + schema unification.

Covers: every COMMANDS entry is dispatchable (help/registry reconciliation),
the hidden commands are visible, sdk/step/cost/contract/research/attestation/
psta/video arms, read diff validation, truthful caps, tools/dispatch/mcp
single-source schemas, and honest error surfacing (no silent False/[]/0).
"""

import json
from contextlib import asynccontextmanager

import httpx
import pytest

from webresearch.cache import HttpCache
from webresearch.session import Session
from webresearch.shell import COMMANDS, DoshShell

BASE = "https://cmd5.test"
PAGE = """<!doctype html><html><head><title>Cmd fixture</title></head><body>
<form action="/submit" method="post"><input name="q" type="text"><button type="submit">Search</button></form>
<a href="/next">Next page</a>
<button id="go">Go</button>
<p id="out">ready</p>
<script>
document.getElementById('go').addEventListener('click', function () {
  document.getElementById('out').textContent = 'clicked';
});
</script>
</body></html>"""


@pytest.fixture
def workspace(tmp_path, monkeypatch):
    from webresearch import cache

    monkeypatch.setattr(cache, "CACHE", HttpCache())

    @asynccontextmanager
    async def create(pages=None):
        routes = {BASE + "/": PAGE, BASE + "/next": "<html><body>next</body></html>",
                  BASE + "/submit": "<html><body>submitted</body></html>"}
        routes.update(pages or {})
        routes = {str(httpx.URL(u)): r for u, r in routes.items()}

        def handler(request):
            url = str(request.url)
            assert url in routes, f"unexpected request {url}"
            return httpx.Response(200, text=routes[url], headers={
                "content-type": "text/html", "cache-control": "no-store"})

        async with httpx.AsyncClient(transport=httpx.MockTransport(handler), follow_redirects=True) as client:
            session = Session(client, "cmd5")
            shell = DoshShell(session, database=tmp_path / "ws.sqlite")
            try:
                yield shell, session
            finally:
                shell.close()
                await session.close()

    return create


async def command(shell, op, **args):
    r = await shell.execute(op, args)
    assert r["ok"], r
    return r["result"]


async def fail(shell, op, **args):
    r = await shell.execute(op, args)
    assert not r["ok"], r
    return r["error"]


# ------------------------------------------------------- registry reconciliation


def test_commands_registry_has_all_new_families():
    for name in (
        "select", "state.snapshot", "state.diff", "state.rollback",
        "sdk.compile", "sdk.list", "sdk.call", "sdk.remove",
        "step", "step.reset",
        "cost", "cost.record", "cost.history", "cost.reset",
        "contract.assert", "contract.template",
        "research.plan", "research.checkpoint", "research.resume",
        "research.track", "research.list", "research.delete",
        "attestation.inspect", "attestation.handshake", "attestation.resume",
        "psta.register",
        "video.transcript", "video.audio_only", "video.sweep",
    ):
        assert name in COMMANDS, name


@pytest.mark.asyncio
async def test_every_advertised_command_is_dispatchable(workspace):
    """help must not advertise a command _execute refuses as unknown, and
    _execute must not hide dispatchable commands from help."""
    async with workspace() as (shell, session):
        await command(shell, "open", url=BASE + "/")
        help_cmds = (await command(shell, "help"))["commands"]
        assert set(help_cmds) == set(COMMANDS)
        for name in COMMANDS:
            r = await shell.execute(name, {})
            if not r["ok"]:
                assert "unknown command" not in r["error"], (name, r["error"])


@pytest.mark.asyncio
async def test_select_and_state_commands_visible_and_real(workspace):
    async with workspace() as (shell, session):
        await command(shell, "open", url=BASE + "/")
        snap = await command(shell, "state.snapshot", id="s1")
        assert snap["id"] == "s1"
        assert snap["counts"]["history_entries"] >= 1
        snap2 = await command(shell, "state.snapshot", id="s2")
        diff = await command(shell, "state.diff", before="s1", after="s2")
        assert diff["url"]["changed"] is False
        rolled = await command(shell, "state.rollback", id="s1")
        assert rolled["restored"] == "s1"
        assert rolled["ledger_rolled_back"] is False
        # select is dispatchable (needs a field ref; wrong ref is an honest error)
        err = await fail(shell, "select", ref="nope", start=0, end=1)
        assert "unknown command" not in err


# ------------------------------------------------------- sdk / cost / research errors


@pytest.mark.asyncio
async def test_sdk_errors_surface(workspace):
    async with workspace() as (shell, session):
        await command(shell, "open", url=BASE + "/")
        assert "unknown SDK endpoint" in await fail(shell, "sdk.call", endpoint="ghost")
        assert (await command(shell, "sdk.remove", name="ghost"))["removed"] is False
        assert (await command(shell, "sdk.list"))["endpoints"] == []
        # compile with no API traffic yet: zero, honestly
        compiled = await command(shell, "sdk.compile")
        assert compiled["compiled"] == 0


@pytest.mark.asyncio
async def test_cost_validation_and_reset(workspace):
    async with workspace() as (shell, session):
        assert "origin" in await fail(shell, "cost.record", origin="")
        assert "nonnegative" in await fail(shell, "cost.record", origin=BASE, tokens_in=-1)
        await command(shell, "cost.record", origin=BASE, tokens_in=7)
        assert (await command(shell, "cost.history"))["entries"][0]["tokens_in"] == 7
        assert (await command(shell, "cost.reset"))["deleted"] == 1
        assert (await command(shell, "cost"))["summary"] == []


@pytest.mark.asyncio
async def test_research_errors_surface(workspace):
    async with workspace() as (shell, session):
        assert "topic" in await fail(shell, "research.plan", topic="")
        assert "not found" in await fail(shell, "research.checkpoint", plan_id="ghost", url=BASE)
        assert (await command(shell, "research.track", plan_id="ghost", finding={}))["tracked"] is False
        assert (await command(shell, "research.delete", plan_id="ghost"))["deleted"] is False
        assert "not found" in (await command(shell, "research.resume", plan_id="ghost"))["error"]


def test_phase5_modules_reject_storeless_calls():
    from webresearch import cost, research, sdk

    with pytest.raises(ValueError):
        cost.record_cost(None, "https://x.test")
    with pytest.raises(ValueError):
        cost.get_cost_summary(None)
    with pytest.raises(ValueError):
        research.create_plan(None, "t", [])
    with pytest.raises(ValueError):
        sdk.list_sdk_endpoints(None)
    with pytest.raises(ValueError):
        sdk.remove_sdk_endpoint(None, "x")


def test_sdk_compile_requires_attached_ledger():
    import asyncio

    from webresearch.sdk import compile_sdk_from_ledger

    async def run():
        async with httpx.AsyncClient(transport=httpx.MockTransport(lambda r: httpx.Response(200))) as client:
            s = Session(client, "no-shell")
            with pytest.raises(ValueError, match="NetworkLedger"):
                compile_sdk_from_ledger(s)
            await s.close()

    asyncio.run(run())


# ------------------------------------------------------- contract


@pytest.mark.asyncio
async def test_contract_assert_real_dom(workspace):
    async with workspace() as (shell, session):
        await command(shell, "open", url=BASE + "/")
        res = await command(shell, "contract.assert", assertions=[
            {"name": "search button", "condition": "has_button", "expected": "Search"},
            {"name": "next link", "condition": "has_link", "expected": "Next page"},
            {"name": "q field", "condition": "has_form_field", "expected": "q"},
            {"name": "post target", "condition": "button_posts_to", "expected": BASE + "/submit"},
            {"name": "form target", "condition": "form_submits_to", "expected": BASE + "/submit"},
            {"name": "url", "condition": "url_matches", "expected": "cmd5.test"},
            {"name": "text input", "condition": "has_input_type", "expected": "text"},
        ])
        assert res["passed"] is True, res
        # case-insensitive method: the fixture uses method="post"
        post = next(r for r in res["assertions"] if r["condition"] == "button_posts_to")
        assert post["actual"]["matches"][0]["method"] == "POST"
        assert "q" in post["actual"]["matches"][0]["fields"]

        neg = await command(shell, "contract.assert", assertions=[
            {"condition": "has_button", "expected": "Go"},  # exists
            {"condition": "has_button", "expected": "Absent"},
            {"condition": "button_posts_to", "expected": BASE + "/nowhere"},
        ])
        assert neg["failed_count"] == 2
        assert neg["assertions"][0]["passed"] is True
        assert "assertions must be a JSON array" in await fail(shell, "contract.assert", assertions={"bad": 1})


@pytest.mark.asyncio
async def test_contract_button_label_priority(workspace):
    html = """<html><body>
    <button id="b1" aria-label="ARIA LABEL">Visible Text</button>
    <input type="submit" id="b2" value="Submit Value">
    <div role="button" id="b3" title="Title Label"></div>
    </body></html>"""
    async with workspace({BASE + "/labels": html}) as (shell, session):
        await command(shell, "open", url=BASE + "/labels", js="never")
        res = await command(shell, "contract.assert", assertions=[
            {"condition": "has_button", "expected": "Visible Text"},   # visible wins over aria
            {"condition": "has_button", "expected": "Submit Value"},   # input value
            {"condition": "has_button", "expected": "Title Label"},    # role=button title
        ])
        assert res["passed"] is True, res
        wrong = await command(shell, "contract.assert", assertions=[
            {"condition": "has_button", "expected": "ARIA LABEL"},  # shadowed by visible text
            {"condition": "has_button", "expected": "b1"},          # id is last resort, label exists
        ])
        assert wrong["failed_count"] == 2


# ------------------------------------------------------- step / attestation arms


@pytest.mark.asyncio
async def test_step_noop_and_reset(workspace):
    async with workspace() as (shell, session):
        await command(shell, "open", url=BASE + "/")
        noop = await command(shell, "step")
        assert noop["reward_events"][0]["kind"] == "noop"
        assert noop["observation"]["actions_after"]
        assert noop["delta"]["stable_after"] == noop["delta"]["stable_before"]
        reset = await command(shell, "step.reset", url=BASE + "/next")
        assert "next" in reset["url"]
        assert "url" in await fail(shell, "step.reset")


@pytest.mark.asyncio
async def test_attestation_arms_and_psta(workspace):
    async with workspace() as (shell, session):
        await command(shell, "open", url=BASE + "/")
        insp = await command(shell, "attestation.inspect")
        assert insp["status"] == "clean"
        assert insp["layers"]["layer2_runtime"]["probe"] == "ok"
        hs = await command(shell, "attestation.handshake")
        assert hs["checkpoint_saved"] is True
        resumed = await command(shell, "attestation.resume",
                                checkpoint_id=hs["checkpoint_id"], cookies={"datadome": "DD_VAL"})
        assert resumed["clearance"] == "ingested_unverified"
        assert resumed["ingested_cookie_names"] == ["datadome"]
        assert "DD_VAL" not in json.dumps(resumed)
        assert "no active human handshake" in await fail(shell, "attestation.resume")

        pst = await command(shell, "psta.register", token="TOK", origin=BASE)
        assert pst["bound"] is True
        rules = getattr(session.client, "_dosh_network_rules", [])
        assert any(r["id"] == pst["network_rule_id"] and r["action"] == "header" for r in rules)
        assert "must not be empty" in await fail(shell, "psta.register", token="")


# ------------------------------------------------------- read diff validation


@pytest.mark.asyncio
async def test_read_diff_argument_validation(workspace):
    async with workspace() as (shell, session):
        await command(shell, "open", url=BASE + "/")
        assert "diff must be boolean" in await fail(shell, "read", diff="yes")
        assert "since_hashes" in await fail(shell, "read", since_hashes="not-a-list")
        out = await command(shell, "read", diff=True)
        assert "diff" in out and "cursor" in out["diff"]


# ------------------------------------------------------- caps truthfulness


@pytest.mark.asyncio
async def test_caps_truthful_available_and_gaps(workspace):
    caps_html = """<html><body><canvas id="c"></canvas>
    <script type="application/wasm"></script>
    <video controls></video><div contenteditable="true">e</div></body></html>"""
    async with workspace({BASE + "/caps": caps_html}) as (shell, session):
        await command(shell, "open", url=BASE + "/caps")
        manifest = await command(shell, "caps")
        blob = json.dumps(manifest)
        # The audited false claims are gone.
        for false_claim in ("no raster output", "interpreter not implemented",
                            "constructors inert", "simulated, not executed",
                            "block-flow approximation"):
            assert false_claim not in blob, false_claim
        unavailable = {i["capability"] for i in manifest["page_unavailable"]}
        assert "canvas pixels" not in unavailable
        assert "media playback/raster" in unavailable
        # Doc-drift fix: caret/selection EXISTS (L7) — it is reported
        # AVAILABLE; the honest residual gap is caret geometry + rich text.
        assert "caret/selection in editors" not in unavailable
        assert "caret geometry + rich text in editors" in unavailable
        available_caps = {i["capability"] for i in manifest["page_available"]}
        assert "caret/selection in editors" in available_caps
        # wasm: scoped honestly to script tags, JS API reported available
        wasm_entry = next(i for i in manifest["page_unavailable"] if i["capability"] == "wasm execution")
        assert "application/wasm" in wasm_entry["reason"]
        assert "WebAssembly JS API" in wasm_entry["reason"]
        available = {i["capability"] for i in manifest["page_available"]}
        assert any("canvas 2d" in c for c in available)
        assert any("WebAssembly JS API" in c for c in available)
        engine_available = " ".join(i["capability"] for i in manifest["engine_available"])
        assert "floats" in engine_available and "sticky" in engine_available and "flex-wrap" in engine_available
        assert "workers (W1)" in engine_available
        assert "service worker execution (W2)" in engine_available
        assert len(manifest["engine_gaps"]) >= 6
        for gap in manifest["engine_gaps"]:
            assert gap["capability"] and gap["reason"]


# ------------------------------------------------------- tools/dispatch/mcp unification


def test_mcp_tools_derived_from_tools_py():
    from webresearch import mcp
    from webresearch.tools import MCP_EXTRA_TOOLS, TOOLS

    shared_names = {t["function"]["name"] for t in TOOLS}
    extra_names = {t["function"]["name"] for t in MCP_EXTRA_TOOLS}
    mcp_names = {t["name"] for t in mcp.TOOLS}
    assert mcp_names == shared_names | extra_names
    # Every shared tool's MCP schema is the tools.py schema (+ session_id).
    by_name = {t["name"]: t for t in mcp.TOOLS}
    for t in TOOLS:
        fn = t["function"]
        schema = by_name[fn["name"]]["inputSchema"]
        for prop, spec in fn["parameters"]["properties"].items():
            if prop == "session_id":
                continue  # deliberately normalized to the shared-session semantics
            assert schema["properties"][prop] == spec, fn["name"]
        assert "session_id" in schema["properties"]
        assert "shared session" in schema["properties"]["session_id"]["description"]
        assert "session_id" not in (schema.get("required") or [])


def test_dispatch_covers_every_shared_tool():
    import asyncio

    from webresearch import dispatch
    from webresearch.tools import tool_names

    async def run():
        browser = dispatch.Browser()
        session = await browser.create()
        try:
            for name in tool_names():
                try:
                    # Missing required args must fail with an argument error,
                    # NEVER "unknown tool" — that is the drift signature.
                    await dispatch.invoke(session.client, browser, name, {})
                except (KeyError, ValueError, TypeError) as exc:
                    assert "unknown tool" not in str(exc), name
                except Exception as exc:
                    assert "unknown tool" not in str(exc), name
        finally:
            await browser.close_all()

    asyncio.run(run())


def test_browser_search_accepts_q_and_query_and_full_engine_enum(monkeypatch):
    import asyncio

    from webresearch import dispatch

    seen = []

    async def fake_search(query, *, client, max_hits=8, engine="auto"):
        seen.append((query, engine))
        return {"query": query, "engine": engine}

    monkeypatch.setattr(dispatch, "web_search", fake_search)

    async def run():
        browser = dispatch.Browser()
        async with httpx.AsyncClient(transport=httpx.MockTransport(lambda r: httpx.Response(200))) as http:
            try:
                await dispatch.invoke(http, browser, "browser_search", {"q": "one", "engine": "bing"})
                await dispatch.invoke(http, browser, "browser_search", {"query": "two", "engine": "yahoo"})
                await dispatch.invoke(http, browser, "browser_search", {"q": "three", "engine": "lite"})
                await dispatch.invoke(http, browser, "browser_search", {"q": "four", "engine": "bogus"})
            finally:
                await browser.close_all()

    asyncio.run(run())
    assert seen == [("one", "bing"), ("two", "yahoo"), ("three", "lite"), ("four", "auto")]


def test_search_engine_enum_matches_implementation():
    from webresearch.tools import TOOLS

    search = next(t["function"] for t in TOOLS if t["function"]["name"] == "browser_search")
    enum = set(search["parameters"]["properties"]["engine"]["enum"])
    assert enum == {"auto", "google", "bing", "ddg", "yahoo", "lite"}


@pytest.mark.asyncio
async def test_mcp_shared_tools_route_through_dispatch(workspace, monkeypatch):
    from webresearch import mcp

    server = mcp.McpServer()
    async with workspace() as (shell, session):
        # Adopt the fixture session as the MCP shared session.
        server.session = session
        server.browser.sessions[session.id] = session
        await command(shell, "open", url=BASE + "/")
        result = await server.handle_call_tool("browser_query", {"term": "ready"})
        assert "content" in result
        assert "ready" in result["content"][0]["text"]
        # q alias works through the MCP surface too.
        called = {}

        async def fake_search(query, *, client, max_hits=8, engine="auto"):
            called["q"] = query
            from webresearch.types import SearchResult
            return SearchResult(query=query, engine=engine, hits=[], view=f"SEARCH: {query}")

        monkeypatch.setattr("webresearch.dispatch.web_search", fake_search)
        res2 = await server.handle_call_tool("browser_search", {"q": "hello"})
        assert called["q"] == "hello"
        assert "SEARCH: hello" in res2["content"][0]["text"]
        await server.browser.close_all()


# ------------------------------------------------------- video arms honest absence


@pytest.mark.asyncio
async def test_video_arms_registered_and_honest(workspace, monkeypatch):
    async with workspace() as (shell, session):
        monkeypatch.setattr("webresearch.video._ytdlp_version", lambda: "")
        tr = await command(shell, "video.transcript", url="https://example.com/watch/x")
        assert tr["verified"] is False and "yt-dlp" in tr["error"]
        ao = await command(shell, "video.audio_only", url="https://example.com/watch/x")
        assert ao["verified"] is False and "yt-dlp" in ao["error"]
        assert "urls" in await fail(shell, "video.sweep", urls=[])
        sw = await command(shell, "video.sweep", urls=["https://netmirror.to/x"])
        assert sw["refused"] == 1 and sw["persisted"] is True
