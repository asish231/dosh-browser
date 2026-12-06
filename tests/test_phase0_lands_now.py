"""Phase 0 lands-now regression tests (from the 2026-11-29 research program).

Covers the three surgical fixes that landed as one-PR items:

1. The stale site-packages minidom husk purge + drift gates (topic 03's H0'):
   a stale 448KB copy of webresearch/engine/minidom.js (10,520 lines, missing
   the ``__HOST_TOKEN`` security gate) sat in site-packages shadowed by the
   editable install. It is purged; these gates fail loudly if a stale copy
   ever wins the import again.

2. The screenshot honesty note (topic 03's C1): shell.py's screenshot note
   claimed "no canvas pixels" while the very function it documents embeds
   canvas pixels as PNG data URLs (R3). The false disclosure is fixed; this
   pins it.

3. The loom reattach dead-code repair (topic 04's BLOCKER B1): checkpoints
   minted on eviction carry the ``loom_{session_id}_{ts}`` prefix but the
   restore matcher looked for ``startswith(session_id)`` — the match could
   never hit, so reattach silently produced a fresh empty session. The
   matcher is fixed; this regression proves the restore actually happens.
"""

from __future__ import annotations

import asyncio

import pytest

from webresearch.loom import LoomDaemon, connect_and_send
from webresearch.shell import DoshShell


# --- 1. Engine-lane drift gates (the H0' purge) ---


def test_engine_module_resolves_to_repo_not_stale_sitepackages():
    """The engine must load from the repo (editable install), never a stale
    site-packages husk. If a future install method lets a stale copy win the
    import, this fails before anything else can misbehave silently."""
    import webresearch.engine.runtime as runtime

    path = runtime.__file__
    assert "site-packages" not in path, (
        f"webresearch.engine loaded from {path} — a stale site-packages copy is "
        "winning over the repo; re-install with the editable path"
    )


def test_minidom_js_carries_host_token_gate():
    """Content gate: the loaded minidom.js must contain the __HOST_TOKEN
    trusted-event gate. The purged husk's FIRST missing hunk was exactly this
    gate — if a stale copy ever loads again, this assertion trips."""
    from webresearch.engine.runtime import MINIDOM_JS

    assert "__HOST_TOKEN" in MINIDOM_JS, (
        "loaded minidom.js is stale: the __HOST_TOKEN trusted-event security "
        "gate is missing"
    )


def test_minidom_js_is_the_repo_copy():
    """The runtime's embedded minidom.js must be byte-identical to the repo
    file next to it (no drift between what tests edit and what pages run)."""
    from pathlib import Path

    import webresearch.engine.runtime as runtime

    repo_copy = Path(runtime.__file__).with_name("minidom.js").read_text(encoding="utf-8")
    assert runtime.MINIDOM_JS == repo_copy


# --- 2. Screenshot honesty note (the false disclosure) ---


def test_screenshot_note_does_not_falsely_deny_canvas_pixels():
    """The screenshot result must not falsely deny canvas pixels — the
    engine embeds canvas pixels as PNG data URLs (R3). The whole host-note
    prose is now dead (Topic 03 M5/E2): the machine metadata contract
    (rastered.canvases counts the embedded canvases) replaces prose, and
    the ONLY remaining prose literals are the command help line (which
    honestly describes the command) — never a result field."""
    import inspect

    import webresearch.shell as shell

    src = inspect.getsource(shell)
    for needle in ("no canvas pixels", "canvas pixels embedded as PNG data URLs"):
        hits = [line for line in src.splitlines() if needle in line]
        assert not hits, f"the result-prose literal must be gone: {hits}"


# --- 3. Loom reattach restore regression (the dead-code repair) ---


@pytest.mark.asyncio
async def test_reattach_restores_checkpointed_session(tmp_path):
    """Eviction checkpoints as loom_{sid}_{ts}; reattaching with the same id
    must FIND and restore that checkpoint. Before the repair the matcher
    compared loom_-prefixed ids with startswith(session_id) — never a match —
    so reattach silently created a fresh empty session."""
    import os
    import secrets

    sock = f"/tmp/dosh_test_p0_{secrets.token_hex(4)}.sock"
    db = str(tmp_path / "loom.sqlite")
    daemon = LoomDaemon(socket_path=sock, db_path=db, max_live=2, ttl_seconds=300)
    await daemon.start()
    try:
        r1 = await connect_and_send(sock, {"op": "attach"})
        sid = r1["session_id"]
        # Evict it by overflowing the LRU (evict checkpoints it first).
        for _ in range(3):
            await connect_and_send(sock, {"op": "attach"})

        # The checkpoint row must exist with the loom_ prefix.
        store = daemon.registry._get_store()
        rows = store.list_checkpoints()
        prefixed = [r for r in rows if r.get("id", "").startswith(f"loom_{sid}_")]
        assert prefixed, (
            f"expected a loom_{sid}_* checkpoint row after eviction; rows: "
            f"{[r.get('id') for r in rows]}"
        )

        r2 = await connect_and_send(sock, {"op": "attach", "session_id": sid})
        assert r2["ok"] is True
        assert r2["session_id"] == sid
        assert r2["restored"] is True, (
            "reattach to a checkpointed session must restore, not silently "
            "create a fresh empty session"
        )
    finally:
        await daemon.stop()
