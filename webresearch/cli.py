from __future__ import annotations

import argparse
import asyncio
import os
import sys

from webresearch.fetch import make_client
from webresearch.read import captcha_code, read
from webresearch.search import search, search_images


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(
        prog="webresearch",
        description="LLM-native browser. doshgentv8 V8 mini-DOM, not Chromium.",
    )
    sub = parser.add_subparsers(dest="cmd", required=True)

    serve = sub.add_parser("serve", help="HTTP API + OpenAPI at /docs")
    serve.add_argument("--host", default="127.0.0.1")
    serve.add_argument("--port", type=int, default=4747)
    serve.add_argument("--daemon", action="store_true",
                       help="Run as Dosh Loom session daemon (Unix socket, persistent sessions)")
    serve.add_argument("--socket-path", default=None,
                       help="Unix socket path for daemon mode (default: ~/.dosh/loom.sock)")
    serve.add_argument("--max-live", type=int, default=8,
                       help="Max live sessions in daemon mode (default: 8)")
    serve.add_argument("--ttl", type=float, default=1800.0,
                       help="Session TTL in seconds for daemon mode (default: 1800)")

    read_cmd = sub.add_parser("read", help="Open a URL as an LLM page model")
    read_cmd.add_argument("url")
    read_cmd.add_argument("--json", action="store_true")
    read_cmd.add_argument("--max-chars", type=int, default=8000)
    read_cmd.add_argument("--js", choices=["auto", "always", "never"], default="auto")

    search_cmd = sub.add_parser("search", help="Web search with waterfall fallback (Google -> Bing -> DuckDuckGo -> Yahoo)")
    search_cmd.add_argument("query")
    search_cmd.add_argument("--json", action="store_true")
    search_cmd.add_argument("--engine", choices=["auto", "google", "bing", "ddg", "yahoo", "lite"], default="auto")

    images_cmd = sub.add_parser("images", help="Image search over HTTP, no Chromium (brave -> bing -> ddg -> google)")
    images_cmd.add_argument("query")
    images_cmd.add_argument("--json", action="store_true")
    images_cmd.add_argument("--engine", choices=["auto", "brave", "bing-images", "ddg-images", "google-images"], default="auto")
    images_cmd.add_argument("--max-hits", type=int, default=8)

    captcha_cmd = sub.add_parser(
        "captcha",
        help="Inspect challenge frames, controls, tiles, and sprite metadata",
    )
    captcha_cmd.add_argument("url")
    captcha_cmd.add_argument("--json", action="store_true")
    captcha_cmd.add_argument("--code", action="store_true", help="Dump widget/iframe HTML")
    captcha_cmd.add_argument("--js", choices=["auto", "always", "never"], default="auto")

    ask_cmd = sub.add_parser("ask", help="Let an LLM browse with these tools")
    ask_cmd.add_argument("prompt")
    ask_cmd.add_argument(
        "--model",
        default="glm",
        help="glm (GLM-4.7-Flash, default) | mercury | auto (fail over on rate limits)",
    )
    ask_cmd.add_argument("--json", action="store_true")
    ask_cmd.add_argument("--max-rounds", type=int, default=8)
    ask_cmd.add_argument("--think", action="store_true", help="Enable model reasoning (slower)")
    ask_cmd.add_argument("--quiet", action="store_true", help="Hide tool-call progress")

    models_cmd = sub.add_parser("models", help="List configured LLMs and ping them")
    models_cmd.add_argument("--json", action="store_true")
    models_cmd.add_argument("--ping", action="store_true", help="Send a live test request")

    sub.add_parser("mcp", help="Run Model Context Protocol (MCP) server over stdio")

    shell_cmd = sub.add_parser("shell", help="Agent-native browser terminal (JSON commands, not an OS shell)")
    shell_cmd.add_argument("--database", help="Opt-in SQLite workspace for persistent skills and evidence")
    shell_cmd.add_argument("-c", "--command", action="append", help="Execute command then exit; repeat for a sequence")

    profile_cmd = sub.add_parser("profile", help="Manage persistent profiles and cookies")
    p_sub = profile_cmd.add_subparsers(dest="action", required=True)
    p_sub.add_parser("list", help="List available profiles")
    p_import = p_sub.add_parser("import", help="Import cookies from cookies.txt (Netscape format)")
    p_import.add_argument("file", help="Path to cookies.txt file")
    p_import.add_argument("--name", default="default", help="Profile name")
    p_export = p_sub.add_parser("export", help="Export cookies in cookies.txt format")
    p_export.add_argument("--name", default="default", help="Profile name")
    p_clear = p_sub.add_parser("clear", help="Clear cookies in profile")
    p_clear.add_argument("--name", default="default", help="Profile name")

    # Phase 3: CLI thin-client commands for Dosh Loom daemon
    attach_cmd = sub.add_parser("attach", help="Attach to a specific session in the Dosh Loom daemon")
    attach_cmd.add_argument("session_id", help="Session ID to attach to")
    
    sub.add_parser("sessions", help="List all live and evicted sessions in the Dosh Loom daemon")
    
    journal_cmd = sub.add_parser("journal", help="View event journal entries")
    journal_cmd.add_argument("--session", help="Filter by session ID")

    args = parser.parse_args(argv)

    if args.cmd == "shell":
        from webresearch.shell import run_terminal

        try:
            asyncio.run(run_terminal(args.database, args.command))
        except KeyboardInterrupt:
            print("cancelled", file=sys.stderr)
        return

    if args.cmd == "mcp":
        from webresearch.mcp import run_mcp_server

        run_mcp_server()
        return

    if args.cmd == "profile":
        from webresearch.profile import Profile, list_profiles

        if args.action == "list":
            profiles = list_profiles()
            if not profiles:
                print("No profiles found (default directory ~/.dosh-browser/profiles)")
            else:
                for p in profiles:
                    print(f"- {p}")
            return
        prof = Profile(name=args.name)
        if args.action == "import":
            with open(args.file, "r", encoding="utf-8") as f:
                count = prof.import_netscape(f.read())
            print(f"Imported {count} cookies into profile '{args.name}'")
            return
        if args.action == "export":
            print(prof.export_netscape())
            return
        if args.action == "clear":
            prof.clear()
            print(f"Cleared cookies in profile '{args.name}'")
            return

    # Phase 3: CLI thin-client commands for Dosh Loom daemon
    if args.cmd == "attach":
        import json
        import socket
        SOCKET_PATH = os.path.expanduser('~/.dosh/loom.sock')
        if not os.path.exists(SOCKET_PATH):
            print("Dosh Loom daemon is not running.", file=sys.stderr)
            sys.exit(1)
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
                s.connect(SOCKET_PATH)
                s.sendall(json.dumps({'op': 'attach', 'session_id': args.session_id}).encode() + b'\n')
                response = s.recv(4096).decode().strip()
                print(response)
        except Exception as e:
            print(f"Error: {e}", file=sys.stderr)
            sys.exit(1)
        return

    if args.cmd == "sessions":
        import json
        import socket
        SOCKET_PATH = os.path.expanduser('~/.dosh/loom.sock')
        if not os.path.exists(SOCKET_PATH):
            print("Dosh Loom daemon is not running.", file=sys.stderr)
            sys.exit(1)
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
                s.connect(SOCKET_PATH)
                s.sendall(json.dumps({'op': 'list'}).encode() + b'\n')
                response = s.recv(4096).decode().strip()
                print(response)
        except Exception as e:
            print(f"Error: {e}", file=sys.stderr)
            sys.exit(1)
        return

    if args.cmd == "journal":
        from webresearch.loom_journal import get_journal_entries, get_all_journal_entries
        if args.session:
            entries = get_journal_entries(args.session)
        else:
            entries = get_all_journal_entries()
        
        if not entries:
            print("No journal entries found.")
            return
        
        for entry in entries:
            if args.session:
                # timestamp, kind, payload
                print(f"[{entry[0]}] {entry[1]}: {entry[2]}")
            else:
                # session_id, timestamp, kind, payload
                print(f"[{entry[0]}] [{entry[1]}] {entry[2]}: {entry[3]}")
        return

    if args.cmd == "serve":
        if args.daemon:
            import uvicorn
            from webresearch.loom import LoomDaemon
            
            SOCKET_PATH = args.socket_path or os.path.expanduser('~/.dosh/loom.sock')
            daemon = LoomDaemon(
                socket_path=SOCKET_PATH,
                max_live=args.max_live,
                ttl_seconds=args.ttl,
            )
            print(f"Dosh Loom daemon on {SOCKET_PATH}", file=sys.stderr)
            try:
                asyncio.run(daemon.serve_forever())
            except KeyboardInterrupt:
                print("shutting down", file=sys.stderr)
                asyncio.run(daemon.stop())
            return

        import uvicorn

        # S8: a non-loopback bind without authentication is a loud
        # refusal, never a silent open server. Set WR_API_TOKEN (or
        # WR_TENANT_TOKENS) to serve beyond localhost.
        host = args.host
        import ipaddress as _ipa
        try:
            is_loopback = _ipa.ip_address(host).is_loopback
        except ValueError:
            is_loopback = host in ("localhost",)
        has_auth = bool(
            os.environ.get("WR_API_TOKEN", "").strip()
            or os.environ.get("WR_TENANT_TOKENS", "").strip()
        )
        if not is_loopback and not has_auth:
            print(
                f"refusing to bind {host}: non-loopback serve requires authentication "
                "(set WR_API_TOKEN or WR_TENANT_TOKENS; the loopback default stays tokenless)",
                file=sys.stderr,
            )
            return 1
        uvicorn.run("webresearch.server:app", host=host, port=args.port, reload=False)
        return

    if args.cmd in {"ask", "models"}:
        runner = _run_ask if args.cmd == "ask" else _run_models
        try:
            asyncio.run(runner(args))
        except KeyboardInterrupt:
            print("cancelled", file=sys.stderr)
            sys.exit(130)
        return

    asyncio.run(_run_cli(args))


