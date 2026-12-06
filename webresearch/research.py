"""Research Orchestrator — structured multi-page research with deduplication.

Real sqlite3 over the workspace ShellStore (``store.conn``). Plans and
checkpoints persist; errors surface instead of silently returning empty.
"""
from __future__ import annotations

import hashlib
import json
import time
import uuid
from dataclasses import dataclass, field
from typing import Any


@dataclass
class ResearchPlan:
    id: str
    topic: str
    queries: list[str] = field(default_factory=list)
    visited_urls: list[str] = field(default_factory=list)
    findings: list[dict[str, Any]] = field(default_factory=list)
    created_at: float = 0.0
    updated_at: float = 0.0


def _now_secs() -> float:
    return time.time()


def _conn_of(store: Any):
    conn = getattr(store, "conn", None) if store is not None else None
    if conn is None:
        raise ValueError("store must expose a sqlite3 connection (.conn)")
    return conn


class _nullcontext:
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


def _locked(store: Any):
    lock = getattr(store, "lock", None)
    return lock if lock is not None else _nullcontext()


def create_plan(store: Any, topic: str, queries: list[str]) -> dict[str, Any]:
    """Create a new research plan (unique id, real INSERT)."""
    conn = _conn_of(store)
    if not isinstance(topic, str) or not topic.strip():
        raise ValueError("topic is required for research.plan")
    if not isinstance(queries, list) or not all(isinstance(q, str) for q in queries):
        raise ValueError("queries must be a JSON array of strings")
    plan_id = f"research_{uuid.uuid4().hex[:12]}"
    now = _now_secs()
    with _locked(store):
        with conn:
            conn.execute(
                "INSERT INTO research_plans "
                "(id, topic, queries_json, visited_urls_json, findings_json, created_at, updated_at) "
                "VALUES (?, ?, ?, ?, ?, ?, ?)",
                (plan_id, topic.strip(), json.dumps(queries), "[]", "[]", now, now),
            )
    return {
        "id": plan_id,
        "topic": topic.strip(),
        "queries": queries,
        "created_at": now,
    }


def get_plan(store: Any, plan_id: str) -> dict[str, Any] | None:
    """Get a research plan by ID (None when absent — not an error)."""
    conn = _conn_of(store)
    row = conn.execute(
        "SELECT id, topic, queries_json, visited_urls_json, findings_json, created_at, updated_at "
        "FROM research_plans WHERE id = ?",
        (plan_id,),
    ).fetchone()
    if row is None:
        return None
    return {
        "id": row[0],
        "topic": row[1],
        "queries": json.loads(row[2] or "[]"),
        "visited_urls": json.loads(row[3] or "[]"),
        "findings": json.loads(row[4] or "[]"),
        "created_at": row[5],
        "updated_at": row[6],
    }


def checkpoint_url(
    store: Any,
    plan_id: str,
    url: str,
    content: str = "",
    acd_summary: str = "",
) -> dict[str, Any]:
    """Record a checkpointed URL visit (dedup by URL within the plan)."""
    conn = _conn_of(store)
    if not isinstance(url, str) or not url.strip():
        raise ValueError("url is required for research.checkpoint")
    plan = get_plan(store, plan_id)
    if plan is None:
        raise ValueError(f"plan '{plan_id}' not found")
    if url in plan["visited_urls"]:
        return {"already_visited": True, "url": url}

    content_hash = hashlib.sha256(content.encode()).hexdigest()[:16] if content else ""
    now = _now_secs()
    with _locked(store):
        with conn:
            conn.execute(
                "INSERT INTO research_checkpoints (plan_id, url, content_hash, acd_summary, timestamp) "
                "VALUES (?, ?, ?, ?, ?)",
                (plan_id, url, content_hash, acd_summary, now),
            )
            urls = plan["visited_urls"] + [url]
            conn.execute(
                "UPDATE research_plans SET visited_urls_json = ?, updated_at = ? WHERE id = ?",
                (json.dumps(urls), now, plan_id),
            )
    return {"checkpointed": True, "url": url, "content_hash": content_hash}


def list_checkpoints(store: Any, plan_id: str) -> list[dict[str, Any]]:
    """Checkpoint rows for a plan, oldest first."""
    conn = _conn_of(store)
    rows = conn.execute(
        "SELECT url, content_hash, acd_summary, timestamp FROM research_checkpoints "
        "WHERE plan_id = ? ORDER BY timestamp ASC, rowid ASC",
        (plan_id,),
    ).fetchall()
    return [
        {"url": r[0], "content_hash": r[1], "acd_summary": r[2], "timestamp": r[3]}
        for r in rows
    ]


def resume_plan(store: Any, plan_id: str) -> dict[str, Any]:
    """Resume a research plan — get next query."""
    plan = get_plan(store, plan_id)
    if plan is None:
        return {"error": f"plan '{plan_id}' not found"}
    visited_count = len(plan["visited_urls"])
    findings_count = len(plan["findings"])
    total_queries = len(plan["queries"])
    next_query = plan["queries"][visited_count] if visited_count < total_queries else None
    return {
        "plan_id": plan_id,
        "topic": plan["topic"],
        "visited_count": visited_count,
        "findings_count": findings_count,
        "next_query": next_query,
        "is_complete": visited_count >= total_queries,
    }


def track_finding(store: Any, plan_id: str, finding: dict[str, Any]) -> bool:
    """Track a finding in a research plan (False only when the plan is absent)."""
    conn = _conn_of(store)
    if not isinstance(finding, dict):
        raise ValueError("finding must be a JSON object")
    plan = get_plan(store, plan_id)
    if plan is None:
        return False
    findings = plan["findings"] + [finding]
    now = _now_secs()
    with _locked(store):
        with conn:
            conn.execute(
                "UPDATE research_plans SET findings_json = ?, updated_at = ? WHERE id = ?",
                (json.dumps(findings), now, plan_id),
            )
    return True


def delete_plan(store: Any, plan_id: str) -> bool:
    """Delete a research plan and its checkpoints."""
    conn = _conn_of(store)
    with _locked(store):
        with conn:
            cur = conn.execute("DELETE FROM research_plans WHERE id = ?", (plan_id,))
            conn.execute("DELETE FROM research_checkpoints WHERE plan_id = ?", (plan_id,))
    return cur.rowcount > 0


def list_plans(store: Any, limit: int = 100) -> list[dict[str, Any]]:
    """List all research plans, most recently updated first."""
    conn = _conn_of(store)
    if isinstance(limit, bool) or not isinstance(limit, int) or limit < 1:
        raise ValueError("limit must be a positive integer")
    rows = conn.execute(
        "SELECT id, topic, created_at, updated_at FROM research_plans "
        "ORDER BY updated_at DESC LIMIT ?",
        (limit,),
    ).fetchall()
    return [
        {"id": r[0], "topic": r[1], "created_at": r[2], "updated_at": r[3]}
        for r in rows
    ]
