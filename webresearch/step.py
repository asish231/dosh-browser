"""Agent-Native Step API for RL/Evaluation.

``step(action) -> {observation, delta, done, reward_events}`` — an
RL-environment interface on top of the session. Actions execute through the
real host action lane (``Session.act``); observations are measured before
and after, and the delta is identity-keyed (stable ids), so ref churn shows
as changed entries, not lost controls. Errors propagate honestly.
"""
from __future__ import annotations

from dataclasses import asdict, dataclass
from typing import Any


@dataclass
class RewardEvent:
    kind: str
    signal: int
    description: str


def _action_rows(session: Any) -> list[dict[str, Any]]:
    surface = session.action_surface(max_actions=100_000)
    return [
        {"ref": a.ref, "stable": a.stable, "kind": a.kind, "label": a.label,
         "disabled": a.disabled, "hidden": a.hidden}
        for a in surface.actions
    ]


def _acd_blocks(session: Any) -> list[dict[str, Any]]:
    page = getattr(session, "page", None)
    acd = getattr(page, "acd", None)
    if acd is None:
        return []
    return [b.model_dump() for b in acd.blocks]


def _identity_delta(before: list[dict], after: list[dict]) -> dict[str, Any]:
    old = {x["stable"]: x for x in before if x.get("stable")}
    new = {x["stable"]: x for x in after if x.get("stable")}
    keep = ("ref", "stable", "kind", "label", "disabled", "hidden")

    def slim(x: dict) -> dict:
        return {k: x[k] for k in keep if k in x}

    added = [slim(x) for k, x in new.items() if k not in old]
    removed = [slim(x) for k, x in old.items() if k not in new]
    changed = [slim(x) for k, x in new.items() if k in old and x != old[k]]
    return {
        "actions_added": added,
        "actions_removed": removed,
        "actions_changed": changed,
        "added_count": len(added),
        "removed_count": len(removed),
        "changed_count": len(changed),
        "stable_before": len(old),
        "stable_after": len(new),
    }


async def step(
    session: Any,
    action: dict[str, Any] | None = None,
    done_condition: str | None = None,
) -> dict[str, Any]:
    """Execute one agent step: apply action, observe delta, compute rewards."""
    shell = getattr(session, "_shell", None)
    url_before = getattr(session, "url", "") or ""
    actions_before = _action_rows(session)
    net_cursor = shell.network.query(limit=1)["latest_id"] if shell is not None else 0
    log_cursor = shell.log_seq if shell is not None else 0

    action_error = None
    acted = None
    if action:
        if not isinstance(action, dict):
            raise ValueError("action must be a JSON object with a ref")
        ref = action.get("ref")
        if not isinstance(ref, str) or not ref:
            raise ValueError("action needs a ref from the action surface")
        try:
            page = await session.act(
                ref,
                text=action.get("text") or "",
                dx=action.get("dx"),
                dy=action.get("dy"),
            )
            acted = {"ref": ref, "url": getattr(page, "url", ""), "status": getattr(page, "status", None)}
        except Exception as exc:
            action_error = f"{type(exc).__name__}: {exc}"

    actions_after = _action_rows(session)
    url_after = getattr(session, "url", "") or ""

    network_delta: list[dict] = []
    console_delta: list[dict] = []
    if shell is not None:
        network_delta = shell.network.query(after=net_cursor, limit=50)["records"]
        console_delta = [
            {"id": e["id"], "level": e["level"], "message": e["message"]}
            for e in shell.logs if e["id"] > log_cursor
        ][:50]

    observation = {
        "url": url_after,
        "acd_blocks": _acd_blocks(session),
        "actions_after": actions_after,
        "network_delta": network_delta,
        "console_delta": console_delta,
    }

    delta = _identity_delta(actions_before, actions_after)
    delta["url_changed"] = url_before != url_after
    delta["url_before"] = url_before
    delta["url_after"] = url_after
    delta["network_records"] = len(network_delta)
    delta["console_messages"] = len(console_delta)
    delta["action_error"] = action_error
    delta["acted"] = acted

    done = False
    if done_condition:
        page = getattr(session, "page", None)
        view = getattr(page, "view", "") or ""
        done = done_condition in url_after or done_condition in view

    reward_events: list[dict] = []
    if action_error:
        reward_events.append(asdict(RewardEvent(
            kind="action_failed", signal=-5, description=action_error,
        )))
    if action and not action_error:
        reward_events.append(asdict(RewardEvent(
            kind="action_executed", signal=1,
            description=f"host-lane dispatch completed for {action.get('ref')}; website outcome unverified",
        )))
    if done:
        reward_events.append(asdict(RewardEvent(
            kind="done_condition_met", signal=10,
            description=f"done_condition '{done_condition}' observed",
        )))
    if not action:
        reward_events.append(asdict(RewardEvent(
            kind="noop", signal=0, description="no action supplied; observation only",
        )))

    return {
        "observation": observation,
        "delta": delta,
        "done": done,
        "reward_events": reward_events,
    }


async def reset(session: Any, url: str) -> dict[str, Any]:
    """Reset environment to initial state (for episodic RL) via a real goto.

    Navigation errors propagate — a reset that silently failed would poison
    every subsequent episode.
    """
    if not isinstance(url, str) or not url:
        raise ValueError("reset needs a url")
    page = await session.goto(url)
    return {
        "url": getattr(session, "url", ""),
        "status": getattr(page, "status", None),
        "acd_blocks": _acd_blocks(session),
        "actions": _action_rows(session),
        "network_delta": [],
        "console_delta": [],
        "note": "fresh navigation through the owned document lifecycle; prior episode state is gone",
    }
