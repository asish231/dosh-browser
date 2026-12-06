"""Agent command surface over owned browser sessions, not an operating-system shell."""

from __future__ import annotations

import asyncio
import hashlib
import json
import os
import re
import sqlite3
import tempfile
import threading
import time
from collections import deque
from dataclasses import asdict
from pathlib import Path
from typing import TYPE_CHECKING, Any
from urllib.parse import urlsplit

from webresearch.config import js_engine

from webresearch.telemetry import (
    NetworkLedger,
    _redact,
    _url,
    decode_payload_bytes,
)
from webresearch.types import Page

if TYPE_CHECKING:
    from webresearch.session import Session

COMMANDS = {
    "help": "List commands and capability limits.",
    "product": "Which lane is official (rust) vs companion (python), and the active JS engine.",
    "status": "Current session, tab, document, and capture status.",
    "open": "Load url through the normal owned document lifecycle.",
    "actions": "List controls with explicit pagination coverage.",
    "act": "Execute an existing browser action ref, with optional text/dx/dy.",
    "net": "Query network observations: after, limit, pattern.",
    "net.capture": "Enable/disable opt-in redacted JSON/form response bodies: enabled.",
    "net.rule": "Add runtime fetch/XHR block/header/mock rule: action, pattern, options.",
    "net.unrule": "Remove network rule by id.",
    "net.apis": "Catalog discovered background API endpoints for Site-as-SDK replay.",
    "net.stream": "Drain captured SSE events for one observation: id, after.",
    "net.ws": "WebSocket session and frame evidence: action=list|view, session, after.",
    "net.cors": "CORS verdict for one recorded request: id.",
    "net.timing": "Measured transport timing waterfall (TTFB/duration only): pattern.",
    "net.replay": "Return the recorded request contract for one observation: id (secrets redacted).",
    "net.decode": "Decode a captured body: id|data_b64, encoding.",
    "console": "Query captured page logs/errors: after, limit, level.",
    "eval": "Run bounded control-realm JavaScript: source, args, allow_actions=false.",
    "skill.save": "Save source, name, origins, allow_actions=false to the workspace registry.",
    "skill.list": "List saved skills without executing them.",
    "skill.run": "Run name on an allowed origin; mutations require allow_actions=true again.",
    "skill.delete": "Delete a saved skill by name.",
    "skill.update": "Extend or set a skill's warrant expiry: name, expires_in seconds (0 = permanent).",
    "db": "Read-only SQL over skills and snapshots: sql, params, limit.",
    "storage": "Inspect page storage metadata (values=false by default).",
    "snapshot": "Save a redacted document/control evidence snapshot; not a VM checkpoint.",
    "diff": "Compare evidence snapshots: before, after.",
    "checkpoint": "Save durable session checkpoint (DOM tree, storage, history, cookies) to SQLite: id.",
    "restore": "Restore session from durable checkpoint: id.",
    "layers": "Inspect approximate layout strata; not authoritative hit testing.",
    "frames": "Inspect loaded frame realms and message counts, without message payloads.",
    "tabs": "List tabs or switch using id.",
    "video": "Download a video from a legitimate platform: url, dest_dir, format, use_session.",
    "read": "Read the loaded document's reading projection: offset, limit, max_chars; diff=true + since_hashes returns only blocks whose content hash changed since the caller's cursor.",
    "history": "List history entries, or traverse with move (delta) or goto (absolute index).",
    "cookies": "Inspect session cookie names, domains, paths; values are never echoed.",
    "gate": "Configure capability gates: gate=secret_reveal, allowed=bool (audited).",
    "wait": "Wait for url substring, action ref, page text, or network idle. Timeout via timeout_ms (ms, preferred) or timeout (s); rejects unknown args.",
    "caps": "Per-page capability manifest: live counts plus known engine gaps; export=path writes it to disk.",
    "heap": "Engine memory pressure: heap envelope (floor/ceil/granted), pressure epoch, shrink passes, Parena active/passive split, and pooled ArrayBuffer stats.",
    "screenshot": "Save the engine's approximate SVG layout diagram: dest_dir, frame.",
    "frame.eval": "Run a bounded probe expression in the live page/frame realm: frame, expr.",
    "ref": "Re-resolve a stable id (from an action's stable field) to the current page's ref.",
    "trace": "Act on a ref and return the causal bundle: DOM delta, network, console, dialogs.",
    "watch": "Subscribe to engine mutations: enable, then drain records with after/limit.",
    "assist": "Run the in-session DevTools agent walkthrough against the live page: inspects cookies, storage, and discovered APIs, then synthesizes a unified replay command. goal (string).",
    "select": "Drag-select text in a text input/textarea/contenteditable (E2): ref, start, end offsets; fires selectstart/select/selectionchange.",
    "state.snapshot": "Capture unified state (DOM, live cookie jar, storage, history, ledger) into the state DB: id.",
    "state.diff": "Structural diff of two state snapshots (added/removed/changed; values never): before, after.",
    "state.rollback": "Rehydrate session state from a state snapshot: id (ledger is append-only, preserved).",
    "sdk.compile": "Compile SDK endpoints from NetworkLedger traffic: origin (optional filter).",
    "sdk.list": "List cataloged SDK endpoints: origin (optional filter).",
    "sdk.call": "Call a cataloged SDK endpoint with live session auth: endpoint, args (JSON object).",
    "sdk.remove": "Remove a cataloged SDK endpoint: name.",
    "step": "Execute one RL/eval step through the host action lane: action {ref,text,dx,dy}, done_condition — observation, identity-keyed delta, done, reward_events.",
    "step.reset": "Reset the environment via a real navigation: url — fresh observation for episodic RL.",
    "cost": "Per-origin cost ledger summary: limit.",
    "cost.record": "Record compute/network cost for an origin: origin, tokens_in, tokens_out, compute_ms, bytes_in, bytes_out.",
    "cost.history": "Raw cost ledger entries, newest first: origin (optional), limit.",
    "cost.reset": "Delete cost entries: origin (optional; all when omitted).",
    "contract.assert": "Assert page contracts with real DOM parsing (has_button, has_link, has_text, has_form_field, form_submits_to, button_posts_to, url_matches, has_input_type, has_meta_tag): assertions (JSON array).",
    "contract.template": "Derive starter contract assertions from the loaded page's real buttons/forms/links: limit.",
    "research.plan": "Create a research plan: topic, queries (JSON array).",
    "research.checkpoint": "Checkpoint a visited URL into a plan (dedup by URL): plan_id, url, content, acd_summary.",
    "research.resume": "Resume a research plan: plan_id — next query, progress.",
    "research.track": "Track a finding in a plan: plan_id, finding (JSON object).",
    "research.list": "List research plans, most recently updated first: limit.",
    "research.delete": "Delete a research plan and its checkpoints: plan_id.",
    "attestation.inspect": "Layer 1-5 anti-bot conformance audit with live probes and computed contradictions (unavailable probes say why).",
    "attestation.handshake": "Freeze clock, checkpoint session (Parena when the facade exposes it), yield a human-handshake checkpoint: reason.",
    "attestation.resume": "Ingest operator clearance cookies after a handshake: checkpoint_id, cookie (header string) or cookies (map). Clearance is ingested_unverified until probed; probe=true re-opens the guarded URL.",
    "psta.register": "Register a W3C RFC 9577 Private State Token redemption record and bind it via a real header rule: origin, issuer, token.",
    "video.transcript": "Fetch a video's transcript/subtitles via yt-dlp (--write-subs --skip-download), hashed + plain text: url, langs, dest_dir, use_session.",
    "video.audio_only": "Download the best audio-only format (yt-dlp -f ba), hashed + sized: url, dest_dir, use_session.",
    "video.sweep": "Queue N URLs through the download lane with per-URL sha256/size/verdict and a persisted audit table: urls (JSON array), max_bytes, total_max_bytes.",
}

_SDK = """
'use strict';
var __out = Object.seal({emits: [], actions: []});
var dosh = Object.freeze({
  args: Object.freeze(__input.args),
  text: function () { return __input.text; },
  actions: function () { return JSON.parse(JSON.stringify(__input.actions)); },
  find: function (label) {
    return __input.actions.filter(function (a) { return a.label === String(label); });
  },
  emit: function (key, value) {
    if (__out.emits.length >= 100) throw new Error('emit budget exceeded');
    __out.emits.push({key: String(key), value: value});
  },
  act: function (ref, options) {
    if (!__input.allow_actions) throw new Error('action permission required');
    if (__out.actions.length >= 20) throw new Error('action budget exceeded');
    __out.actions.push({ref: String(ref), options: options || {}});
  }
});
Object.freeze(__input);
"""