async def _run_models(args: argparse.Namespace) -> None:
    import json as _json

    from webresearch.agent import LlmError, chat_llm, message_text
    from webresearch.settings import available_models, llm_config

    rows = available_models()
    if args.ping:
        for row in rows:
            if not row["configured"]:
                row["status"] = "no api key"
                continue
            cfg = llm_config(str(row["id"]))
            try:
                raw = await chat_llm(
                    [{"role": "user", "content": "Reply with the single word: pong"}],
                    api_key=cfg["api_key"],
                    base_url=cfg["base_url"],
                    model=cfg["model"],
                    provider=cfg["provider"],
                    tools=None,
                    retries=1,
                    max_tokens=200,
                )
                reply = message_text((raw.get("choices") or [{}])[0].get("message", {}).get("content"))
                row["status"] = f"ok: {reply.strip()[:40]}"
            except LlmError as exc:
                row["status"] = f"unavailable: {exc}"

    if args.json:
        print(_json.dumps(rows, indent=2))
        return
    for row in rows:
        mark = "✓" if row["configured"] else "·"
        line = f"{mark} {row['id']:<16} {row['vendor']:<10} {row['label']}"
        if row.get("status"):
            line += f"\n    {row['status']}"
        print(line)


async def _run_ask(args: argparse.Namespace) -> None:
    from webresearch.agent import LlmError, LlmRateLimitError
    from webresearch.agent import ask as llm_ask

    def on_event(kind: str, payload: dict) -> None:
        if args.quiet or args.json:
            return
        if kind == "tool":
            extra = payload.get("arguments") or {}
            hint = extra.get("q") or extra.get("url") or extra.get("ref") or ""
            print(f"→ {payload.get('name')} {hint}".rstrip(), file=sys.stderr)
        elif kind == "fallback":
            print(f"! {payload['from']} rate limited, switching to {payload['to']}", file=sys.stderr)
        elif kind == "model" and payload.get("tool_calls"):
            print(
                f"· round {payload['round']} ({payload['model']}): "
                f"{payload['tool_calls']} tool call(s)",
                file=sys.stderr,
            )

    try:
        result = await llm_ask(
            args.prompt,
            model=args.model,
            max_rounds=max(1, min(args.max_rounds, 12)),
            thinking=args.think,
            on_event=on_event,
        )
    except ValueError as exc:
        print(str(exc), file=sys.stderr)
        sys.exit(1)
    except LlmRateLimitError as exc:
        print(str(exc), file=sys.stderr)
        sys.exit(2)
    except LlmError as exc:
        print(str(exc), file=sys.stderr)
        sys.exit(1)
    if args.json:
        print(result.model_dump_json(indent=2))
        return
    print(result.answer)
    if not args.quiet:
        print(
            f"\n[Tokens burned for this task: {result.usage.total_tokens:,} "
            f"(prompt: {result.usage.prompt_tokens:,}, completion: {result.usage.completion_tokens:,}) · "
            f"{result.model} · {result.rounds} round(s)]",
            file=sys.stderr,
        )


