"""Model Context Protocol (MCP) Server for dosh-browser.

Exposes dosh-browser tools over standard stdio JSON-RPC 2.0 so any AI agent
(Claude Desktop, Cursor, Antigravity IDE, OpenCode) can use dosh-browser as
its primary web navigation engine.
"""

from __future__ import annotations

import asyncio
import json
import os
import sys
from typing import Any

from webresearch.session import Browser, Session

# The MCP revisions this server implements. initialize ECHOES the client's
# requested revision when it is one of these and otherwise answers with the
# newest supported one, per the spec: a client must disconnect when the
# server answers with a revision the client does not implement, so a fixed
# 2024-11-05 broke the handshake for every newer client.
MCP_PROTOCOL_SUPPORTED = ("2024-11-05", "2025-03-26", "2025-06-18")
MCP_PROTOCOL_VERSION = MCP_PROTOCOL_SUPPORTED[-1]


def negotiate_protocol_version(requested):
    """The client's own revision when supported, else the newest we implement."""
    if requested in MCP_PROTOCOL_SUPPORTED:
        return requested
    return MCP_PROTOCOL_VERSION

from copy import deepcopy

from webresearch import dispatch
from webresearch.tools import MCP_EXTRA_TOOLS, TOOLS as AGENT_TOOLS, tool_names

# Single schema source of truth: tools.py. The MCP list is DERIVED from the
# shared agent surface plus the MCP-only extras (one shared session server),
# converted from OpenAI function shape to MCP inputSchema shape. No hand
# copies — the re-audit found 15 tools drifting between the two lists.
def _to_mcp_tool(fn: dict) -> dict:
    return {
        "name": fn["name"],
        "description": fn["description"],
        "inputSchema": deepcopy(fn.get("parameters") or {"type": "object", "properties": {}}),
    }


TOOLS = [_to_mcp_tool(t["function"]) for t in AGENT_TOOLS]
TOOLS += [_to_mcp_tool(t["function"]) for t in MCP_EXTRA_TOOLS]

# The shared agent surface routes through dispatch (one implementation).
_SHARED_TOOL_NAMES = frozenset(tool_names())

# session_id uniformity: the server hosts one shared session, so the
# parameter is accepted EVERYWHERE (an agent passing "default" to any tool
# works), never required, and never changes which session a call addresses.
_SESSION_ID_PROP = {
    "type": "string",
    "description": (
        "Optional session label. This server hosts one shared session; "
        "any value addresses it and 'default' works everywhere."
    ),
}
for _tool in TOOLS:
    _schema = _tool.setdefault("inputSchema", {"type": "object", "properties": {}})
    _props = _schema.setdefault("properties", {})
    _props["session_id"] = dict(_SESSION_ID_PROP)
    _req = _schema.get("required") or []
    _schema["required"] = [r for r in _req if r != "session_id"]


def _result_text(result: Any) -> str:
    """Render a dispatch result for MCP text content: Page/SearchResult/
    CaptchaReport views, pydantic models as JSON, plain structures as JSON."""
    if isinstance(result, str):
        return result
    view = getattr(result, "view", None)
    if isinstance(view, str):
        return view
    code = getattr(result, "code", None)
    if isinstance(code, str):
        return code
    dump = getattr(result, "model_dump_json", None)
    if callable(dump):
        return dump(indent=2)
    return json.dumps(result, indent=2, ensure_ascii=False, default=str)

