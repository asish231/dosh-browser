# Brief 08 — Skillion Proc Hardening (Fail-Closed RCE Fix)

## Problem (CRITICAL security)
`dosh-browser-core/src/skillion.rs:1162-1166` spawns `Command::new("sh").arg("-c").arg(&artifact_cmd)`. The gate chain is open by default:
1. `verify_ed25519_signature_with_pin` returns `valid: true, "integrity_only_self_signed"` for **any manifest-embedded key** when no operator pin is configured (`skillion.rs:242-247`) — the default state.
2. Empty `manifest.origins` skips the origin check (`skillion.rs:881-883`).
3. Reachable from unauthenticated surfaces: `POST /v1/invoke` (`server.rs:127`), WS bridge (`server.rs:343`), MCP `browser_shell` (`mcp.rs:368`), and the MCP `tools/call` fallthrough that dispatches ANY unknown tool name to the shell (`mcp.rs:414-431`).
4. No auth on the REST API at all (`server.rs:85-92`); attach WS has no Origin check (`server.rs:227-228`).
5. Proc timeout verdict bug: `skillion::test_proc_runner_wall_ms_timeout_kills_hanging_child` fails — timeout kill writes no `error` audit verdict.
6. Python side: auth off by default (`server.py:259`), `--host 0.0.0.0` allowed (`cli.py:21`), tenant bypass via `x-tenant-id` (`server.py:268-273`), file exfil via `upload.file_path` (`server.py:655` → `session.py:1274`), arbitrary `dest_dir` writes.

## What the research must answer
1. **Fail-closed gate design:** the complete policy lattice for `proc` skillions: (a) reject `integrity_only_self_signed` for ANY OS-subprocess capability outright; (b) operator pin enrollment ceremony (how the pin gets set — env? file with 0600? interactive command?); (c) per-install consent record in the `skillion_audit` ledger; (d) capability broker default-deny ∩ session gates already exists — verify how `proc_allowed` is set today (grep) and design the closed default. Derive the state machine: install → verify → gate → run → timeout/kill → verdict, with every transition's failure mode explicitly `deny` (prove no path reaches spawn without an explicit operator grant — enumerate the paths).
2. **Command surface reduction:** `sh -c` executes arbitrary shell; alternatives: argv-array exec (no shell), allowlist binaries, seccomp-style restriction feasibility in pure Rust (std::process limits), cwd/env scrubbing. Derive what each removes from the attack surface (enumerate metacharacter classes the argv path eliminates).
3. **Transport auth design:** token model for `/v1/*` + attach WS (shared secret? per-session capability tokens minted at session creation — compose with the registry lease/fencing story in `registry.rs`); Origin check on WS upgrade; the MCP fallthrough removal (only advertised tools dispatch — derive the tool-name resolution order that keeps `browser_shell` behind its own explicit consent).
4. **Python parity:** default-deny when `--host` is non-loopback; tenant derived only from token; upload/download dest_dir allowlist.
5. **Math/logic proof required:** enumerate and prove the gate closure: model the system as states {install_pending, verified_integrity_only, verified_pinned, gated_origin_ok, gated_proc_allowed, spawn} — show the reachable-state set from the default configuration under attacker control of manifest+HTTP (the proof is a reachability argument: derive that `spawn` is unreachable without an operator-side transition).
6. **Acceptance tests:** the failing proc-timeout test becomes the honest-verdict criterion; new tests: self-signed proc install refused (both lanes), auth-required 401 on /v1/* without token, WS origin rejection, fallthrough tool name refused.

## Success looks like
A security design doc: the gate lattice with reachability proof, the auth model, the command-surface reduction, exact code changes (file:line), the audit-ledger schema additions, and the test matrix — the kind of doc a reviewer could accept as the fix contract.