class ShellStore:
    """Workspace evidence and skills. Never writes into a browser profile DB."""

    def __init__(self, path: Path | str | None = None):
        self.conn = sqlite3.connect(str(path) if path is not None else ":memory:")
        self.conn.row_factory = sqlite3.Row
        self.conn.setlimit(sqlite3.SQLITE_LIMIT_LENGTH, 4_000_000)
        self.conn.setlimit(sqlite3.SQLITE_LIMIT_SQL_LENGTH, 65536)
        # Writer serialization for the Phase-5 ledgers (sdk/cost/research/
        # sweep) when they are driven from threads; shell commands already
        # serialize on the asyncio lock.
        self.lock = threading.Lock()
        self.persistent = path is not None
        self.conn.executescript("""
            CREATE TABLE IF NOT EXISTS skills (
                name TEXT PRIMARY KEY, source TEXT NOT NULL, sha256 TEXT NOT NULL,
                origins TEXT NOT NULL, allow_actions INTEGER NOT NULL, version INTEGER NOT NULL,
                warrant_expires REAL
            );
            CREATE TABLE IF NOT EXISTS snapshots (
                id INTEGER PRIMARY KEY, created REAL NOT NULL, tab_id TEXT NOT NULL,
                url TEXT NOT NULL, evidence TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS checkpoints (
                id TEXT PRIMARY KEY, created REAL NOT NULL, tab_id TEXT NOT NULL,
                url TEXT NOT NULL, title TEXT NOT NULL, html TEXT NOT NULL,
                cookies TEXT NOT NULL, storage TEXT NOT NULL, history TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS state_snapshots (
                id TEXT PRIMARY KEY, created REAL NOT NULL, tab_id TEXT NOT NULL,
                url TEXT NOT NULL, title TEXT NOT NULL, html TEXT NOT NULL,
                cookies TEXT NOT NULL, storage TEXT NOT NULL, history TEXT NOT NULL,
                ledger TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sdk_endpoints (
                name TEXT PRIMARY KEY, origin TEXT NOT NULL, method TEXT NOT NULL,
                url_template TEXT NOT NULL, schema_json TEXT NOT NULL, created_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS cost_ledger (
                id INTEGER PRIMARY KEY, origin TEXT NOT NULL,
                tokens_in INTEGER NOT NULL DEFAULT 0, tokens_out INTEGER NOT NULL DEFAULT 0,
                compute_ms INTEGER NOT NULL DEFAULT 0,
                network_bytes_in INTEGER NOT NULL DEFAULT 0, network_bytes_out INTEGER NOT NULL DEFAULT 0,
                timestamp REAL NOT NULL
            );
            CREATE INDEX IF NOT EXISTS cost_ledger_origin ON cost_ledger (origin);
            CREATE TABLE IF NOT EXISTS research_plans (
                id TEXT PRIMARY KEY, topic TEXT NOT NULL,
                queries_json TEXT NOT NULL, visited_urls_json TEXT NOT NULL,
                findings_json TEXT NOT NULL, created_at REAL NOT NULL, updated_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS research_checkpoints (
                id INTEGER PRIMARY KEY, plan_id TEXT NOT NULL, url TEXT NOT NULL,
                content_hash TEXT NOT NULL, acd_summary TEXT NOT NULL, timestamp REAL NOT NULL
            );
            CREATE INDEX IF NOT EXISTS research_checkpoints_plan ON research_checkpoints (plan_id);
            CREATE TABLE IF NOT EXISTS video_sweep_audit (
                id INTEGER PRIMARY KEY, sweep_id TEXT NOT NULL, url TEXT NOT NULL,
                path TEXT NOT NULL, bytes INTEGER NOT NULL, sha256 TEXT NOT NULL,
                verified INTEGER NOT NULL, policy TEXT NOT NULL, error TEXT NOT NULL,
                verdict TEXT NOT NULL, created REAL NOT NULL
            );
            CREATE INDEX IF NOT EXISTS video_sweep_audit_sweep ON video_sweep_audit (sweep_id);
        """)
        # Warrant TTL migration (upgrade audit #2): persistent workspaces
        # created before the column need it added; CREATE TABLE IF NOT
        # EXISTS does not touch existing tables, so ALTER explicitly.
        try:
            self.conn.execute("ALTER TABLE skills ADD COLUMN warrant_expires REAL")
            self.conn.commit()
        except sqlite3.OperationalError:
            pass  # column already exists

    def save_skill(
        self, name: str, source: str, origins: list[str], allow_actions: bool,
        expires_in: float | None = None,
    ) -> dict:
        if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.-]{0,63}", name):
            raise ValueError("skill name must be 1-64 letters, digits, dots, underscores or hyphens")
        if not isinstance(source, str) or not source or len(source.encode()) > 65536:
            raise ValueError("source must contain 1-65536 bytes")
        if not isinstance(allow_actions, bool):
            raise ValueError("allow_actions must be boolean")
        if not isinstance(origins, list) or not origins or not all(isinstance(o, str) and _origin(o) == o for o in origins):
            raise ValueError("origins must be explicit HTTP(S) origins without paths or wildcards")
        warrant_expires = self._warrant_expiry(expires_in)
        digest = hashlib.sha256(source.encode()).hexdigest()
        with self.conn:
            self.conn.execute("""
                INSERT INTO skills (name, source, sha256, origins, allow_actions, version, warrant_expires)
                VALUES (?, ?, ?, ?, ?, 1, ?)
                ON CONFLICT(name) DO UPDATE SET source=excluded.source, sha256=excluded.sha256,
                origins=excluded.origins, allow_actions=excluded.allow_actions,
                warrant_expires=excluded.warrant_expires, version=skills.version+1
            """, (name, source, digest, json.dumps(origins), int(allow_actions), warrant_expires))
        return {k: v for k, v in self.skill(name).items() if k != "source"}

    @staticmethod
    def _warrant_expiry(expires_in: float | None) -> float | None:
        """Absolute expiry timestamp from a seconds-from-now TTL.

        None -> permanent (the pre-TTL behavior, unchanged). 0 -> also
        permanent (an explicit clear via skill.update). Positive -> now +
        seconds. Negative/bool/non-numeric are rejected.
        """
        if expires_in is None:
            return None
        if isinstance(expires_in, bool) or not isinstance(expires_in, (int, float)):
            raise ValueError("expires_in must be a nonnegative number of seconds")
        if expires_in < 0:
            raise ValueError("expires_in must be a nonnegative number of seconds")
        if expires_in == 0:
            return None
        return time.time() + float(expires_in)

    def update_skill_warrant(self, name: str, expires_in: float) -> dict:
        """Extend, set, or clear a skill's warrant expiry (audit upgrade #2).

        Scope changes are NOT handled here: origins are the skill's scope and
        re-saving with new origins is the existing versioned path — a
        separate update command would blur which revision authorized what.
        """
        self.skill(name)  # raises unknown skill
        warrant_expires = self._warrant_expiry(expires_in)
        with self.conn:
            self.conn.execute("UPDATE skills SET warrant_expires=? WHERE name=?", (warrant_expires, name))
        return {k: v for k, v in self.skill(name).items() if k != "source"}

    def skill(self, name: str) -> dict:
        row = self.conn.execute("SELECT * FROM skills WHERE name=?", (name,)).fetchone()
        if row is None:
            raise ValueError(f"unknown skill: {name}")
        return dict(row)

    def query(self, sql: str, params: list, limit: int) -> dict:
        allowed = {sqlite3.SQLITE_SELECT, sqlite3.SQLITE_READ, sqlite3.SQLITE_FUNCTION, sqlite3.SQLITE_RECURSIVE}

        def authorize(code, arg1, arg2, _db, _trigger):
            if code == sqlite3.SQLITE_FUNCTION and str(arg2).lower() in {"load_extension", "writefile", "readfile"}:
                return sqlite3.SQLITE_DENY
            return sqlite3.SQLITE_OK if code in allowed else sqlite3.SQLITE_DENY

        ticks = 0

        def budget():
            nonlocal ticks
            ticks += 1
            return ticks > 1000

        self.conn.set_authorizer(authorize)
        self.conn.set_progress_handler(budget, 1000)
        try:
            cursor = self.conn.execute(sql, params)
            rows = [dict(row) for row in cursor.fetchmany(limit + 1)]
            return {"rows": rows[:limit], "returned": min(len(rows), limit), "has_more": len(rows) > limit,
                    "read_only": True, "note": "SQL is a workspace query, not SQL access to the website backend."}
        finally:
            self.conn.set_authorizer(None)
            self.conn.set_progress_handler(None, 0)

    def save_checkpoint(
        self, id: str, tab_id: str, url: str, title: str, html: str,
        cookies: str, storage: str, history: str,
    ) -> dict:
        created = time.time()
        with self.conn:
            self.conn.execute("""
                INSERT OR REPLACE INTO checkpoints (id, created, tab_id, url, title, html, cookies, storage, history)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            """, (id, created, tab_id, url, title, html, cookies, storage, history))
        return {"id": id, "created": created, "tab_id": tab_id, "url": url, "title": title}

    def get_checkpoint(self, id: str) -> dict:
        row = self.conn.execute(
            "SELECT id, created, tab_id, url, title, html, cookies, storage, history FROM checkpoints WHERE id=?",
            (id,)
        ).fetchone()
        if not row:
            raise ValueError(f"checkpoint '{id}' not found")
        return {
            "id": row[0], "created": row[1], "tab_id": row[2], "url": row[3],
            "title": row[4], "html": row[5], "cookies": row[6], "storage": row[7], "history": row[8],
        }

    def list_checkpoints(self) -> list[dict]:
        rows = self.conn.execute(
            "SELECT id, created, tab_id, url, title FROM checkpoints ORDER BY created DESC"
        ).fetchall()
        return [{"id": r[0], "created": r[1], "tab_id": r[2], "url": r[3], "title": r[4]} for r in rows]

    def save_state_snapshot(
        self, id: str, tab_id: str, url: str, title: str, html: str,
        cookies: str, storage: str, history: str, ledger: str,
    ) -> dict:
        created = time.time()
        with self.conn:
            self.conn.execute("""
                INSERT OR REPLACE INTO state_snapshots (id, created, tab_id, url, title, html, cookies, storage, history, ledger)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """, (id, created, tab_id, url, title, html, cookies, storage, history, ledger))
        return {"id": id, "created": created, "tab_id": tab_id, "url": url, "title": title}

    def get_state_snapshot(self, id: str) -> dict:
        row = self.conn.execute(
            "SELECT id, created, tab_id, url, title, html, cookies, storage, history, ledger FROM state_snapshots WHERE id=?",
            (id,)
        ).fetchone()
        if not row:
            raise ValueError(f"state snapshot '{id}' not found")
        return {
            "id": row[0], "created": row[1], "tab_id": row[2], "url": row[3],
            "title": row[4], "html": row[5], "cookies": row[6], "storage": row[7],
            "history": row[8], "ledger": row[9],
        }

    def list_state_snapshots(self) -> list[dict]:
        rows = self.conn.execute(
            "SELECT id, created, tab_id, url, title FROM state_snapshots ORDER BY created DESC"
        ).fetchall()
        return [{"id": r[0], "created": r[1], "tab_id": r[2], "url": r[3], "title": r[4]} for r in rows]

    def close(self):
        self.conn.close()


def _origin(url: str) -> str:
    p = urlsplit(url)
    if p.scheme not in {"http", "https"} or not p.hostname or p.username or p.password or "*" in p.netloc:
        return ""
    port = p.port
    host = f"[{p.hostname}]" if ":" in p.hostname else p.hostname
    if port and (p.scheme, port) not in {("http", 80), ("https", 443)}:
        host += f":{port}"
    return f"{p.scheme}://{host}"


def _limit(value: Any, maximum: int = 1000) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or not 1 <= value <= maximum:
        raise ValueError(f"limit must be an integer from 1 to {maximum}")
    return value


def _live_cookie_map(s: "Session") -> list[dict]:
    """Read the live cookie jar (httpx) as FULL cookie records
    (name/value/domain/path/secure/expires).

    The audit's S6 finding: the old name→value map dropped
    domain/path/secure/expiry, and the restore side re-set the values
    domainless — http.cookiejar's endswith("") matches EVERY host, so an
    origin-scoped session cookie became a wildcard replay to any site the
    session later visited. Records keep their scope end to end."""
    jar = getattr(getattr(s, "client", None) and s.client.cookies, "jar", None)
    if jar is not None:
        return [
            {
                "name": c.name,
                "value": c.value,
                "domain": c.domain or "",
                "path": c.path or "/",
                "secure": bool(c.secure),
                "expires": getattr(c, "expires", None),
            }
            for c in jar
        ]
    cookies = getattr(s.client, "cookies", None) if getattr(s, "client", None) else None
    if cookies is None:
        return []
    if hasattr(cookies, "keys"):
        return [
            {"name": k, "value": cookies[k], "domain": "", "path": "/",
             "secure": False, "expires": None}
            for k in cookies.keys()
        ]
    return []


def _cookie_scope_host(url) -> str:
    from urllib.parse import urlparse

    try:
        return (urlparse(str(url or "")).hostname or "").lower()
    except Exception:
        return ""


def _cookie_name_value_map(saved) -> dict:
    """Normalize a stored cookie payload (full-record list OR legacy
    name→value map) into name→value for structural diffs."""
    if isinstance(saved, list):
        out = {}
        for r in saved:
            if isinstance(r, dict) and r.get("name"):
                out[str(r["name"])] = str(r.get("value", ""))
        return out
    if isinstance(saved, dict):
        return {str(k): str(v) for k, v in saved.items()}
    return {}


def _restore_cookie_map(s: "Session", saved, default_url: str = "") -> None:
    """Replace the session's live cookie jar from a snapshot/checkpoint.

    Every cookie is restored WITH its original domain/path/secure scope.
    Legacy snapshots (a flat name→value map) carry no scope, so each value
    is scoped to the snapshot origin's host — host-only semantics — and
    never restored domainless: a domainless cookie in http.cookiejar
    matches every host (the S6 wildcard-replay bug)."""
    import http.cookiejar as _cookiejar

    client = getattr(s, "client", None)
    if client is None:
        return
    fallback_host = _cookie_scope_host(default_url or getattr(s, "url", "") or "")
    client.cookies.clear()

    records: list[dict] = []
    if isinstance(saved, list):
        for r in saved:
            if isinstance(r, dict) and r.get("name"):
                records.append(r)
    elif isinstance(saved, dict):
        for name, value in saved.items():
            records.append({"name": name, "value": value})

    jar = getattr(client.cookies, "jar", None)
    for r in records:
        name = str(r.get("name"))
        value = str(r.get("value", ""))
        domain = str(r.get("domain") or "")
        path = str(r.get("path") or "/") or "/"
        secure = bool(r.get("secure"))
        expires = r.get("expires")
        if not name:
            continue
        if not domain:
            if not fallback_host:
                # No scope information and no origin to pin it to: the
                # honest action is to SKIP, never to set a wildcard cookie.
                continue
            domain = fallback_host
        try:
            dom_initial_dot = domain.startswith(".")
            cookie = _cookiejar.Cookie(
                version=0,
                name=name,
                value=value,
                port=None,
                port_specified=False,
                domain=domain.lstrip("."),
                domain_specified=dom_initial_dot,
                domain_initial_dot=dom_initial_dot,
                path=path,
                path_specified=True,
                secure=secure,
                expires=expires if isinstance(expires, int) else None,
                discard=False,
                comment=None,
                comment_url=None,
                rest={},
                rfc2109=False,
            )
            if jar is not None:
                jar.set_cookie(cookie)
            else:
                client.cookies.set(name, value, domain=domain.lstrip("."), path=path)
        except Exception:
            continue


