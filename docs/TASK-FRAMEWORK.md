# The Task-Session Framework (tmux for browser work)

A **task** is the browser lane's equivalent of a tmux session: a durable,
named unit of work that binds a goal to a live browser session, carries a
checkpoint lineage (tmux-resurrect), a progress timeline, and a lease with a
fencing token so multiple models can work the same queue without clobbering
each other.

## The tmux mapping

| tmux | dosh |
|---|---|
| `tmux new-session` | `task.create {goal, url?}` |
| `tmux attach <name>` | `task.attach {id, holder}` — restores the latest lineage checkpoint into the current session and takes the lease |
| detach | `task.pause {id, note?}` — checkpoints first, so the task survives the shell |
| tmux-resurrect save | `task.checkpoint {id, note?}` |
| session dies with the server | the task row + checkpoints live in SQLite (`--database`); any later process resumes |
| `tmux ls` | `dosh task ls` |
| `tmux kill-session` | `task.complete {id, result?}` / `task.fail {id, reason?}` |
| cleanup | `task.gc {status?, older_than_hours?}` |

Two runtimes share the same task store:

- **Shell lane**: `dosh shell --database <db>` (interactive or `-c` commands)
- **Server lane**: `dosh serve` + `/v1/attach` WS — every shell command,
  including all `task.*` commands, is dispatched over the bridge
  (`run_bridge_command` → `execute_command`), so attached clients manage
  tasks in the registry sessions.
- **CLI lane**: `dosh task <sub>` (default store `$DOSH_DB` or
  `~/.dosh/shell.db`): `ls`, `new <goal>`, `attach <id>`, `pause <id>`,
  `checkpoint <id>`, `note <id> <text>`, `status <id>`, `log <id>`,
  `complete <id>`, `fail <id>`, `gc`, or pass-through
  `dosh task <cmd> k=v...`.

## Stability: lease + fencing

Models attach to tasks concurrently. The rules:

- **Lease**: `task.attach` / `task.lease acquire` grants a holder a
  lease (default 10 min TTL). A live lease refuses other holders
  (`attach` names the holder and the seconds left). Expired leases are
  stealable.
- **Fencing token**: every grant bumps the task's `fencing_epoch`. The
  holder passes the token on mutations (`fencing` argument); a stale
  token is refused with the current epoch — an old worker that resumed
  after a pause cannot overwrite a newer worker's state. This mirrors
  the session's existing ActionGateway epoch-fencing contract.

## Retention

- Each task keeps its last **5 lineage checkpoints** (older checkpoint
  rows are pruned from the store — the lineage is the truth).
- `task.note` keeps the last 200 notes.
- `task.gc {status?, older_than_hours?}` deletes finished/old tasks and
  prunes their checkpoint rows.

## The workflow (end-to-end, verified live)

```
$ dosh task new "Collect Booking.com hotel listings and summarize"
{ "task": { "id": "task-...", "status": "created", ... } }

$ dosh shell --database ~/.dosh/shell.db -c 'task.attach {"id":"task-...","holder":"model-a"}'
$ dosh shell --database ~/.dosh/shell.db -c 'open {"url":"https://www.booking.com/searchresults.html?ss=New+York"}'
$ dosh shell --database ~/.dosh/shell.db -c 'task.pause {"id":"task-...","note":"first pass done"}'

# ... any time later, any machine/process ...

$ dosh shell --database ~/.dosh/shell.db -c 'task.attach {"id":"task-...","holder":"model-b"}'
# → the paused Booking session (cookies incl. the challenge clearance
#   token + DOM) is restored into this fresh process; read/act continue
$ dosh shell --database ~/.dosh/shell.db -c 'task.complete {"id":"task-...","result":"..."}'
```

Because the resume path rides `apply_checkpoint_to_session` (the same
restore core as the `restore` command), the cleared `aws-waf-token` /
session cookies from the earlier pass are live in the new process — the
task continues as if the browser never closed.

## Command surface (17)

`task.create`, `task.attach`, `task.resume` (alias), `task.checkpoint`,
`task.pause`, `task.note`, `task.log`, `task.list`, `task.status`,
`task.complete`, `task.fail`, `task.lease`, `task.gc`,
`task.edit`, `task.revert`, `task.merge`, `task.record`

### New since the first release

- **task.edit**: edit goal/name on open tasks (closed tasks are immutable)
- **task.revert**: restore an EARLIER lineage checkpoint (1-based index or
  checkpoint id; default: previous = undo the latest state)
- **task.merge**: absorb a finished/failed subtask — result + tail notes
  land as attributed entries, latest checkpoint adopted, source closed
- **task.record**: flow recorder — start/stop capturing shell commands,
  save the flow as a replayable skill (the DevTools Recorder equivalent)
- **Auto-checkpointing**: running tasks get a safety-net checkpoint every
  8 navigations
- **Atomic lease**: a conditional SQL UPDATE closes the cross-process race
- **Live resource status**: task.status reports V8 heap (used/total/limit),
  DOM bytes, document epoch, tabs, frames, timers, net records, wasm fuel

## Implementation map

| Piece | Location |
|---|---|
| Lifecycle + lease/fencing/retention logic | `dosh-browser-core/src/task.rs` |
| `tasks` SQLite table + store fns | `shell.rs` (`save_task`/`get_task`/`list_tasks`/`delete_task`) |
| Restore core shared with `restore` | `shell.rs` `apply_checkpoint_to_session` |
| Shell command arms | `shell.rs` (`task.*` arms) |
| CLI (`dosh task ...`) | `bin/dosh.rs` |
| Tests | `task.rs` tests: cross-process resume, lease fencing, lineage cap |

Python-lane parity is a follow-up (the Rust lane is the primary product).
