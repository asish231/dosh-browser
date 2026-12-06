"""Per-origin Cost Ledger — track tokens, compute, network cost per origin.

Real sqlite3 over the workspace ShellStore (``store.conn``); a store-level
``threading.Lock`` serializes writers when present. Errors surface — a cost
ledger that silently drops entries is worse than no ledger.
"""
from __future__ import annotations

import time
from dataclasses import dataclass
from typing import Any


@dataclass
class CostEntry:
    origin: str
    tokens_in: int
    tokens_out: int
    compute_ms: int
    network_bytes_in: int
    network_bytes_out: int
    timestamp: float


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


def _nonneg(value: Any, name: str) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        raise ValueError(f"{name} must be a nonnegative integer")
    return value


def record_cost(
    store: Any,
    origin: str,
    tokens_in: int = 0,
    tokens_out: int = 0,
    compute_ms: int = 0,
    bytes_in: int = 0,
    bytes_out: int = 0,
) -> bool:
    """Record a cost entry for an origin (real INSERT; errors surface)."""
    conn = _conn_of(store)
    if not isinstance(origin, str) or not origin.strip():
        raise ValueError("origin is required for cost.record")
    tokens_in = _nonneg(tokens_in, "tokens_in")
    tokens_out = _nonneg(tokens_out, "tokens_out")
    compute_ms = _nonneg(compute_ms, "compute_ms")
    bytes_in = _nonneg(bytes_in, "bytes_in")
    bytes_out = _nonneg(bytes_out, "bytes_out")
    with _locked(store):
        with conn:
            conn.execute(
                "INSERT INTO cost_ledger "
                "(origin, tokens_in, tokens_out, compute_ms, network_bytes_in, network_bytes_out, timestamp) "
                "VALUES (?, ?, ?, ?, ?, ?, ?)",
                (origin.strip(), tokens_in, tokens_out, compute_ms, bytes_in, bytes_out, time.time()),
            )
    return True


def get_cost_summary(store: Any, limit: int = 10) -> list[dict[str, Any]]:
    """Per-origin cost summary, ordered by total tokens (real GROUP BY)."""
    conn = _conn_of(store)
    if isinstance(limit, bool) or not isinstance(limit, int) or limit < 1:
        raise ValueError("limit must be a positive integer")
    rows = conn.execute(
        """SELECT origin,
                  SUM(tokens_in) AS total_tokens_in,
                  SUM(tokens_out) AS total_tokens_out,
                  SUM(compute_ms) AS total_compute_ms,
                  SUM(network_bytes_in) AS total_bytes_in,
                  SUM(network_bytes_out) AS total_bytes_out,
                  COUNT(*) AS entry_count,
                  MAX(timestamp) AS last_activity
           FROM cost_ledger
           GROUP BY origin
           ORDER BY total_tokens_in + total_tokens_out DESC
           LIMIT ?""",
        (limit,),
    ).fetchall()
    return [
        {
            "origin": r[0],
            "tokens_in": r[1] or 0,
            "tokens_out": r[2] or 0,
            "compute_ms": r[3] or 0,
            "network_bytes_in": r[4] or 0,
            "network_bytes_out": r[5] or 0,
            "entry_count": r[6] or 0,
            "last_activity": r[7] or 0,
        }
        for r in rows
    ]


def get_cost_history(store: Any, origin: str | None = None, limit: int = 100) -> list[dict[str, Any]]:
    """Raw ledger entries, newest first (optionally for one origin)."""
    conn = _conn_of(store)
    if isinstance(limit, bool) or not isinstance(limit, int) or limit < 1:
        raise ValueError("limit must be a positive integer")
    query = (
        "SELECT origin, tokens_in, tokens_out, compute_ms, network_bytes_in, "
        "network_bytes_out, timestamp FROM cost_ledger"
    )
    params: list[Any] = []
    if origin:
        query += " WHERE origin = ?"
        params.append(origin)
    query += " ORDER BY timestamp DESC, rowid DESC LIMIT ?"
    params.append(limit)
    rows = conn.execute(query, params).fetchall()
    return [
        {
            "origin": r[0],
            "tokens_in": r[1],
            "tokens_out": r[2],
            "compute_ms": r[3],
            "network_bytes_in": r[4],
            "network_bytes_out": r[5],
            "timestamp": r[6],
        }
        for r in rows
    ]


def reset_cost_ledger(store: Any, origin: str | None = None) -> int:
    """Reset cost ledger for an origin (or all if origin is None)."""
    conn = _conn_of(store)
    with _locked(store):
        with conn:
            if origin:
                cur = conn.execute("DELETE FROM cost_ledger WHERE origin = ?", (origin,))
            else:
                cur = conn.execute("DELETE FROM cost_ledger")
    return cur.rowcount