def _diff_storage(before: dict, after: dict) -> tuple[list, list, list]:
    """Structural (value-free) diff of web storage: added/removed/changed keys.

    ``before``/``after`` map origins to {key: value}. The values never appear in
    the result — only presence and changed status. Repeated keys are sorted.
    """
    def _keys(d: dict) -> set[str]:
        out: set[str] = set()
        for origin, kv in d.items():
            out.update(f"{origin}/{k}" for k in kv)
        return out

    b_keys, a_keys = _keys(before), _keys(after)
    added = sorted(a_keys - b_keys)
    removed = sorted(b_keys - a_keys)
    changed = []
    for origin in set(before) | set(after):
        b_map, a_map = before.get(origin, {}), after.get(origin, {})
        for k in a_map.keys() & b_map.keys():
            if a_map[k] != b_map[k]:
                changed.append(f"{origin}/{k}")
    changed.sort()
    return added, removed, changed


_READING_TYPES = {"heading", "text", "list", "quote", "code", "table"}


def _reading_text(block) -> str:
    """Render an ACD block for the reading projection.

    The ACD has six block types; dropping any of them silently loses content:
    code and table blocks are exactly what code-heavy and data-heavy pages are
    made of. Table rows render as pipe-joined lines, one per row.
    """
    if block.type == "table":
        return "\n".join(" | ".join(row) for row in (block.rows or []) if row)
    return block.text or ""