async def _run_cli(args: argparse.Namespace) -> None:
    async with make_client() as client:
        if args.cmd == "read":
            page = await read(args.url, client=client, max_chars=args.max_chars, js=args.js)
            out = page.model_dump_json(indent=2) if args.json else page.view
            print(out)
            tokens = (len(out) + 3) // 4
            print(f"\n[Tokens burned for this task: ~{tokens:,} tokens ({len(out):,} chars)]", file=sys.stderr)
            return
        if args.cmd == "search":
            result = await search(args.query, client=client, engine=args.engine)
            out = result.model_dump_json(indent=2) if args.json else result.view
            print(out)
            tokens = (len(out) + 3) // 4
            print(f"\n[Tokens burned for this task: ~{tokens:,} tokens ({len(out):,} chars)]", file=sys.stderr)
            return
        if args.cmd == "images":
            result = await search_images(args.query, client=client, engine=args.engine, max_hits=args.max_hits)
            out = result.model_dump_json(indent=2) if args.json else result.view
            print(out)
            tokens = (len(out) + 3) // 4
            print(f"\n[Tokens burned for this task: ~{tokens:,} tokens ({len(out):,} chars)]", file=sys.stderr)
            return
        if args.cmd == "captcha":
            if args.code:
                dump = await captcha_code(args.url, client=client, js=args.js)
                out = dump.model_dump_json(indent=2) if args.json else dump.code
                print(out)
                tokens = (len(out) + 3) // 4
                print(f"\n[Tokens burned for this task: ~{tokens:,} tokens ({len(out):,} chars)]", file=sys.stderr)
                return
            page = await read(args.url, client=client, js=args.js)
            report = page.captcha
            if report is None:
                out = "CAPTCHA: not detected"
            else:
                out = report.model_dump_json(indent=2) if args.json else report.view
            print(out)
            tokens = (len(out) + 3) // 4
            print(f"\n[Tokens burned for this task: ~{tokens:,} tokens ({len(out):,} chars)]", file=sys.stderr)
            return
    sys.exit(1)


if __name__ == "__main__":
    main()