def estimate_tokens(text: str) -> int:
    """Accurate token estimate (~4 characters per token)."""
    if not text:
        return 0
    return max(1, (len(text) + 3) // 4)


class McpServer:
    """Stdio JSON-RPC 2.0 Model Context Protocol Server.

    When the Loom daemon is running (socket at ~/.dosh/loom.sock), connects to it
    and forwards tool calls through the daemon. This allows the MCP process to
    die/restart while the browser session lives in the daemon.

    Falls back to in-process session management when the daemon is not available.
    """

    def __init__(self, loom_socket_path: str | None = None) -> None:
        self.browser = Browser()
        self.session: Session | None = None
        self.total_tokens_burned: int = 0
        self.total_tool_calls: int = 0
        # Loom daemon client (used when daemon is running)
        self._loom_client = None
        self._loom_socket_path = loom_socket_path

    async def _ensure_loom_client(self):
        """Initialize Loom client if daemon is running."""
        if self._loom_client is None:
            from webresearch.mcp_daemon_client import LoomClient
            self._loom_client = LoomClient(self._loom_socket_path)
            connected = await self._loom_client.connect()
            if not connected:
                self._loom_client = None  # daemon not available

    async def _get_session(self) -> Session:
        """Get session via Loom daemon (if running) or in-process fallback."""
        await self._ensure_loom_client()
        if self._loom_client is not None:
            # Daemon is running — session is managed by daemon
            return None  # session methods will use _loom_client.call_tool
        if self.session is None:
            profile_name = os.environ.get("WR_PROFILE", "default")
            self.session = await self.browser.create(profile=profile_name)
            # Opt-in persistent session: if WR_SESSION_DB is set, the shell's
            # store is backed by that SQLite file. Restore the most recent
            # checkpoint so DOM/storage/cookies/history survive a process
            # restart (the live VM realm is honestly NOT restored — see the
            # checkpoint/restore contract in shell.py).
            store = self.session.shell.store
            if store.persistent:
                try:
                    rows = store.list_checkpoints()
                except Exception:
                    rows = []
                if rows:
                    try:
                        await self.session.shell.execute("restore", {"id": rows[0]["id"]})
                    except Exception:
                        pass
        return self.session

    async def _maybe_checkpoint(self, session: Session) -> None:
        """Auto-checkpoint after a navigation when persistence is opted in."""
        store = session.shell.store
        if not store.persistent:
            return
        try:
            await session.shell.execute("checkpoint", {})
        except Exception:
            pass

    async def _handle_via_loom(self, name: str, args: dict[str, Any]) -> dict[str, Any]:
        """Handle a tool call by routing through the Loom daemon."""
        # Map MCP tool names to shell commands
        command_map = {
            "browser_shell": lambda: self._loom_client.call_tool(args["command"], args.get("arguments", {})),
            "browser_search": lambda: self._loom_client.call_tool("search", {"query": args.get("query") or args.get("q") or "", "engine": args.get("engine", "auto")}),
            "browser_images": lambda: self._loom_client.call_tool("search_images", {"query": args.get("query") or args.get("q") or "", "engine": args.get("engine", "auto"), "max_hits": int(args.get("max_hits", 8))}),
            "browser_navigate": lambda: self._loom_client.call_tool("open", {"url": args.get("url", ""), "js": args.get("js", "auto"), "max_chars": int(args.get("max_chars", 8000))}),
            "browser_click": lambda: self._loom_client.call_tool("act", {"ref": args.get("ref", "")}),
            "browser_type": lambda: self._loom_client.call_tool("act", {"ref": args.get("ref", ""), "text": args.get("text", "")}),
            "browser_query": lambda: self._loom_client.call_tool("query", {"term": args.get("term", ""), "limit": int(args.get("limit", 40))}),
            "browser_slice": lambda: self._loom_client.call_tool("read", {"offset": int(args.get("offset", 0)), "limit": int(args.get("limit", 50))}),
            "browser_read": lambda: self._loom_client.call_tool("read", {"offset": int(args.get("offset", 0)), "limit": int(args.get("limit", 50)), "max_chars": int(args.get("max_chars", 8000))}),
            "browser_actions": lambda: self._loom_client.call_tool("actions", {"offset": int(args.get("offset", 0)), "limit": int(args.get("limit", 100))}),
            "browser_status": lambda: self._loom_client.call_tool("status", {}),
            "browser_history": lambda: self._loom_client.call_tool("history", {}),
            "browser_cookies": lambda: self._loom_client.call_tool("cookies", {}),
            "browser_checkpoint": lambda: self._loom_client.call_tool("checkpoint", {"id": args.get("id")}),
            "browser_restore": lambda: self._loom_client.call_tool("restore", {"id": args.get("id", "")}),
            "browser_tabs": lambda: self._loom_client.call_tool("tabs", {"id": args.get("id")} if "id" in args else {}),
            "browser_wait": lambda: self._loom_client.call_tool("wait", args),
            # Shared agent tools with real shell equivalents on the daemon.
            "browser_goto": lambda: self._loom_client.call_tool("open", {"url": args.get("url", ""), "js": args.get("js", "auto")}),
            "browser_act": lambda: self._loom_client.call_tool("act", {"ref": args.get("ref", ""), "text": args.get("text", ""), "dx": args.get("dx"), "dy": args.get("dy")}),
            "browser_back": lambda: self._loom_client.call_tool("history", {"move": -1}),
            "browser_frames": lambda: self._loom_client.call_tool("frames", {}),
            "browser_get_video": lambda: self._loom_client.call_tool("video", {"url": args.get("url", ""), "dest_dir": args.get("dest_dir"), "format": args.get("format"), "use_session": bool(args.get("use_session", True))}),
            "browser_video_transcript": lambda: self._loom_client.call_tool("video.transcript", {"url": args.get("url", ""), "langs": args.get("langs", "en.*"), "dest_dir": args.get("dest_dir")}),
            "browser_video_audio_only": lambda: self._loom_client.call_tool("video.audio_only", {"url": args.get("url", ""), "dest_dir": args.get("dest_dir")}),
            "browser_video_sweep": lambda: self._loom_client.call_tool("video.sweep", {"urls": args.get("urls", []), "max_bytes": args.get("max_bytes"), "total_max_bytes": args.get("total_max_bytes")}),
        }

        handler = command_map.get(name)
        if handler is None:
            return self._format_result(json.dumps({
                "ok": False,
                "error": (
                    f"tool '{name}' has no Loom-daemon shell mapping; the daemon path exposes "
                    "shell-equivalent commands only. Run the MCP server in-process (no daemon) "
                    "for the full shared tool surface."
                ),
            }))

        try:
            result = await handler()
            formatted = self._format_result(json.dumps(result, ensure_ascii=False))
            if not result.get("ok", True):
                formatted["isError"] = True
            return formatted
        except Exception as e:
            return self._format_result(json.dumps({"ok": False, "error": str(e)}))

    def _format_result(self, text: str) -> dict[str, Any]:
        self.total_tool_calls += 1
        burned = estimate_tokens(text)
        self.total_tokens_burned += burned
        # Accounting rides at the TOP of the result: MCP clients truncate long
        # results from the tail, and a footer at the end vanished exactly for
        # the biggest calls — so per-call numbers summed by an agent
        # undercounted the session total by the truncated calls' burn.
        header = (
            f"[tokens: ~{burned:,} this call ({len(text):,} chars) | "
            f"session total: ~{self.total_tokens_burned:,} over {self.total_tool_calls} call(s)]\n"
        )
        return {
            "content": [{"type": "text", "text": header + text}],
            "_meta": {
                "tokens": burned,
                "session_total_tokens": self.total_tokens_burned,
                "chars": len(text),
                "tool_calls": self.total_tool_calls,
            },
        }

    async def handle_call_tool(self, name: str, args: dict[str, Any]) -> dict[str, Any]:
        # If Loom daemon is available, route through it
        if self._loom_client is not None:
            return await self._handle_via_loom(name, args)

        session = await self._get_session()

        if name == "browser_shell":
            result = await session.shell.execute(args["command"], args.get("arguments"))
            formatted = self._format_result(json.dumps(result, ensure_ascii=False))
            if not result["ok"]:
                formatted["isError"] = True
            return formatted

        # ---- MCP-only convenience tools (this server hosts one session) ----
        if name == "browser_navigate":
            url = args.get("url", "")
            js = args.get("js", "auto")
            max_chars = int(args.get("max_chars", 8000))
            page = await session.goto(url, js=js, max_chars=max_chars)
            await self._maybe_checkpoint(session)
            return self._format_result(page.view)

        if name == "browser_acd":
            if session.page is None or session.page.acd is None:
                return self._format_result(json.dumps({"error": "no ACD for the current page"}))
            return self._format_result(json.dumps(session.page.acd.model_dump(), indent=2))

        if name == "browser_tabs":
            action = args.get("action", "list")
            if action == "list":
                return self._format_result(json.dumps(session.tabs, indent=2))
            elif action == "new":
                tid = session.new_tab()
                url = args.get("url")
                if url:
                    page = await session.goto(url)
                    return self._format_result(f"Created tab {tid}\n{page.view}")
                return self._format_result(f"Created blank tab {tid}")
            elif action == "switch":
                tid = args.get("tab_id", "")
                page = session.switch_tab(tid)
                view = page.view if page else f"Switched to {tid} (empty)"
                return self._format_result(view)
            elif action == "close":
                tid = args.get("tab_id", "")
                session.close_tab(tid)
                return self._format_result(f"Closed tab {tid}")
            raise ValueError(f"unknown tab action: {action}")

        if name == "browser_tls_proceed":
            try:
                host = args["host"]
            except KeyError:
                return self._format_result("browser_tls_proceed failed: host is required")
            from webresearch.engine.tls_policy import add_proceed_host, decision_for_host
            add_proceed_host(host)
            decision = decision_for_host(host, "untrusted-chain")
            return self._format_result(json.dumps({
                "host": host,
                "decision": decision,
                "status": "allowlisted — next navigation will proceed past overridable TLS errors",
            }, indent=2))

        if name == "browser_solve_recaptcha":
            max_rounds = int(args.get("max_rounds", 8))
            try:
                token = await session.solve_recaptcha_v2(max_rounds=max_rounds)
                return self._format_result(
                    f"RECAPTCHA SOLVED: g-recaptcha-response obtained ({len(token)} chars). "
                    "The token is staged on the session's captcha report; submit the form "
                    "to see whether the site accepts it. "
                    f"Current page: {session.url}"
                )
            except ValueError as exc:
                return self._format_result(f"browser_solve_recaptcha failed: {exc}")

        if name == "browser_add_captcha_token":
            token = args.get("token", "")
            provider = args.get("provider", "datadome")
            if provider == "datadome":
                session.client.cookies.set("_datadome", token, domain=".tripadvisor.com")
                return self._format_result(f"Added datadome token. Retry with: session.goto('{session.url}')")
            elif provider == "recaptcha":
                session.client.cookies.set("g-recaptcha-response", token, domain=".tripadvisor.com")
                return self._format_result(f"Added recaptcha token. Retry with: session.goto('{session.url}')")
            else:
                return self._format_result(f"Token added for {provider}. Try retrying navigation.")

        if name == "browser_stealth":
            if "enabled" in args and args["enabled"] is not None:
                enabled = bool(args["enabled"])
                session.set_stealth(enabled)
                status = "enabled" if enabled else "disabled"
                msg = f"Stealth mode {status}. {'Biological Bézier trajectories and typing cadences active.' if enabled else 'Fast execution mode active.'}"
                return self._format_result(msg)
            status = "enabled" if session.stealth else "disabled"
            return self._format_result(f"Stealth mode is currently {status}.")

        if name == "browser_token_usage":
            prof_name = session.profile.name if hasattr(session.profile, "name") else (session.profile or "default")
            report = (
                f"Session Token Usage Summary:\n"
                f"- Total Tool Calls: {self.total_tool_calls}\n"
                f"- Cumulative Tokens Burned: ~{self.total_tokens_burned:,} tokens\n"
                f"- Reconciliation: every accounted call prints its own burn in its "
                f"result header; the sum of all call headers equals this cumulative "
                f"total. No call is counted without a printed number.\n"
                f"- Current Page: {session.url or 'blank'}\n"
                f"- Profile: {prof_name}"
            )
            return self._format_result(report)

        # ---- Shared agent surface: ONE implementation via dispatch ----
        # tools.py defines the schema; dispatch.invoke executes it; this
        # server only injects its shared session id and renders the result.
        if name in _SHARED_TOOL_NAMES:
            call_args = dict(args)
            call_args["session_id"] = session.id
            try:
                result = await dispatch.invoke(session.client, self.browser, name, call_args)
            except (KeyError, ValueError, TypeError) as exc:
                formatted = self._format_result(f"{name} failed: {exc}")
                formatted["isError"] = True
                return formatted
            if name == "browser_goto":
                await self._maybe_checkpoint(session)
            return self._format_result(_result_text(result))

        raise ValueError(f"unknown tool: {name}")

    async def run_stdio(self) -> None:
        reader = asyncio.StreamReader()
        protocol = asyncio.StreamReaderProtocol(reader)
        await asyncio.get_running_loop().connect_read_pipe(lambda: protocol, sys.stdin)

        while True:
            line = await reader.readline()
            if not line:
                break
            raw = line.decode("utf-8").strip()
            if not raw:
                continue
            try:
                msg = json.loads(raw)
            except Exception:
                continue

            msg_id = msg.get("id")
            method = msg.get("method")
            params = msg.get("params") or {}

            if method == "initialize":
                resp = {
                    "jsonrpc": "2.0",
                    "id": msg_id,
                    "result": {
                        "protocolVersion": negotiate_protocol_version(
                            params.get("protocolVersion")
                        ),
                        "capabilities": {"tools": {}},
                        "serverInfo": {"name": "dosh-browser", "version": "0.3.0"},
                    },
                }
                self._send(resp)

            elif method == "notifications/initialized":
                pass

            elif method == "tools/list":
                resp = {
                    "jsonrpc": "2.0",
                    "id": msg_id,
                    "result": {"tools": TOOLS},
                }
                self._send(resp)

            elif method == "tools/call":
                name = params.get("name", "")
                arguments = params.get("arguments") or {}
                try:
                    result = await self.handle_call_tool(name, arguments)
                    resp = {"jsonrpc": "2.0", "id": msg_id, "result": result}
                except Exception as e:
                    err_msg = f"Error executing {name}: {e}"
                    err_result = self._format_result(err_msg)
                    err_result["isError"] = True
                    resp = {"jsonrpc": "2.0", "id": msg_id, "result": err_result}
                self._send(resp)

            elif msg_id is not None:
                resp = {
                    "jsonrpc": "2.0",
                    "id": msg_id,
                    "error": {"code": -32601, "message": f"Method not found: {method}"},
                }
                self._send(resp)

    def _send(self, data: dict[str, Any]) -> None:
        out = json.dumps(data) + "\n"
        sys.stdout.write(out)
        sys.stdout.flush()


def run_mcp_server() -> None:
    server = McpServer()
    asyncio.run(server.run_stdio())


if __name__ == "__main__":
    run_mcp_server()