class DoshShell:
    """One session's command router, bounded observations, and workspace registry.

    The control realm receives a projection of the loaded page. It has no host
    callbacks, filesystem, credentials, network, or live page globals. All queued
    effects go through Session.act after script evaluation finishes successfully.
    """

    def __init__(self, session: Session, *, database: Path | str | None = None):
        if getattr(session.client, "_dosh_runtime_observer", None) is not None:
            raise ValueError("this session already has a shell observer")
        self.session = session
        # Opt-in persistent workspace: an explicit database path wins; otherwise
        # fall back to WR_SESSION_DB env (used by the MCP stdio server so session
        # checkpoints survive process restarts). Default stays in-memory.
        path = database if database is not None else (os.environ.get("WR_SESSION_DB") or None)
        self.store = ShellStore(path)
        self.network = NetworkLedger(session.client)
        self.network.attach()
        self.logs: deque = deque(maxlen=1000)
        self.log_seq = 0
        self.closed = False
        self._lock = asyncio.Lock()
        self._observer = self.observe
        setattr(session.client, "_dosh_runtime_observer", self._observer)  # noqa: B010
        session._shell = self

    def observe(self, info: dict, url: str):
        self.network.record_runtime(info, self.session.active_tab_id, url)
        realm = "unknown"
        ctx = info.get("ctx")
        if ctx is not None:
            realm = str(ctx.eval("String(globalThis.__WR_CTX_KEY || '')"))
        for entry in info.get("console", []):
            self.log_seq += 1
            # Free-form logs cannot be reliably scrubbed. Values require explicit opt-in at query time.
            self.logs.append({"id": self.log_seq, "tab_id": self.session.active_tab_id, "realm": realm,
                              "url": _url(url), "level": entry.get("level", "log"),
                              "message": str(entry.get("message", ""))[:4000]})
        for _ in info.get("error_messages", []):
            self.log_seq += 1
            self.logs.append({"id": self.log_seq, "tab_id": self.session.active_tab_id, "realm": realm,
                              "url": _url(url), "level": "error", "message": "page script error (detail withheld)"})

    async def execute(self, command: str, arguments: dict | None = None) -> dict:
        """Accept a named operation plus JSON, or a terminal line: 'open {\"url\":...}'."""
        if self.closed:
            return {"ok": False, "error": "shell is closed"}
        async with self._lock:
            try:
                if arguments is None:
                    name, _, rest = command.strip().partition(" ")
                    arguments = json.loads(rest) if rest.strip() else {}
                else:
                    name = command
                if not isinstance(arguments, dict):
                    raise ValueError("arguments must be a JSON object")
                result = await self._execute(name, arguments)
                return {"ok": True, "command": name, "result": result}
            except (ValueError, TypeError, KeyError, sqlite3.Error) as exc:
                return {"ok": False, "command": command.split(" ", 1)[0], "error": str(exc)}

    def _context(self, frame: str = ""):
        ctx = (
            self.session.frame_source(frame).js_info.get("ctx")
            if frame
            else self.session.current_tab.ctx
        )
        if ctx is None:
            raise ValueError("no live engine realm; load with js=always or select a scripted document")
        return ctx

    def _inventory(self, offset: int, limit: int) -> dict:
        if isinstance(offset, bool) or not isinstance(offset, int) or offset < 0:
            raise ValueError("offset must be a nonnegative integer")
        # Collect once, including CSS-hidden controls. action_surface() filters
        # hidden controls out of its returned list; the shell inventory keeps them
        # so the agent can see the full control surface with honest visibility.
        from webresearch.actions import collect

        surface = collect(self.session.html, self.session.url, max_actions=1_000_000)
        items = [asdict(a) for a in surface.actions]
        # Merge live engine visibility annotations when a realm exists: the engine
        # cascade can override inline visibility, so re-check each control.
        live_surface = self.session.action_surface(max_actions=1_000_000)
        live = {a.ref: a for a in live_surface.actions}
        for item in items:
            if item["ref"] in live:
                item.update(asdict(live[item["ref"]]))
        return {"actions": items[offset:offset + limit], "total": len(items), "returned": len(items[offset:offset + limit]),
                "offset": offset, "omitted_before": min(offset, len(items)),
                "omitted_after": max(0, len(items) - offset - limit),
                "next_offset": offset + limit if offset + limit < len(items) else None,
                "coverage": "top-level control inventory; inspect frames separately"}

    def _caps_counts(self, frame: str) -> tuple[dict, str, str]:
        """Live DOM counts from the page realm, or honest static fallback.

        The live realm reflects the mutated document (post-script), which is
        the conversion source; the static tree is only used when no realm
        exists or the probe fails, and the source label says so.
        """
        probe = """(function(){
          function q(s){ try { return document.querySelectorAll(s).length } catch(e){ return -1 } }
          var inputs = {};
          try {
            var els = document.querySelectorAll('input');
            for (var i = 0; i < els.length; i++) {
              var t = ((els[i].getAttribute('type')||'text')+'').toLowerCase();
              inputs[t] = (inputs[t]||0)+1;
            }
          } catch(e){}
          return JSON.stringify({canvas:q('canvas'), iframe:q('iframe'), img:q('img'),
            video:q('video'), audio:q('audio'), svg:q('svg'), embed:q('embed'),
            object:q('object'), form:q('form'), select:q('select'), textarea:q('textarea'),
            editable:q('[contenteditable]'), draggable:q('[draggable="true"]'),
            dialog:q('dialog'), wasm_script:q('script[type="application/wasm"]'),
            input_types: inputs, elements: q('*')});
        })()"""
        html = ""
        note = ""
        try:
            ctx = self._context(frame)
            return json.loads(ctx.eval(probe)), "live-realm", note
        except ValueError as exc:
            if "no live engine realm" not in str(exc):
                raise
        except Exception as exc:  # engine probe failed: honest static fallback
            note = f"live probe failed ({type(exc).__name__}); static tree reported"
        html = self.session.html
        if not html:
            raise ValueError("no loaded document")
        from selectolax.lexbor import LexborHTMLParser

        tree = LexborHTMLParser(html)

        def q(sel: str) -> int:
            return len(tree.css(sel))

        inputs: dict[str, int] = {}
        for node in tree.css("input"):
            kind = (node.attributes.get("type") or "text").lower()
            inputs[kind] = inputs.get(kind, 0) + 1
        return {"canvas": q("canvas"), "iframe": q("iframe"), "img": q("img"),
                "video": q("video"), "audio": q("audio"), "svg": q("svg"), "embed": q("embed"),
                "object": q("object"), "form": q("form"), "select": q("select"), "textarea": q("textarea"),
                "editable": q("[contenteditable]"), "draggable": q('[draggable="true"]'),
                "dialog": q("dialog"), "wasm_script": q('script[type="application/wasm"]'),
                "input_types": inputs, "elements": q("*")}, "static-tree", note

    async def _execute(self, name: str, a: dict) -> Any:
        s = self.session
        if name == "help":
            return {"commands": COMMANDS, "scripting": "isolated synchronous doshgentv8 control realm, not page eval",
                    "capture": "starts when the shell attaches; earlier activity cannot be recovered",
                    "storage": "metadata by default; values and console messages can contain secrets",
                    "rollback": "unsupported: evidence snapshots cannot undo requests, VM state, or server effects"}
        if name == "product":
            from webresearch.config import project_status
            return project_status()
        if name == "status":
            from webresearch.config import project_status
            return {"session_id": s.id, "tab_id": s.active_tab_id, "url": _url(s.url),
                    "live_realm": s.current_tab.ctx is not None, "persistent_workspace": self.store.persistent,
                    "network": self.network.query(limit=1)["coverage"], "log_events": self.log_seq,
                    "product": {"official_lane": project_status()["official_lane"],
                                "active_js_engine": project_status()["js_engine"]["active"]}}
        if name == "open":
            page = await s.goto(a["url"], js=a.get("js", "always"))
            return {"url": _url(page.url), "status": page.status, "title": page.title, "view": page.view}
        if name == "actions":
            return self._inventory(a.get("offset", 0), _limit(a.get("limit", 100)))
        if name == "act":
            page = await s.act(a["ref"], text=a.get("text", ""), dx=a.get("dx"), dy=a.get("dy"))
            return {"url": _url(page.url), "status": page.status, "view": page.view,
                    "note": "dispatch completed; website outcome must be verified from the document"}
        if name == "select":
            page = await s.select_text(a["ref"], start=a.get("start", 0), end=a.get("end"))
            return {"url": _url(page.url), "status": page.status, "view": page.view,
                    "note": "text selection drag lane; selectstart/select/selectionchange fired"}
        if name == "net":
            return self.network.query(a.get("after", 0), _limit(a.get("limit", 100)), a.get("pattern", ""))
        if name == "net.capture":
            if not isinstance(a.get("enabled"), bool):
                raise ValueError("enabled must be boolean")
            self.network.capture_bodies = a["enabled"]
            out = {"capture_bodies": a["enabled"], "note": "future responses only; JSON/form, redacted, size limited"}
            max_bytes = a.get("max_bytes")
            if max_bytes is not None:
                if isinstance(max_bytes, bool) or not isinstance(max_bytes, int) or max_bytes < 1:
                    raise ValueError("max_bytes must be a positive integer")
                capped = min(max_bytes, 1_048_576)
                self.network.body_max_bytes = capped
                out["body_max_bytes"] = capped
            return out
        if name == "net.stream":
            rid = a.get("id")
            if isinstance(rid, bool) or not isinstance(rid, int):
                raise ValueError("net.stream requires a numeric record id")
            after = a.get("after", 0)
            res = self.network.stream_view(rid, after)
            if "error" in res:
                raise LookupError(res["error"])
            return res
        if name == "net.ws":
            from webresearch.engine import ws as ws_mod
            action = a.get("action", "list")
            recs = ws_mod.ws_records()
            if action == "list":
                return {"sessions": recs["sessions"], "count": len(recs["sessions"])}
            if action == "view":
                sid = a.get("session")
                if isinstance(sid, bool) or not isinstance(sid, int):
                    raise ValueError("net.ws view requires a numeric session id")
                after = a.get("after", 0) or 0
                frames = [f for f in recs["frames"] if f["session"] == sid]
                sess = next((x for x in recs["sessions"] if x["id"] == sid), None)
                if sess is None:
                    raise LookupError(f"no websocket session {sid}")
                page = frames[int(after):]
                return {"session_id": sid, "url": sess["url"], "state": sess["state"],
                        "closed": sess["closed"], "close_code": sess.get("close_code"),
                        "total": len(frames), "returned": len(page), "frames": page, "after": after}
            raise ValueError("action must be list or view")
        if name == "net.cors":
            rid = a.get("id")
            if isinstance(rid, bool) or not isinstance(rid, int):
                raise ValueError("net.cors requires a numeric record id")
            records = self.network.query(a.get("after", 0) if False else 0, 1_000_000)["records"]
            target = next((r for r in records if r["id"] == rid), None)
            if target is None:
                raise LookupError(f"no record {rid} in the ledger")
            origin = a.get("origin") or _origin(s.url or "")
            verdict = self.network.cors_verdict(
                origin, target.get("method") or "GET", target.get("url") or "",
                target.get("request_headers") or {}, target.get("response_headers") or {},
            )
            return {"record_id": rid, "status": target.get("status"), **verdict}
        if name == "net.timing":
            pattern = a.get("pattern", "")
            if not isinstance(pattern, str):
                raise TypeError("pattern must be a string")
            records = self.network.query(0, 1_000_000, pattern)["records"]
            with_timing = [r for r in records if isinstance(r.get("timing"), dict)]
            return {"matches": len(records), "records": [{**r, "timing": r.get("timing")} for r in with_timing],
                    "note": "dns/connect/tls phases are not observable; only ttfb and duration are measured"}
        if name == "net.replay":
            rid = a.get("id")
            if isinstance(rid, bool) or not isinstance(rid, int):
                raise ValueError("net.replay requires a numeric record id")
            records = self.network.query(0, 1_000_000)["records"]
            target = next((r for r in records if r["id"] == rid), None)
            if target is None:
                raise LookupError(f"no record {rid} in the ledger")
            headers_out = {}
            if a.get("headers", True):
                for k, v in (target.get("request_headers") or {}).items():
                    headers_out[k] = self.network._redact_header_value(k, v)
            return {"record_id": rid, "method": target.get("method"), "url": target.get("url"),
                    "headers": headers_out, "note": "replay contract built from recorded evidence; "
                    "secret values stay redacted unless the audited reveal gate is on"}
        if name == "net.decode":
            rid, data_b64 = a.get("id"), a.get("data_b64")
            encoding = a.get("encoding", "auto")
            if data_b64:
                import base64 as _b64mod
                try:
                    raw = _b64mod.b64decode(str(data_b64))
                except Exception as exc:
                    raise ValueError(f"bad data_b64: {exc}") from exc
                return decode_payload_bytes(raw, encoding)
            if isinstance(rid, bool) or not isinstance(rid, int):
                raise ValueError("net.decode requires a numeric id or data_b64")
            try:
                res = self.network.decode_view(rid, encoding)
            except (KeyError, PermissionError, ValueError) as exc:
                raise LookupError(str(exc)) from exc
            return res
        if name == "net.rule":
            return self.network.add_rule(a["action"], a["pattern"], a.get("method", "*"), **a.get("options", {}))
        if name == "net.unrule":
            return {"removed": self.network.remove_rule(a["id"])}
        if name == "net.apis":
            return {"endpoints": self.network.discover_apis()}
        if name == "console":
            after = a.get("after", 0)
            if isinstance(after, bool) or not isinstance(after, int) or after < 0:
                raise ValueError("after must be a nonnegative integer")
            limit = _limit(a.get("limit", 100))
            matches = [e for e in self.logs if e["id"] > after and (not a.get("level") or a["level"] == e["level"])]
            rows = [dict(e) for e in matches[:limit]]
            if not a.get("values", False):
                for row in rows:
                    row["message"] = "[withheld; pass values=true to inspect free-form page output]"
            return {"events": rows, "omitted_limit": max(0, len(matches) - limit),
                    "omitted_retention": max(0, self.log_seq - len(self.logs) - after),
                    "next_after": rows[-1]["id"] if len(matches) > limit else max(after, self.log_seq),
                    "note": "page-controlled output is untrusted; error detail is withheld"}
        if name == "eval":
            return await self.run_script(a["source"], a.get("args", {}), allow_actions=a.get("allow_actions", False))
        if name == "skill.save":
            return self.store.save_skill(
                a["name"], a["source"], a["origins"], a.get("allow_actions", False),
                expires_in=a.get("expires_in"),
            )
        if name == "skill.list":
            return self.store.query(
                "SELECT name,sha256,origins,allow_actions,version,warrant_expires FROM skills ORDER BY name",
                [], _limit(a.get("limit", 100)))
        if name == "skill.run":
            skill = self.store.skill(a["name"])
            if _origin(s.url) not in json.loads(skill["origins"]):
                raise ValueError("skill origin does not match the loaded document")
            expires = skill.get("warrant_expires")
            if expires and time.time() > float(expires):
                raise ValueError(
                    f"skill warrant expired ({time.strftime('%Y-%m-%d %H:%M:%S', time.localtime(float(expires)))} UTC-local); "
                    "extend with skill.update {name, expires_in} or re-save the skill"
                )
            if not isinstance(a.get("allow_actions", False), bool):
                raise ValueError("allow_actions must be boolean")
            if skill["allow_actions"] and not a.get("allow_actions", False):
                raise ValueError("this skill requires explicit allow_actions=true")
            result = await self.run_script(skill["source"], a.get("args", {}), allow_actions=bool(skill["allow_actions"]))
            return {"skill": skill["name"], "version": skill["version"], "sha256": skill["sha256"], **result}
        if name == "skill.delete":
            with self.store.conn:
                cur = self.store.conn.execute("DELETE FROM skills WHERE name=?", (a["name"],))
            return {"deleted": bool(cur.rowcount)}
        if name == "skill.update":
            expires_in = a.get("expires_in", 0)
            if isinstance(expires_in, bool) or not isinstance(expires_in, (int, float)) or expires_in < 0:
                raise ValueError("expires_in must be a nonnegative number of seconds (0 = permanent)")
            return self.store.update_skill_warrant(a["name"], expires_in)
        if name == "db":
            return self.store.query(a.get("sql", "SELECT name FROM sqlite_master WHERE type='table'"),
                                    a.get("params", []), _limit(a.get("limit", 100)))
        if name == "storage":
            ctx = self._context(a.get("frame", ""))
            storage = json.loads(ctx.eval("__drainStorage()"))
            idb = json.loads(ctx.eval("__drainIndexedDB()"))
            if a.get("values", False):
                return {"storage": _redact(storage), "indexedDB": _redact(idb),
                        "warning": "explicit sensitive-data access; key-based redaction cannot detect arbitrary secrets"}
            return {"local_keys": list(storage.get("local", {})), "session_keys": list(storage.get("session", {})),
                    "indexedDB": [{"name": k, "version": v.get("version"), "stores": list(v.get("stores", {}))}
                                  for k, v in idb.items()],
                    "note": "metadata only; IndexedDB is currently per-realm and in-memory"}
        if name == "snapshot":
            evidence = {"title": s.page.title if s.page else "", "url": _url(s.url),
                        "actions": [{"ref": x["ref"], "kind": x["kind"], "label": x["label"]}
                                    for x in self._inventory(0, 1_000_000)["actions"]]}
            with self.store.conn:
                cur = self.store.conn.execute("INSERT INTO snapshots(created,tab_id,url,evidence) VALUES(?,?,?,?)",
                                              (time.time(), s.active_tab_id, _url(s.url), json.dumps(evidence)))
            return {"id": cur.lastrowid, "note": "control evidence only, no DOM text, credentials, heap, or rollback"}
        if name == "diff":
            rows = [self.store.conn.execute("SELECT evidence FROM snapshots WHERE id=?", (a[key],)).fetchone()
                    for key in ("before", "after")]
            if any(row is None for row in rows):
                raise ValueError("snapshot not found")
            before, after = [json.loads(row[0]) for row in rows]
            old = {x["ref"]: x for x in before["actions"]}
            new = {x["ref"]: x for x in after["actions"]}
            return {"added": [v for k, v in new.items() if k not in old],
                    "removed": [v for k, v in old.items() if k not in new],
                    "changed": [v for k, v in new.items() if k in old and v != old[k]],
                    "url_changed": before["url"] != after["url"],
                    "note": "content-addressed refs can change when labels change; not a VM diff"}
        if name == "checkpoint":
            cid = a.get("id") or f"chk_{int(time.time())}"
            # S6: checkpoints store FULL cookie records (domain/path/secure)
            # so a restore replays with the original scope, never wildcard.
            cookies_data = json.dumps(_live_cookie_map(s))
            storage_data = json.dumps(getattr(s, "_web_storage", {}))
            tab = getattr(s, "current_tab", None)
            history_data = json.dumps([{"url": p.url, "title": p.title} for p in (tab.history if tab else [])])
            html = s.html or ""
            title = s.page.title if s.page else ""
            res = self.store.save_checkpoint(cid, s.active_tab_id, _url(s.url), title, html, cookies_data, storage_data, history_data)
            return {"checkpoint": res, "note": "durable session checkpoint saved to SQLite"}
        if name == "restore":
            cid = a.get("id")
            if not cid:
                raise ValueError("id is required to restore checkpoint")
            chk = self.store.get_checkpoint(cid)
            tab = getattr(s, "current_tab", None)
            if tab is not None:
                tab.html = chk["html"]
                tab.url = chk["url"]
            if hasattr(s, "_web_storage") and chk["storage"]:
                try:
                    s._web_storage.update(json.loads(chk["storage"]))
                except Exception:
                    pass
            # Reapply the saved cookie jar so logged-in sessions survive a
            # process restart (the high-value retention case). The checkpoint
            # stores cookies as a list of {name,value}; _restore_cookie_map
            # wants a name->value dict.
            if chk.get("cookies"):
                try:
                    saved_cookies = json.loads(chk["cookies"])
                    # New checkpoints store full records; older ones a
                    # name→value map. Both accepted; legacy values are
                    # scoped to the checkpoint origin, never domainless (S6).
                    _restore_cookie_map(s, saved_cookies, default_url=chk["url"])
                except Exception:
                    pass
            return {"restored": cid, "url": chk["url"], "title": chk["title"], "note": "session rehydrated from checkpoint"}
        if name == "state.snapshot":
            tab = getattr(s, "current_tab", None)
            title = s.page.title if s.page else ""
            sid = a.get("id") or f"st_{int(time.time() * 1000)}"
            cookies_map = _live_cookie_map(s)
            storage_map = getattr(s, "_web_storage", {})
            history_list = [{"url": p.url, "title": p.title, "status": p.status} for p in (tab.history if tab else [])]
            cookies = json.dumps(cookies_map)
            storage = json.dumps(storage_map)
            history = json.dumps(history_list)
            ledger = self.network.query(after=0, limit=2000, pattern="")
            self.store.save_state_snapshot(
                sid, s.active_tab_id, _url(s.url), title, s.html or "",
                cookies, storage, history, json.dumps(ledger),
            )
            return {"id": sid, "url": _url(s.url),
                    "counts": {
                        "cookies": len(cookies_map),
                        "storage_origins": len(storage_map),
                        "history_entries": len(history_list),
                        "ledger_records": ledger.get("retained_count", 0),
                    },
                    "note": "unified state snapshot (DOM + live cookie jar + storage + history + ledger view) in the state DB; values live only in the local DB, never in command output"}
        if name == "state.diff":
            before_id = a.get("before")
            after_id = a.get("after")
            if not before_id or not after_id:
                raise ValueError("before and after are required (state.snapshot ids)")
            b = self.store.get_state_snapshot(before_id)
            af = self.store.get_state_snapshot(after_id)
            b_storage = json.loads(b["storage"] or "{}")
            a_storage = json.loads(af["storage"] or "{}")
            storage_added, storage_removed, storage_changed = _diff_storage(b_storage, a_storage)
            b_cookies = _cookie_name_value_map(json.loads(b["cookies"] or "[]"))
            a_cookies = _cookie_name_value_map(json.loads(af["cookies"] or "[]"))
            cookie_added = sorted(k for k in a_cookies if k not in b_cookies)
            cookie_removed = sorted(k for k in b_cookies if k not in a_cookies)
            cookie_changed = sorted(k for k in a_cookies if k in b_cookies and a_cookies[k] != b_cookies[k])
            b_history = json.loads(b["history"] or "[]")
            a_history = json.loads(af["history"] or "[]")
            b_ledger = json.loads(b["ledger"] or "{}")
            a_ledger = json.loads(af["ledger"] or "{}")
            b_ids = {r["id"] for r in b_ledger.get("records", []) if isinstance(r.get("id"), int)}
            new_urls = [r["url"] for r in a_ledger.get("records", [])
                        if isinstance(r.get("id"), int) and r["id"] not in b_ids][:20]
            return {"before": before_id, "after": after_id,
                    "url": {"before": b["url"], "after": af["url"], "changed": b["url"] != af["url"]},
                    "storage": {"added": storage_added, "removed": storage_removed, "changed": storage_changed},
                    "cookies": {"added": cookie_added, "removed": cookie_removed, "changed": cookie_changed},
                    "history": {"before": len(b_history), "after": len(a_history)},
                    "ledger": {"records_before": b_ledger.get("retained_count", 0),
                               "records_after": a_ledger.get("retained_count", 0), "new_urls": new_urls},
                    "note": "structural diff over the unified state DB; storage/cookie values are never reported — presence and change only"}
        if name == "state.rollback":
            cid = a.get("id")
            if not cid:
                raise ValueError("id is required to rollback a state snapshot")
            snap = self.store.get_state_snapshot(cid)
            tab = getattr(s, "current_tab", None)
            if tab is not None:
                tab.html = snap["html"]
                tab.url = snap["url"]
                try:
                    hist = json.loads(snap["history"] or "[]")
                    # Rebuild Page objects so history traversal stays consistent.
                    tab.history = [
                        Page(url=h.get("url", ""),
                             status=int(h.get("status", 200)),
                             title=h.get("title", ""))
                        for h in hist
                    ]
                except Exception:
                    pass
            if hasattr(s, "_web_storage"):
                s._web_storage = json.loads(snap["storage"] or "{}")
            _restore_cookie_map(s, json.loads(snap["cookies"] or "[]"), default_url=snap["url"])
            return {"restored": cid, "url": snap["url"], "title": snap["title"],
                    "ledger_rolled_back": False,
                    "note": "document, storage, history, and live cookie jar rehydrated from the state DB; the network ledger is append-only — it is preserved for audit, never rolled back"}
        if name == "layers":
            data = json.loads(self._context(a.get("frame", "")).eval("__inspectLayers()"))
            return {"projection": data, "authoritative_hit_test": False,
                    "limitations": ["strata are heuristic classifications, not GPU layers",
                                    "occlusion uses box centers/z-index, not CSS stacking-context semantics",
                                    "hidden controls are not proof of honeypots; aria-hidden does not imply invisible",
                                    "flow/chrome/scroller/overlay/hidden lists cap at 80/50/40/40/60",
                                    "reported counts for capped strata are returned counts, not page totals"]}
        if name == "frames":
            return {"frames": [{"ref": f.ref, "parent": f.parent_ref, "url": _url(f.url), "status": f.status,
                                "live_realm": f.js_info.get("ctx") is not None,
                                "messages_recorded": len(f.post_messages), "messages_delivered": f.delivered_count,
                                "script_errors": f.js_info.get("errors", 0)} for f in s.frame_documents],
                    "limits": {"max_frames": 16, "max_depth": 3},
                    "note": "loaded frame inventory only; no VM stepping; message payloads withheld"}
        if name == "tabs":
            if "id" in a:
                s.switch_tab(a["id"])
            return [{**t, "url": _url(t["url"])} for t in s.tabs]
        if name == "video":
            from webresearch.video import video_view

            rec = await s.get_video(
                a["url"],
                dest_dir=a.get("dest_dir"),
                format=a.get("format"),
                use_session=bool(a.get("use_session", True)),
                max_bytes=a.get("max_bytes"),
                timeout=a.get("timeout"),
            )
            return video_view(rec)
        if name == "read":
            page = s.page
            if page is None:
                raise ValueError("no loaded document")
            offset = a.get("offset", 0)
            if isinstance(offset, bool) or not isinstance(offset, int) or offset < 0:
                raise ValueError("offset must be a nonnegative integer")
            limit = _limit(a.get("limit", 50))
            max_chars = a.get("max_chars", 4000)
            if isinstance(max_chars, bool) or not isinstance(max_chars, int) or not 10 <= max_chars <= 200_000:
                raise ValueError("max_chars must be an integer from 10 to 200000")
            all_blocks = []
            if page.acd is not None:
                for b in page.acd.blocks:
                    if b.type not in _READING_TYPES:
                        continue
                    rendered = _reading_text(b)
                    if rendered:
                        entry = {"type": b.type, "text": rendered}
                        if b.provenance is not None:
                            entry["provenance"] = b.provenance.model_dump()
                        if b.semantic_category is not None:
                            entry["category"] = b.semantic_category
                        if b.confidence is not None:
                            entry["confidence"] = b.confidence
                        if b.content_hash:
                            entry["content_hash"] = b.content_hash
                        all_blocks.append(entry)
            diff_mode = a.get("diff", False)
            if not isinstance(diff_mode, bool):
                raise ValueError("diff must be boolean")
            since = a.get("since_hashes") or []
            if not isinstance(since, list) or not all(isinstance(h, str) for h in since):
                raise ValueError("since_hashes must be a JSON array of content-hash strings")
            # The caller's next cursor: every current block hash, captured
            # BEFORE filtering (Rust read since_hashes semantics).
            cursor_hashes = [blk["content_hash"] for blk in all_blocks if blk.get("content_hash")]
            unhashed = sum(1 for blk in all_blocks if not blk.get("content_hash"))
            had_acd_blocks = bool(all_blocks)
            unchanged = 0
            if diff_mode or since:
                since_set = set(since)
                # Diff-first reading: only blocks whose content hash is NOT in
                # the caller's cursor are returned. Unhashed blocks (page-view
                # fallback) cannot prove unchangedness — they are returned and
                # counted honestly.
                kept = []
                for blk in all_blocks:
                    h = blk.get("content_hash")
                    if h and h in since_set:
                        unchanged += 1
                    else:
                        kept.append(blk)
                all_blocks = kept
            if not all_blocks and not (diff_mode or since):
                # Form-heavy pages can compile zero reading blocks (the ACD
                # keeps controls in its action projection instead). Fall back
                # to the page view, split on paragraph breaks, and say so.
                # In diff mode an empty result means "nothing changed" — the
                # fallback must NOT resurrect the whole page.
                source = "page-view"
                all_blocks = [
                    {"type": "text", "text": part}
                    for part in (page.view or "").split("\n\n")
                    if part.strip()
                ]
            else:
                source = "acd-blocks" if had_acd_blocks else "page-view"
            rows = all_blocks[offset:offset + limit]
            for row in rows:
                if len(row["text"]) > max_chars:
                    row["text"] = row["text"][:max_chars]
                    row["truncated"] = True
            res = {"title": page.title, "url": _url(s.url), "source": source, "blocks": rows,
                   "total": len(all_blocks), "returned": len(rows),
                   "omitted_before": min(offset, len(all_blocks)),
                   "omitted_after": max(0, len(all_blocks) - offset - limit),
                   "next_offset": offset + limit if offset + limit < len(all_blocks) else None,
                   "note": "reading projection; navigation chrome is filtered, use actions for controls"}
            if diff_mode:
                res["diff"] = {
                    "mode": "since_hashes",
                    "cursor": cursor_hashes,
                    "unchanged": unchanged,
                    "unhashed_returned": unhashed,
                    "note": "pass diff.cursor back as since_hashes on the next read to get only changed blocks; "
                            "unhashed blocks are always returned (unchangedness cannot be proven for them)",
                }
            if page.acd is not None and page.acd.collections:
                res["collections"] = [c.model_dump() for c in page.acd.collections]
            return res
        if name == "history":
            entries = s.history
            if "move" in a or "goto" in a:
                if "goto" in a:
                    target = a["goto"]
                else:
                    target = a["move"]
                    if isinstance(target, bool) or not isinstance(target, int) or not -1000 <= target <= 1000:
                        raise ValueError("move must be an integer delta")
                    target = s.index + target
                if isinstance(target, bool) or not isinstance(target, int):
                    raise ValueError("goto must be an integer history index")
                s.index = target  # real traversal: same-document where possible, else stored restore
                page = s.page
                return {"index": s.index, "url": _url(s.url), "title": page.title if page else "",
                        "note": "same-document traversal keeps the JS heap; cross-document restore "
                                "rebuilds the stored document and re-runs its scripts (no bfcache)"}
            limit = _limit(a.get("limit", 100))
            offset = a.get("offset", 0)
            if isinstance(offset, bool) or not isinstance(offset, int) or offset < 0:
                raise ValueError("offset must be a nonnegative integer")
            rows = [{"index": i, "url": _url(p.url), "title": p.title, "current": i == s.index}
                    for i, p in enumerate(entries)]
            return {"entries": rows[offset:offset + limit], "total": len(rows), "current_index": s.index,
                    "returned": len(rows[offset:offset + limit]),
                    "next_offset": offset + limit if offset + limit < len(rows) else None}
        if name == "cookies":
            mode = a.get("values")
            if isinstance(mode, bool):
                want_raw = False
            else:
                want_raw = mode == "raw"
            if want_raw:
                # N8 audited gate: refuse deployment behind allow_secret_reveal,
                # audit every use in the ledger.
                if not self.network.reveal_allowed():
                    raise PermissionError(
                        "cookies values=raw refused: secret reveal is governed by "
                        "the allow_secret_reveal gate (off by default)"
                    )
                self.network.audit_reveal(
                    "cookies_raw", f"origin={_origin(s.url or '')} count={len(getattr(s.client.cookies, 'jar', []) or []) or len(s.client.cookies)}"
                )
                rows = []
                jar = getattr(s.client.cookies, "jar", None)
                if jar is not None:
                    for c in jar:
                        rows.append({"name": c.name, "domain": c.domain, "value": c.value})
                else:
                    for k in s.client.cookies.keys():
                        rows.append({"name": k, "domain": urlsplit(s.url).hostname if s.url else "",
                                     "value": s.client.cookies[k]})
                return {"cookies": rows, "total": len(rows), "returned": len(rows),
                        "audited": True,
                        "note": "values=raw surfaced real cookie values; this call is in the reveal audit log"}
            jar = getattr(s.client.cookies, "jar", None)
            rows = []
            if jar is not None:
                for c in jar:
                    rows.append({"name": c.name, "domain": c.domain, "path": c.path,
                                 "secure": bool(getattr(c, "secure", False)),
                                 "expires": int(getattr(c, "expires", 0) or 0)})
            else:
                host = urlsplit(s.url).hostname if s.url else ""
                names = list(s.client.cookies.keys()) if hasattr(s.client.cookies, "keys") else []
                for n in names:
                    rows.append({"name": n, "domain": host, "path": "/", "secure": False, "expires": 0})
            limit = _limit(a.get("limit", 100))
            return {"cookies": rows[:limit], "total": len(rows), "returned": min(len(rows), limit),
                    "note": "cookie values are never echoed; names/domains/paths only (real values need values=raw + the audited reveal gate)"}
        if name == "wait":
            # Unknown-argument rejection: a wrong param name (e.g. timeout_ms vs
            # timeout) used to be silently dropped, so callers hit the default
            # deadline with no warning. Reject explicitly.
            _WAIT_KEYS = {"url", "ref", "text", "net_idle_ms", "timeout", "timeout_ms", "interval"}
            unknown = sorted(k for k in a if k not in _WAIT_KEYS)
            if unknown:
                raise ValueError(
                    f"wait: unknown argument(s) {unknown}; accepted: {sorted(_WAIT_KEYS)}"
                )
            given = {k for k in ("url", "ref", "text", "net_idle_ms") if k in a}
            if not given:
                raise ValueError("wait needs at least one of: url, ref, text, net_idle_ms")
            # Unified timeout: accept timeout_ms (milliseconds, preferred) or
            # timeout (seconds, back-compat). Never both. ms is the canonical
            # unit across the rest of the surface (net_idle_ms, datadome, etc.).
            if "timeout" in a and "timeout_ms" in a:
                raise ValueError("wait: pass either timeout (seconds) or timeout_ms (milliseconds), not both")
            if "timeout_ms" in a:
                tms = a["timeout_ms"]
                if isinstance(tms, bool) or not isinstance(tms, (int, float)) or not 100 <= tms <= 60_000:
                    raise ValueError("timeout_ms must be 100-60000 milliseconds")
                timeout = float(tms) / 1000.0
            else:
                timeout = a.get("timeout", 15)
                if isinstance(timeout, bool) or not isinstance(timeout, (int, float)) or not 0.1 <= timeout <= 60:
                    raise ValueError("timeout must be 0.1-60 seconds")
            interval = a.get("interval", 0.25)
            if isinstance(interval, bool) or not isinstance(interval, (int, float)) or not 0.05 <= interval <= 2:
                raise ValueError("interval must be 0.05-2 seconds")
            idle_ms = a.get("net_idle_ms", 0)
            if isinstance(idle_ms, bool) or not isinstance(idle_ms, int) or not 0 <= idle_ms <= 60_000:
                raise ValueError("net_idle_ms must be 0-60000")
            url_need, ref_need, text_need = a.get("url", ""), a.get("ref", ""), a.get("text", "")
            if not isinstance(url_need, str) or not isinstance(ref_need, str) or not isinstance(text_need, str):
                raise TypeError("url, ref and text must be strings")
            start = time.monotonic()
            deadline = start + float(timeout)
            last_net = self.network.query(limit=1)["total_observed"]
            last_change = start
            # Cache the action-ref set and refresh only when network activity
            # changes. Previously the full inventory (capped at 1,000,000) was
            # rebuilt on every poll tick while waiting for a ref. Most
            # ref-appearance waits follow a navigation/fetch, so this preserves
            # the common-case semantics at a fraction of the cost. A pure
            # JS-timer DOM mutation with no network is not detected here — use
            # the `watch` mutation stream for that case.
            ref_set = None
            ref_set_net = None

            def _ref_present(net_now):
                nonlocal ref_set, ref_set_net
                if not ref_need:
                    return True
                if ref_set is None or ref_set_net != net_now:
                    ref_set = {x["ref"] for x in self._inventory(0, 1_000_000)["actions"]}
                    ref_set_net = net_now
                return ref_need in ref_set

            while True:
                await asyncio.sleep(interval)
                now = time.monotonic()
                cur_net = self.network.query(limit=1)["total_observed"]
                if cur_net != last_net:
                    last_net, last_change = cur_net, now
                ok_url = (not url_need) or (url_need in (s.url or ""))
                ok_ref = _ref_present(last_net)
                view = s.page.view if (s.page and s.page.view) else ""
                ok_text = (not text_need) or (text_need in view) or (text_need in (s.html or ""))
                ok_idle = (not idle_ms) or ((now - last_change) * 1000 >= idle_ms)
                checks = {"url": ok_url, "ref": ok_ref, "text": ok_text, "net_idle": ok_idle}
                if all(checks.values()):
                    return {"met": True, "elapsed_ms": int((now - start) * 1000), "checks": checks,
                            "text_source": "view" if view else "html",
                            "note": "condition observed on the live session; not verified website success"}
                if now >= deadline:
                    return {"met": False, "elapsed_ms": int((now - start) * 1000), "checks": checks,
                            "text_source": "view" if view else "html",
                            "note": "timeout; latest observation state reported honestly"}
        if name == "gate":
            gate_name = a.get("gate") or a.get("name")
            allowed = a.get("allowed")
            if not isinstance(allowed, bool):
                raise ValueError("gate requires allowed (boolean)")
            if gate_name in ("secret_reveal", "secretReveal"):
                self.network.set_secret_reveal(allowed)
                return {"secret_reveal_allowed": self.network.reveal_allowed(),
                        "audited": True,
                        "note": "reveal-gate transitions are written to the ledger audit log"}
            raise ValueError(
                f"unknown gate '{gate_name}'; supported: secret_reveal (the audited N8 gate)"
            )
        if name == "heap":
            # Unknown-argument rejection, same policy as `wait`: a wrong kwarg
            # must be refused loudly, not silently dropped.
            _HEAP_KEYS = set()
            unknown = sorted(k for k in a if k not in _HEAP_KEYS)
            if unknown:
                raise ValueError(f"heap takes no arguments; got {unknown}")
            # Stage-5 pressure observability. Everything is optional-by-probe:
            # the mini-racer fallback lacks most bindings, so the command
            # reports what the live context can honestly answer.
            ctx = getattr(getattr(s, "current_tab", None), "ctx", None)
            out: dict[str, Any] = {"engine": js_engine(), "available": {}}
            notes: list[str] = []
            if ctx is None:
                notes.append("no live JS context on the active tab; page not opened or realm closed")
            else:
                if hasattr(ctx, "heap_band"):
                    floor, ceil, granted = ctx.heap_band()
                    band = {
                        "floor_bytes": floor, "ceil_bytes": ceil, "granted_bytes": granted}
                    if hasattr(ctx, "requested_limit"):
                        requested = ctx.requested_limit()
                        if requested:
                            band["requested_bytes"] = requested
                            if granted != requested:
                                band["note"] = (
                                    f"requested {requested} bytes, effective {granted}; "
                                    "V8 enforces its own minimum heap, so small caps are nominal — "
                                    "the true envelope ceiling is requested + max(64MiB, requested/2)")
                    out["available"]["heap_band"] = band
                else:
                    notes.append("heap_band not exposed by this engine build")
                if hasattr(ctx, "pressure_epoch"):
                    out["available"]["pressure_epoch"] = ctx.pressure_epoch()
                else:
                    notes.append("pressure_epoch not exposed by this engine build")
                if hasattr(ctx, "external_reported"):
                    out["available"]["external_reported_bytes"] = ctx.external_reported()
                else:
                    notes.append("external reporting not exposed by this engine build")
                if hasattr(ctx, "shrink_fires"):
                    out["available"]["shrink_fires"] = ctx.shrink_fires()
                else:
                    notes.append("shrink pass not exposed by this engine build")
                if hasattr(ctx, "parena_stats"):
                    ram, spill, text = ctx.parena_stats()
                    out["available"]["parena"] = {
                        "ram_bytes": ram, "spill_bytes": spill, "text_bytes": text}
                else:
                    notes.append("parena residency not exposed by this engine build")
            try:
                import doshgentv8_rust as _d8r
                if hasattr(_d8r, "ab_pool_stats_py"):
                    live, peak, allocs, budget = _d8r.ab_pool_stats_py()
                    out["available"]["ab_pool"] = {
                        "live_bytes": live, "peak_bytes": peak,
                        "allocs": allocs, "budget_bytes": budget}
            except ImportError:
                notes.append("pooled ArrayBuffer stats unavailable (facade not built)")
            out["notes"] = notes
            out["note"] = ("pressure_epoch >= 2 means genuine exhaustion was hit this eval; "
                           "spill_bytes > 0 means the cold Parena tail is offloaded to disk")
            return out
        if name == "caps":
            counts, source, probe_note = self._caps_counts(a.get("frame", ""))
            # Truthful manifest (re-audit): capabilities verified against
            # minidom.js + passing engine tests are reported AVAILABLE with
            # evidence; only real, verified gaps are listed as unavailable.
            unavailable = []
            page_available = []
            if counts.get("canvas"):
                page_available.append({
                    "capability": "canvas 2d software raster",
                    "evidence": "drawing ops write real pixels; getImageData/toDataURL readback "
                                "(R1; tests/test_r1_canvas_raster.py)",
                })
                page_available.append({
                    "capability": "webgl software raster + renderer/precision introspection",
                    "evidence": "readPixels (RGBA/UNSIGNED_BYTE), getShaderPrecisionFormat, "
                                "WEBGL_debug_renderer_info (minidom WebGL path)",
                })
            if counts.get("iframe"):
                unavailable.append({"capability": "iframe bfcache parity",
                                    "reason": "frames are separate documents; cross-document restore re-runs scripts"})
            if counts.get("wasm_script"):
                page_available.append({
                    "capability": "wasm execution via the WebAssembly JS API",
                    "evidence": "fuel-metered interpreter, Module/Instance/export calls "
                                "(tests/test_wasm_minidom.py, tests/test_w3_wasm_float.py)",
                })
                unavailable.append({"capability": "wasm execution",
                                    "reason": "scoped to <script type='application/wasm'> tags: they are inert "
                                              "(not fetched/compiled); the WebAssembly JS API IS implemented — "
                                              "run modules from page JS instead"})
            if counts.get("video") or counts.get("audio"):
                unavailable.append({"capability": "media playback/raster",
                                    "reason": "no pixel or audio output; download via the video command"})
            if counts.get("editable"):
                # Doc-drift fix: caret/selection EXISTS (L7 — typing inserts
                # at the caret and replaces the active selection; Selection/
                # Range are real; test_typing_lands_at_caret). The honest
                # residual gap is caret geometry and rich text.
                page_available.append({
                    "capability": "caret/selection in editors",
                    "evidence": "typing inserts at the caret and replaces the active "
                                "selection; Selection/Range real "
                                "(tests/test_engine_apis.py::test_typing_lands_at_caret)",
                })
                unavailable.append({"capability": "caret geometry + rich text in editors",
                                    "reason": "contenteditable is plain text only; caret boxes "
                                              "and selection rects are null (disclosed); no "
                                              "rich-editor model (the select command provides "
                                              "a text-select drag lane)"})
            manifest = {"url": _url(s.url), "counts": counts, "source": source,
                        "tabs": len(s.tabs), "frames": len(s.frame_documents),
                        "dialogs_pending": len(s.dialogs()),
                        "page_unavailable": unavailable,
                        "page_available": page_available,
                        "engine_available": [
                            {"capability": "css floats / position:sticky / flex-wrap distribution",
                             "evidence": "real block-flow engine: float regions, sticky containing blocks, "
                                         "flex wrap rows (tests/test_minidom_layout_upgrades.py)"},
                            {"capability": "workers (W1)",
                             "evidence": "Worker constructor live: script fetch + postMessage/onmessage "
                                         "message channels (single-threaded emulation)"},
                            {"capability": "service worker execution (W2)",
                             "evidence": "register() fetches and EXECUTES the SW script in a "
                                         "ServiceWorkerGlobalScope realm; fetch handlers route page fetches "
                                         "via respondWith (tests/test_w2_service_worker.py)"},
                        ],
                        "engine_gaps": [
                            {"capability": "text shaping/bidi (non-Latin scripts)",
                             "reason": "proportional advance table + kern pairs only; no Unicode bidi algorithm or glyph shaping"},
                            {"capability": "websocket binary frames",
                             "reason": "recorded and counted (base64 evidence), not delivered to JS — disclosed gap"},
                            {"capability": "workers as real OS threads",
                             "reason": "W1 constructors are live but run as single-threaded emulation, not threads"},
                            {"capability": "service worker navigation interception",
                             "reason": "top-level navigation uses host-side strategy simulation (sw.py); "
                                       "in-realm SW fetch interception of page fetches is real (W2)"},
                            {"capability": "pixel-faithful screenshot",
                             "reason": "SVG layout diagram: drawn canvases embed their true "
                                       "PNG pixels (R3) but non-canvas paint stays approximate; "
                                       "not a whole-page pixel raster (see screenshot command)"},
                            {"capability": "canvas text glyphs",
                             "reason": "fillText renders a 5x7 block-glyph microfont — legible, not a font engine (R1 disclosed)"},
                        ],
                        "note": ("; ".join(filter(None, [probe_note,
                             "honest manifest: available items cite engine evidence; unavailable items state why; "
                             "this is not a claim of completeness"])))}
            if a.get("export"):
                export_path = Path(str(a["export"]))
                if not export_path.is_absolute():
                    raise ValueError("export path must be absolute")
                export_path.parent.mkdir(parents=True, exist_ok=True)
                payload = json.dumps(manifest, indent=2, ensure_ascii=False)
                export_path.write_text(payload, encoding="utf-8")
                return {**manifest, "exported_to": str(export_path),
                        "exported_bytes": len(payload.encode("utf-8"))}
            return manifest
        if name == "screenshot":
            ctx = self._context(a.get("frame", ""))
            # Topic 03 M6 — the capture budget: a wedged paint returns a
            # VERDICT, never a hang. The command-lane budget (R_cmd, the
            # screenshot_ms sub-meter) is a bounded eval — the kill
            # surfaces as screenshot_unavailable {reason: "realm_wedged"};
            # agent tooling never steals the page's nav budget.
            try:
                ctx.set_time_limit(10.0)
            except Exception:
                pass
            try:
                svg = ctx.eval("__screenshotSVG()")
            except Exception as exc:
                return {"screenshot_unavailable": {
                    "reason": "realm_wedged",
                    "phase": "screenshot",
                    "budget": {"charged": "R_cmd", "sub_meter": "screenshot_ms",
                               "wall_ms": 10000},
                    "note": f"the paint eval was killed: {type(exc).__name__}: {str(exc)[:160]}"}}
            # Topic 03 M5/E2 — the denial path: the tripwire's
            # screenshot_unavailable verdict travels VERBATIM — no prose,
            # no substitute pixels, no file written. The diagram lane is
            # not a fallback after denial.
            if isinstance(svg, str) and svg.lstrip().startswith("{") and "screenshot_unavailable" in svg[:200]:
                try:
                    return json.loads(svg)
                except Exception:
                    return {"screenshot_unavailable": {"reason": "layout_tampered",
                                                        "phase": "screenshot",
                                                        "note": "verdict body undecodable (defensive)"}}
            if not isinstance(svg, str) or not svg.startswith("<svg"):
                raise ValueError("engine returned no SVG layout diagram")
            dest = Path(a.get("dest_dir") or tempfile.gettempdir())
            dest.mkdir(parents=True, exist_ok=True)
            path = dest / f"dosh-screenshot-{int(time.time() * 1000)}.svg"
            path.write_text(svg, encoding="utf-8")
            # E2: the success path carries the machine metadata contract
            # (emitted by the painting walk) — the host adds only the
            # file/identity fields, never prose.
            try:
                metadata = json.loads(ctx.eval("__captureMetadata()"))
            except Exception:
                metadata = None
            result = {"path": str(path), "bytes": len(svg.encode("utf-8")),
                      "frame": a.get("frame", ""), "url": _url(s.url)}
            if metadata is not None:
                result["metadata"] = metadata
            return result
        if name == "frame.eval":
            expr = a.get("expr", "")
            if not isinstance(expr, str) or not expr or len(expr.encode()) > 65_536:
                raise ValueError("expr must contain 1-65536 bytes")
            ctx = self._context(a.get("frame", ""))
            wrapped = ("(function(){ var v = (" + expr + ");"
                       " try { return JSON.stringify(v); } catch (e) { return String(v); } })()")
            ctx.set_time_limit(0.5)
            try:
                raw = ctx.eval(wrapped)
            except Exception as exc:
                return {"evaluated": False, "error": str(exc)[:500], "realm": "page-frame",
                        "note": "probe expression must be a single JavaScript expression; "
                                "page-realm output is untrusted page data"}
            finally:
                ctx.set_time_limit(-1)
            value = raw if isinstance(raw, str) else ("" if raw is None else str(raw))
            return {"evaluated": True, "value": value[:100_000], "truncated": len(value) > 100_000,
                    "realm": "page-frame",
                    "note": "page-realm probe: observes (and can mutate) the live document; "
                            "output is untrusted page data, not engine verification"}
        if name == "ref":
            stable = a.get("stable", "")
            if not isinstance(stable, str) or not stable:
                raise ValueError("ref needs a stable id (from an action's stable field)")
            matches = [x for x in self._inventory(0, 1_000_000)["actions"] if x.get("stable") == stable]
            if not matches:
                raise ValueError(f"no action with stable id {stable} on this document")
            if len(matches) > 1:
                return {"stable": stable, "ambiguous": True, "matches": matches,
                        "note": "repeated identical controls share one content identity; "
                                "identical siblings carry document-order suffixes (~2, ~3…) "
                                "on both ref and stable — address the suffixed ref directly"}
            hit = matches[0]
            return {"stable": stable, "ref": hit["ref"], "kind": hit["kind"], "label": hit["label"],
                    "disabled": hit["disabled"], "hidden": hit["hidden"],
                    "note": "URL-free identity re-resolved onto the current document; "
                            "the ref changes with URL churn, the stable id does not"}
        if name == "trace":
            if not isinstance(a.get("ref"), str) or not a["ref"]:
                raise ValueError("trace needs a ref to act on")
            before = {x["stable"]: x for x in self._inventory(0, 1_000_000)["actions"]}
            before_net = self.network.query(limit=1)["latest_id"]
            before_log = self.log_seq
            page = await s.act(a["ref"], text=a.get("text", ""), dx=a.get("dx"), dy=a.get("dy"))
            after_list = self._inventory(0, 1_000_000)["actions"]
            after = {x["stable"]: x for x in after_list}
            keep = ("ref", "stable", "kind", "label", "disabled", "hidden")
            added = [{k: x[k] for k in keep if k in x} for x in after.values() if x["stable"] not in before]
            removed = [{k: x[k] for k in keep if k in x} for x in before.values() if x["stable"] not in after]
            changed = [{k: x[k] for k in keep if k in x} for x in after.values()
                       if x["stable"] in before and x != before[x["stable"]]]
            net = self.network.query(after=before_net, limit=50)
            log_matches = [e for e in self.logs if e["id"] > before_log]
            log_rows = [dict(e) for e in log_matches[:50]]
            if not a.get("values", False):
                for row in log_rows:
                    row["message"] = "[withheld; pass values=true to inspect free-form page output]"
            return {"acted": {"ref": a["ref"], "text": a.get("text", "")},
                    "page": {"url": _url(page.url), "status": page.status, "title": page.title},
                    "dom_delta": {"added": added, "removed": removed, "changed": changed,
                                  "stable_before": len(before), "stable_after": len(after)},
                    "network": {"records": net["records"], "returned": net["returned"],
                                "omitted_limit": net["omitted_limit"], "latest_id": net["latest_id"]},
                    "console": {"events": log_rows, "omitted": max(0, len(log_matches) - 50)},
                    "dialogs": s.dialogs(),
                    "note": "one action's full causal footprint; delta is identity-keyed (stable ids), "
                            "ref churn shows as changed entries, not lost controls"}
        if name == "watch":
            ctx = self._context(a.get("frame", ""))
            if "enable" in a:
                if not isinstance(a["enable"], bool):
                    raise ValueError("enable must be boolean")
                if a["enable"]:
                    raw = ctx.eval("__wrWatchInstall()")
                    state = json.loads(raw) if isinstance(raw, str) else {}
                    if not state.get("ok"):
                        raise ValueError(state.get("reason", "watch install failed"))
                    return {"enabled": True, "cap": state.get("cap"),
                            "note": "drain with watch {after, limit}; delivery is microtask-based, "
                                    "so records appear after action passes; the log is host-side only"}
                raw = ctx.eval("__wrWatchDisable()")
                state = json.loads(raw) if isinstance(raw, str) else {}
                return {"enabled": False, "retained": state.get("retained"),
                        "note": "observer disconnected; retained records stay until the next enable resets the log"}
            after = a.get("after", 0)
            if isinstance(after, bool) or not isinstance(after, int) or after < 0:
                raise ValueError("after must be a nonnegative integer")
            limit = _limit(a.get("limit", 50), maximum=200)
            raw = ctx.eval(f"__wrWatchDrain({after}, {limit})")
            data = json.loads(raw) if isinstance(raw, str) else {}
            records = data.get("records", [])
            return {"records": records, "latest_seq": data.get("latest_seq", 0),
                    "enabled": data.get("enabled", False), "retained": data.get("retained", 0),
                    "returned": len(records),
                    "next_after": records[-1]["seq"] if records else after,
                    "omitted_retained": max(0, (data.get("retained", 0)) - len(records)),
                    "note": "engine MutationObserver records; compact node descriptors, never live nodes"}
        if name == "assist":
            return await self._assist(a)
        if name == "sdk.compile":
            from webresearch.sdk import compile_sdk_from_ledger

            return compile_sdk_from_ledger(s, self.store, a.get("origin"))
        if name == "sdk.list":
            from webresearch.sdk import list_sdk_endpoints

            return {"endpoints": list_sdk_endpoints(self.store, a.get("origin"))}
        if name == "sdk.call":
            from webresearch.sdk import call_sdk_endpoint

            return await call_sdk_endpoint(s, self.store, a.get("endpoint", ""), a.get("args") or {})
        if name == "sdk.remove":
            from webresearch.sdk import remove_sdk_endpoint

            return {"name": a["name"], "removed": remove_sdk_endpoint(self.store, a["name"])}
        if name == "step":
            from webresearch.step import step as step_fn

            return await step_fn(s, a.get("action"), a.get("done_condition"))
        if name == "step.reset":
            from webresearch.step import reset as step_reset

            return await step_reset(s, a["url"])
        if name == "cost":
            from webresearch.cost import get_cost_summary

            return {"summary": get_cost_summary(self.store, _limit(a.get("limit", 10)))}
        if name == "cost.record":
            from webresearch.cost import record_cost

            recorded = record_cost(
                self.store, a["origin"],
                tokens_in=a.get("tokens_in", 0), tokens_out=a.get("tokens_out", 0),
                compute_ms=a.get("compute_ms", 0),
                bytes_in=a.get("bytes_in", 0), bytes_out=a.get("bytes_out", 0),
            )
            return {"recorded": recorded, "origin": a["origin"]}
        if name == "cost.history":
            from webresearch.cost import get_cost_history

            return {"entries": get_cost_history(self.store, a.get("origin"), _limit(a.get("limit", 100)))}
        if name == "cost.reset":
            from webresearch.cost import reset_cost_ledger

            return {"deleted": reset_cost_ledger(self.store, a.get("origin"))}
        if name == "contract.assert":
            from webresearch.contract import assert_contract

            assertions = a.get("assertions")
            if not isinstance(assertions, list):
                raise ValueError("assertions must be a JSON array")
            return assert_contract(assertions, url=s.url or "", html=s.html or "")
        if name == "contract.template":
            from webresearch.contract import contract_template

            return contract_template(url=s.url or "", html=s.html or "", limit=_limit(a.get("limit", 10)))
        if name == "research.plan":
            from webresearch.research import create_plan

            return create_plan(self.store, a["topic"], a.get("queries") or [])
        if name == "research.checkpoint":
            from webresearch.research import checkpoint_url

            return checkpoint_url(
                self.store, a["plan_id"], a["url"],
                content=a.get("content", ""), acd_summary=a.get("acd_summary", ""),
            )
        if name == "research.resume":
            from webresearch.research import resume_plan

            return resume_plan(self.store, a["plan_id"])
        if name == "research.track":
            from webresearch.research import track_finding

            return {"tracked": track_finding(self.store, a["plan_id"], a["finding"]), "plan_id": a["plan_id"]}
        if name == "research.list":
            from webresearch.research import list_plans

            return {"plans": list_plans(self.store, _limit(a.get("limit", 100)))}
        if name == "research.delete":
            from webresearch.research import delete_plan

            return {"deleted": delete_plan(self.store, a["plan_id"]), "plan_id": a["plan_id"]}
        if name == "attestation.inspect":
            from webresearch.attestation import inspect_attestation

            return inspect_attestation(s)
        if name == "attestation.handshake":
            from webresearch.attestation import initiate_handshake

            return initiate_handshake(s, self.store, a.get("reason", ""))
        if name == "attestation.resume":
            from webresearch.attestation import detect_wall, resume_handshake

            active = getattr(s, "_active_handshake", None)
            probe_url = getattr(active, "url", "") if active is not None else ""
            resumed = resume_handshake(
                s,
                checkpoint_id=a.get("checkpoint_id", ""),
                cookie_header=a.get("cookie", ""),
                cookies_map=a.get("cookies"),
            )
            if a.get("probe"):
                if not probe_url:
                    resumed["probe"] = {"error": "no guarded URL recorded on the handshake checkpoint"}
                else:
                    page = await s.goto(probe_url)
                    wall_present, wall_kind, _, _ = detect_wall(s.html or "", s.url or "")
                    resumed["probe"] = {
                        "url": _url(s.url), "status": page.status,
                        "wall_present": wall_present, "wall_kind": wall_kind,
                        "clearance": "verified" if not wall_present else "still_walled",
                    }
            return resumed
        if name == "psta.register":
            from webresearch.attestation import register_private_state_token

            return register_private_state_token(
                s,
                origin=a.get("origin", ""),
                issuer=a.get("issuer", ""),
                redemption_record=a.get("token") or a.get("redemption_record") or "",
            )
        if name == "video.transcript":
            from webresearch.video import DEFAULT_MAX_BYTES, DEFAULT_TIMEOUT, get_transcript, transcript_view

            rec = await get_transcript(
                a["url"], s.client,
                dest_dir=a.get("dest_dir"),
                langs=a.get("langs", "en.*"),
                use_session=bool(a.get("use_session", True)),
                max_bytes=int(a.get("max_bytes") or DEFAULT_MAX_BYTES),
                timeout=float(a.get("timeout") or DEFAULT_TIMEOUT),
            )
            return transcript_view(rec)
        if name == "video.audio_only":
            from webresearch.video import DEFAULT_MAX_BYTES, DEFAULT_TIMEOUT, audio_only, video_view

            rec = await audio_only(
                a["url"], s.client,
                dest_dir=a.get("dest_dir"),
                use_session=bool(a.get("use_session", True)),
                max_bytes=int(a.get("max_bytes") or DEFAULT_MAX_BYTES),
                timeout=float(a.get("timeout") or DEFAULT_TIMEOUT),
            )
            return video_view(rec)
        if name == "video.sweep":
            from webresearch.video import DEFAULT_MAX_BYTES, DEFAULT_TIMEOUT, sweep

            return await sweep(
                a["urls"], s.client,
                dest_dir=a.get("dest_dir"),
                use_session=bool(a.get("use_session", True)),
                max_bytes=int(a.get("max_bytes") or DEFAULT_MAX_BYTES),
                total_max_bytes=a.get("total_max_bytes"),
                timeout=float(a.get("timeout") or DEFAULT_TIMEOUT),
                store=self.store,
            )
        raise ValueError(f"unknown command: {name}; use help")

    async def _assist(self, a: dict) -> dict:
        """In-session DevTools walkthrough mirroring the Rust lane's `assist`.

        Inspects the live cookie jar, storage keys, and discovered background
        APIs, then synthesizes a unified replay (cURL) command. Secrets are
        referenced by NAME only and never echoed.
        """
        from urllib.parse import urlsplit

        s = self.session
        goal = a.get("goal") or a.get("value") or "inspect this page and collect tokens"
        parts = urlsplit(s.url or "")
        origin = f"{parts.scheme}://{parts.netloc}" if parts.netloc else (s.url or "")
        steps: list[dict] = []

        steps.append({"index": 1, "title": "Listing page origin",
                      "code_executed": "status",
                      "data_returned": {"origin": origin, "url": s.url or ""}, "ok": True})

        async def step(idx: int, title: str, cmd: str, args: dict) -> dict:
            try:
                data = await self._execute(cmd, args)
                ok = True
            except Exception as exc:  # noqa: BLE001 - surfaced honestly in the step
                data, ok = {"error": f"{type(exc).__name__}: {exc}"}, False
            steps.append({"index": idx, "title": title, "code_executed": cmd,
                          "data_returned": data, "ok": ok})
            return data

        cookies_data = await step(2, "Reading cookies", "cookies", {})
        storage_data = await step(3, "Reading local/session storage keys", "storage", {})
        apis_data = await step(4, "Cataloging discovered background APIs", "net.apis", {})

        cookie_names = [c.get("name") for c in cookies_data.get("cookies", []) if c.get("name")]
        storage_keys = list(storage_data.get("local_keys", []))
        endpoints = apis_data.get("endpoints", []) or []

        artifact = self._synthesize_curl(origin, endpoints, cookie_names, storage_keys)
        steps.append({"index": 5, "title": "Synthesizing unified data-collection command",
                      "code_executed": "assemble(curl from net.apis + cookies + storage)",
                      "data_returned": {"cookie_names": cookie_names, "storage_keys": storage_keys,
                                        "endpoints_used": len(endpoints)}, "ok": True})

        summary = (f"Inspected origin {origin}: {len(cookie_names)} cookie(s), "
                   f"{len(storage_keys)} storage key(s), {len(endpoints)} discovered endpoint(s). "
                   "Synthesized a replay command referencing secrets by name only.")
        return {"goal": goal, "origin": origin, "steps": steps,
                "artifact": artifact, "summary": summary}

    @staticmethod
    def _synthesize_curl(origin: str, endpoints: list, cookie_names: list[str],
                         storage_keys: list[str]) -> str:
        def env_name(raw: str) -> str:
            cleaned = "".join(ch.upper() if ch.isalnum() else "_" for ch in raw)
            return cleaned or "X"

        target = origin
        if endpoints:
            first = endpoints[0]
            if isinstance(first, dict) and first.get("url"):
                target = first["url"]

        if cookie_names:
            pairs = "; ".join(f"{n}=${{{env_name(n)}}}" for n in cookie_names)
            cookie_header = f"-H 'cookie: {pairs}'"
        else:
            cookie_header = "# (no cookies observed on this origin yet)"

        if storage_keys:
            storage_note = "# localStorage tokens to collect from the session: " + ", ".join(storage_keys)
        else:
            storage_note = "# (no localStorage keys observed)"

        return (
            "# --- DOSH UNIFIED DATA-COLLECTION COMMAND ---\n"
            "# Secrets are placeholders ($NAME); fill them from your live session.\n"
            f"{storage_note}\n"
            f"curl '{target}' \\\n  "
            "-H 'content-type: application/json' \\\n  "
            f"{cookie_header}"
        )


    async def run_script(self, source: str, args: dict, *, allow_actions: bool = False) -> dict:
        if not isinstance(source, str) or not source or len(source.encode()) > 65536:
            raise ValueError("source must contain 1-65536 bytes")
        if not isinstance(args, dict) or not isinstance(allow_actions, bool):
            raise ValueError("args must be an object; allow_actions must be boolean")
        if not self.session.html:
            raise ValueError("no loaded document")
        inventory = self._inventory(0, 1_000_000)["actions"]
        # Values, URLs, selectors and hidden form payloads never enter the control realm.
        actions = [{k: x[k] for k in ("ref", "kind", "label", "disabled", "hidden")} for x in inventory]
        page = self.session.page
        reading = "\n".join(
                        _reading_text(block)
                        for block in page.acd.blocks
                        if block.type in _READING_TYPES
                    ) if page and page.acd else ""
        payload = json.dumps({"args": args, "text": reading,
                              "actions": actions, "allow_actions": allow_actions})
        if len(payload.encode()) > 2_000_000:
            raise ValueError("script projection exceeds 2 MB; narrow the document before scripting")
        engine = js_engine()  # raises ValueError on WR_JS_ENGINE=quickjs (banned)
        if engine != "doshgentv8":
            raise RuntimeError(f"unknown engine '{engine}'; only doshgentv8 is built")
        try:
            from doshgentv8 import DoshContext
        except ImportError as e:
            raise RuntimeError(
                "doshgentv8 (V8 facade) is not importable and QuickJS is "
                "banned on this build — no fallback exists. Build the facade: "
                "cd doshgentv8/py && cargo build --release."
            ) from e
        vm = DoshContext()
        vm.set_memory_limit(16 * 1024 * 1024)
        vm.set_max_stack_size(256 * 1024)
        vm.set_time_limit(0.25)
        try:
            vm.eval(f"var __input = {payload};" + _SDK)
            vm.eval("(function(){\n" + source + "\n})()")
            # No promise pumping: the SDK is deliberately synchronous.
            raw = vm.eval("JSON.stringify(__out)")
            if len(raw.encode()) > 16 * 1024 * 1024:
                raise MemoryError("memory limit exceeded")
            if len(raw.encode()) > 1_000_000:
                raise ValueError("script output exceeds 1 MB")
            output = json.loads(raw)
        except Exception as exc:
            return {"evaluated": False, "effects": [], "error": str(exc)[:500], "realm": "isolated-control"}
        if not isinstance(output, dict) or not isinstance(output.get("actions"), list) or not isinstance(output.get("emits"), list):
            raise ValueError("invalid script output envelope")
        if len(output["actions"]) > 20 or len(output["emits"]) > 100:
            raise ValueError("script output budget exceeded")
        # The VM output is untrusted, even when it used our SDK. Gate effects again on the host.
        if output["actions"] and not allow_actions:
            raise ValueError("action permission required")
        effects = []
        valid_refs = {x["ref"] for x in actions if not x["disabled"] and not x["hidden"]}
        for effect in output["actions"]:
            if not isinstance(effect, dict) or not isinstance(effect.get("ref"), str):
                raise ValueError("invalid queued action")
            if effect["ref"] not in valid_refs or not isinstance(effect.get("options"), dict):
                raise ValueError("script queued an unavailable action")
            if effect["options"].keys() - {"text", "dx", "dy"}:
                raise ValueError("unsupported action options")
        for effect in output["actions"]:
            # Re-resolve after every effect; never drive a stale projection after navigation.
            current = {x["ref"] for x in self._inventory(0, 1_000_000)["actions"] if not x["disabled"] and not x["hidden"]}
            if effect["ref"] not in current:
                effects.append({"ref": effect["ref"], "dispatched": False, "reason": "stale or unavailable ref"})
                break
            try:
                await self.session.act(effect["ref"], **effect["options"])
                effects.append({"ref": effect["ref"], "dispatched": True})
            except Exception as exc:
                effects.append({"ref": effect["ref"], "dispatched": False, "error": type(exc).__name__})
                break
        return {"evaluated": True, "emits": output["emits"], "effects": effects, "realm": "isolated-control",
                "note": "dispatch is not verified website success; effects are sequential, not transactional"}

    def close(self):
        if self.closed:
            return
        self.closed = True
        self.network.detach()
        if getattr(self.session.client, "_dosh_runtime_observer", None) is self._observer:
            delattr(self.session.client, "_dosh_runtime_observer")
        self.store.close()


async def run_terminal(database: str | None = None, commands: list[str] | None = None):
    """Line-delimited JSON output for pipes; prompt only on an interactive terminal."""
    import sys

    from webresearch.session import Browser

    browser = Browser()
    session = await browser.create()
    shell = DoshShell(session, database=database)
    session._shell = shell
    try:
        if commands:
            for command in commands:
                print(json.dumps(await shell.execute(command), ensure_ascii=False))
            return
        while True:
            if sys.stdin.isatty():
                print("dosh> ", end="", flush=True)
            line = await asyncio.to_thread(sys.stdin.readline)
            if not line or line.strip() in {"exit", "quit"}:
                break
            if line.strip():
                print(json.dumps(await shell.execute(line.strip()), ensure_ascii=False), flush=True)
    finally:
        shell.close()
        await browser.close_all()
