# Critique B — 10-agent-memory-semantic-query (v1)

Role: CRITIC B (feasibility/engineering). Method: every attack below was verified against the repo this turn by grep + targeted reads (all file:line citations are my own measurements unless attributed). Fronts: (1) the persistence precondition, (2) the 5-table schema joins, (3) the BM25 engine's placement and index, (4) the monitor coroutine riding loom's loop, (5) the privacy contract vs the real persistence surfaces.

---

## Attacks

### Attack 1 — The persistence precondition is WORSE than the research found: the loom daemon alone does NOT persist the memory tables (BLOCKER)

**Claim under attack.** 02-research.md (H2, "single local SQLite DB" section): *"Cross-session memory therefore requires the loom daemon (production launch: `webresearch/cli.py:20-29`, `serve --daemon`) or `WR_SESSION_DB` to be set; without it, the second-visit recall promise silently no-ops."* Counterexample 8 repeats it: *"DoshShell without loom/WR_SESSION_DB is in-memory and scheduler-less."*

**Attack.** The disjunction "loom daemon OR WR_SESSION_DB" is false in the daemon half. Under the daemon there are **two separate ShellStore objects**: the *registry's* store and each *session's shell's* store. They are different connections to different files (one of them `:memory:`), and the proposed 5 memory tables would live on the wrong one.

**Evidence (all read this turn).**
- `webresearch/session.py:293-298` — `Session.shell` property creates `DoshShell(self)` with **no `database` argument**.
- `webresearch/shell.py:459-467` — `DoshShell.__init__` resolves `path = database if database is not None else (os.environ.get("WR_SESSION_DB") or None)`; comment: *"Default stays in-memory."*
- `webresearch/shell.py:139-140` — `ShellStore.__init__` → `sqlite3.connect(str(path) if path is not None else ":memory:")`; `self.persistent = path is not None` (`:148`).
- `webresearch/loom.py:87-91` — the registry lazily creates its **own** `ShellStore(self._db_path)` at `~/.dosh/loom.sqlite` (`:43-47`).
- `webresearch/loom.py:258-283` — `_checkpoint_and_close_locked` writes checkpoints via `entry.store or self._get_store()`, i.e. the **registry's** store — never the shell's store. Nothing anywhere assigns `shell.store = entry.store` (grep `shell.store` in loom.py: only `:60`/`:263` on `SessionEntry.store`).
- `webresearch/cli.py:16-31` — `serve --daemon` sets no `WR_SESSION_DB`, takes no DB flag (grep `environ[` in loom.py/cli.py: no hits).
- The `db` command reads the shell's own store only: `webresearch/shell.py:786-787` (`self.store.query(...)`); store authorizer at `:270-283`.

**Consequence.** In the exact production launch the research names (`serve --daemon`), the 5 tables would be created in **both** stores (the schema block runs at every `ShellStore.__init__`, `shell.py:151-200`) but populated in the per-session `:memory:` store — cross-session recall silently no-ops in **both** default deployment modes (stdio without `WR_SESSION_DB`: `:memory:`; daemon without `WR_SESSION_DB`: per-session `:memory:`). An implementer following 02-research.md ships `memory.*` commands that pass the fixture test (explicit path) and then evaporate in production.

**Every surface that must change for the 5 tables to persist (enumerated):**
1. `webresearch/shell.py:151-200` — ShellStore schema block: 5 tables + indexes (this part is as proposed).
2. **Write-path wiring (the missed one):** `webresearch/session.py:293-298` (`DoshShell(self)` — no database) and `webresearch/loom.py:129-131, 206-208` (`Session(client, sid)` — no database). Either plumb `database=` from the daemon into the shell, or route memory writes to the registry store (new DoshShell↔registry coupling). Without one of these, hooks fire into `:memory:`.
3. `webresearch/cli.py` `serve --daemon` — needs a `--db` flag or a documented `WR_SESSION_DB` default for the daemon process; today nothing sets it.
4. `webresearch/shell.py:786-787` — the `db` command must point at the persistent store for "inspectable" to be true; today it reaches the shell's `:memory:` store under the daemon.
5. Loom checkpoint path (`loom.py:258-283`) is a **red herring** for memory: it is a different connection (registry store), and restore is dead code anyway — checkpoint ids are `loom_{sid}_{ts}` (`loom.py:263`) while `_restore_locked` matches `row.get("id","").startswith(session_id)` (`loom.py:204`); `"loom_s_ab_123".startswith("s_ab")` is False (S15, `docs/AUDIT-SECURITY-2026-11-29.md:60`). Memory must not ride checkpoint/restore (research said this; my read shows even the checkpoint store is unreachable from the shell).
6. **Concurrency surface:** once a persistent file is shared by the daemon (monitor coroutine + session commands) and possibly the MCP-stdio process (`WR_SESSION_DB`), there are **no** `PRAGMA journal_mode`/`busy_timeout` settings anywhere (grep over shell.py/loom.py/loom_journal.py/profile.py: zero hits) — default rollback journal, unmitigated `SQLITE_BUSY`. One line (WAL + busy_timeout) fixes it, but it must be named and tested.
7. Rust mirror `dosh-browser-core/src/shell.rs:144-196` — lane-parity decision (see Attack 3).

**Severity: BLOCKER** — not unbuildable, but the proposal's ~600–900 LOC estimate (H2 Feasibility) omits items 2–6 entirely, and the research's stated remediation is factually wrong for the daemon half. v2 must restate the precondition as: *cross-session memory persists only when the shell's store gets an explicit path (`WR_SESSION_DB` or plumbed `database=`); the loom daemon alone gives persistence only to checkpoint rows in loom.sqlite, which the shell cannot read or write.*

---

### Attack 2 — `site_regions` cannot be keyed as proposed: the `region_kind` domain is empty by construction, and no stable-region signature is inventable from today's block emissions without a schema amendment (MAJOR)

**Claim under attack.** 01-proposal.md H2, table 1: *"`site_regions(origin, region_kind, block_hashes_json, first_seen, last_seen)` — multisets of block content hashes for stable regions (nav/footer/boilerplate), auto-derived from repeated visits by hash stability."* Predicted outcome: *"boilerplate regions recognized (hashes match ≥ 80% of prior visit's nav/footer blocks)."*

**Attack, part (a) — the nav/footer join domain is empty.** `build_acd` **never emits nav/footer blocks at all**: candidates inside chrome are skipped before hashing (`webresearch/acd.py:135` — `if inside_chrome(node, stop=root, ...)`; again for region matches at `:202`), and `inside_chrome` (`webresearch/content.py:308-330`) returns True for `SKIP_TAGS = {"nav", "aside", "form", "footer"}` (`content.py:54`), `SKIP_ROLES = {"navigation","banner","contentinfo","complementary"}` (`:55`), plus skip-ids/classes. So there are no nav/footer block *hashes* to store, on any site, ever. The research's real-page measurement (0 Navigation, 0 Boilerplate of 194 blocks, 02-research.md §H1) is a direct structural consequence — not classifier weakness. `region_kind ∈ {nav, footer, boilerplate}` is not derivable from what acd.py produces today; the only role-ish signal, `semantic_category` from `classify_node` (`webresearch/provenance.py:235-245`), fires its Navigation branch only on in-content nav-lookalikes (link-density heuristics, `:238-240`) and yields Unknown/None on 99/194 real blocks.

**Attack, part (b) — the region-grouping field is dead.** `AcdBlock.cluster_id` (`webresearch/types.py:191`; Rust `dosh-browser-core/src/types.rs:330`) is declared in both lanes but **never assigned** — `acd.rs:129` initializes `cluster_id: None` and the Python build path never sets it (grep `cluster_id` across `webresearch/`: only the type declaration). There is no region grouping emitted today.

**Attack, part (c) — the stable key itself.** The research's churn model (content_hash = sha256(`type:locator:text`+rows), locator inside at `acd.py:114-122`; S=(1−d)(1−ρ) crosses the proposal's own <0.50 DISPROVEN line at ρ≥0.45) already kills `block_hashes_json` as the cross-redesign key. The fix — a **locator-free text hash** — is computable post-hoc at the memory write hook from stored fields (`type`, `text` are on every block; no acd.py change needed), but the schema as written has no column for it. What IS inventable from today's emissions, per my read of `AcdBlock` (`types.py:178-192`): document order (list index / block id sequence), `type`, `text`, `rows`, `semantic_category`. So the honest stable-region signature is: **per-origin + locator-free text-hash multiset + document-position band (index/N ratio)** — derivable, but it is *new derivation logic in the memory layer*, not a projection of an existing emission, and it needs a second hash column on `site_regions` AND `memory_blocks` (diff cursors still need `content_hash`; stability needs `text_hash` — double-column keying the proposal doesn't have).

**Consequence.** The H2 predicted outcome ("boilerplate regions recognized ≥ 80%") is untestable as written — the taxonomy cannot be populated. The proposal's own DISPROVEN clause would fire vacuously.

**Severity: MAJOR** — additive schema amendment + a derived-signature step neither document budgets; the concept survives, the keying does not.

---

### Attack 3 — The ranked-query path has SIX code sites across two lanes, not the proposal's three; the "shell.py query command" it plans to extend does not exist; and the loom bridge's `browser_query` is broken today (MAJOR)

**Claim under attack.** 01-proposal.md H1 Feasibility: *"~300–500 LOC in the Python lane (`webresearch/acd.py` scoring function + `webresearch/shell.py` query command extension + `webresearch/tools.py` schema + tests)"*; Internal reasoning: *"nothing new required in the Rust lane for v1."*

**Attack, part (a) — the site inventory is wrong.** I enumerated the actual ranked-query surfaces (grep `query_acd|browser_query` across both lanes):
- Python: `webresearch/acd.py:605` (`query_acd`; `needle in hay` at `:611`); `webresearch/session.py:2277-2283` (`Session.query`); `webresearch/dispatch.py:168-172` (HTTP-API `browser_query`); `webresearch/tools.py:699` (tool schema/description); `webresearch/mcp.py:159` (loom MCP bridge).
- Rust: `dosh-browser-core/src/acd.rs:819` (`query_acd`, with its **own unit test** `acd.rs:1030-1039` pinning substring semantics); `dosh-browser-core/src/dispatch.rs:126-133`; `dosh-browser-core/src/mcp.rs:142` (tool schema) and `:345-352` (handler).
- Tests pinning semantics in **both** lanes: `tests/test_acd.py:51, 110-113` and `acd.rs:1030-1039`.

There is **no** `"query"` command in the shell's `_execute` dispatch — I enumerated all `name ==` branches (76 commands, `read`/`watch`/... only; unknown names raise at `shell.py:1640` `"unknown command: {name}; use help"`). So "`webresearch/shell.py` query command extension" plans to extend a nonexistent command. Worse: `mcp.py:159` maps `browser_query` → `call_tool("query", ...)` → daemon op `command` (`mcp_daemon_client.py:81-84`) → `shell.execute("query")` → **"unknown command: query" — the loom daemon lane's `browser_query` errors today**, a pre-existing break neither the proposal nor the research noticed, and which the ranked-mode work must fix or inherit.

**Attack, part (b) — lane divergence is a decision, not a default.** "Nothing new required in the Rust lane" means the **primary** lane — `webresearch/config.py:214-215`: *"Rust (dosh-browser-core/) is the primary standalone browser binary"* — keeps a substring-only `browser_query` with the **same tool name and description** as the ranked Python one. Schema divergence has precedent (`video_sweep_audit` exists only in the Python store, `shell.py:186-190`; absent from `shell.rs:144-196`), but tool-*behavior* divergence is worse: an agent cannot tell which lane it is on from the tool name, and the capability map's headline improvement silently doesn't exist in the primary binary. The v2 must either mirror the ranked path in Rust (real cost, roughly the same LOC again plus the acd.rs test update) or document Python-only as a named divergence in `caps`.

**Attack, part (c) — index size and FTS5, answered with the real numbers.** Blocks per site: **194 on test1.html** (the only page run through the real `build_acd`, 02-research.md §11) — not ~16. Derivation for a 100-site memory (my arithmetic, assumptions stated): 100 × 194 = 19,400 blocks; postings = 19,400 × 14.5 distinct terms/block (measured) ≈ **281,300 rows**. Size: memory_blocks 19,400 × (240–300 B payload + 60–100 B SQLite row/index overhead) ≈ **5.8–7.8 MB**; postings 281,300 × (15 B data + 20–25 B row+index) ≈ **9.8–11.3 MB**; memory_df 10k–40k vocab × ~43 B ≈ **0.4–1.7 MB**; **total ≈ 16–21 MB** — consistent with the proposal's own linear bound (8 MB/10k blocks → 15.5 MB at 19.4k). Query cost without any index structure beyond SQLite's own: a 5–20%-df term touches 970–3,880 posting rows ≈ 1–4 ms per term at ~1M rows/s; page-scope ranked reads need **no index at all** (194-block scan, μs). So a hand-rolled posting table is sufficient and FTS5 is unnecessary — but the availability hedge is obsolete, because I verified FTS5 is present in **both** lanes: Python runtime SQLite 3.53.4 (system AND `.venv`, `CREATE VIRTUAL TABLE ... USING fts5` succeeds) and the Rust lane's `rusqlite = { version = "0.32", features = ["bundled"] }` → libsqlite3-sys 0.30.1, whose bundled `build.rs` compiles with `-DSQLITE_ENABLE_FTS5` (`build.rs:127-129`, also FTS3). The honest rationale for hand-rolled postings is **not** "FTS5 might be missing" but score decomposition + per-origin avgdl + category priors, which FTS5's builtin `bm25()` cannot express. The proposal should say that instead of hedging a hedge.

**Severity: MAJOR** — the design is right, the plan is miscounted: 6 sites + both lanes' pinned tests + one pre-existing broken bridge, not 3 sites; the LOC estimate is ~2–3× low if lane parity is done, and the nonexistent-command reference is exactly the kind of unverified code claim the evidence rules forbid.

---

### Attack 4 — Riding loom's loop: the loop is verified eviction-only, but "wake the agent" has NO delivery channel, monitor fetches have no profile plumbing, and the degradation matrix is ¾ broken (MAJOR)

**Claim under attack.** 01-proposal.md H3: *"a scheduler task riding the daemon's existing 60-second asyncio loop (`webresearch/loom.py:298`) … if (changed ∧ predicate) wake the agent with the changed blocks."* 02-research.md H3 requires a sibling coroutine + daemon-liveness disclosure.

**Attack, part (a) — the loop characterization is confirmed; the wake delivery is unbudgeted.** Verified: `start_eviction_loop(interval=60.0)` (`loom.py:298-302`) only calls `evict_expired` (`:288-296`: `attached_clients == 0 and idle > ttl` → checkpoint+drop); `stop_eviction_loop` (`:304-306`) cancels only that task — the research's "sibling coroutine, not the same task" requirement is correct. But the daemon's socket protocol is **strictly request/response** — ops `ping/list/attach/detach/command` only (`loom.py:395-430`; protocol docstring `:14-18`), and grep for notify/push/emit/broadcast in loom.py: zero hits. **There is no channel by which the daemon can "wake" anyone.** The design must either (i) persist wake events to a queue the agent drains on reconnect — reintroducing agent-side polling (one `monitors.list`-style call per reconnect, ~20–50 tokens, cheap but nonzero and must be counted), or (ii) build a new outbound surface (webhook/LLM call) — a policy decision and a security surface. The 210-tokens/week arithmetic silently assumes delivery is free; it is not, in either option.

**Attack, part (b) — the fetch lane for unattended polls has three unplumbed properties.** The only fetch path is the full session lane (`session.goto`, `webresearch/session.py:722`; page.acd exists after goto — `session.py:2280` reads it). But: (1) daemon-created sessions are **profile-less** (`loom.py:129-131` and `:206-208`: `Session(client, sid)` — no profile arg), while `Session` supports profiles (`session.py:257-265`) and the research's own counterexample 6 (context-mismatch = 7,780-token false wake) makes pinned context *mandatory* for logged-in monitors — so profile plumbing through the daemon factory is load-bearing, unbudgeted work; (2) a monitor session parked in the registry with `attached_clients == 0` is **evicted by the sibling eviction task within TTL** (1800s, `loom.py:79`) — monitors need per-poll throwaway sessions (cursor state in the DB, none in the session) or a registry-exemption concept; (3) per-poll work includes a QuickJS realm spin-up (`goto` js=auto) — fine, but the sizing must say so.

**Attack, part (c) — failure modes the proposal lists partially, sized and extended.** The sibling coroutine needs: a due-heap (per-monitor state: due-time + cursor ≤ 3.3 KB at 194 hashes × 17 chars; 50 monitors ≈ 165 KB — trivial), per-poll `Session` + goto + build_acd + set-compare (O(B)), and: failed fetch ⇒ **no cursor update + recorded failure + capped backoff** (proposal says this); daemon stop mid-poll ⇒ cursor commit must be a single transaction *after* a successful compare (else `asyncio.CancelledError` yields a half-committed cursor); one bad predicate must not kill the loop (per-monitor try/except — the eviction loop itself is a bare `while True`, `loom.py:299-301`, so the monitor loop must be *more* defensive than its host); SQLite busy vs the stdio-MCP process sharing the DB file (see Attack 1 item 6). The proposal's 500–800 LOC holds ONLY for the drained-queue delivery variant; an outbound channel roughly doubles the estimate.

**Attack, part (d) — the honest degradation matrix (derived).** Four deployment cells, one of which fully works:

| Deployment | Shell store (memory tables) | Monitors tick? | Behavior |
|---|---|---|---|
| stdio, no `WR_SESSION_DB` (today's default) | `:memory:` | No (no daemon loop exists) | `memory.*` "succeeds" then evaporates — silent no-op; monitors absent |
| stdio + `WR_SESSION_DB` (`mcp.py:121` opt-in) | persistent file | No | cross-session recall works; monitoring silently absent |
| `serve --daemon`, no `WR_SESSION_DB` (today's default) | per-session `:memory:` (Attack 1) | Yes (sibling coroutine) | monitors tick but cursors/memory evaporate on every daemon restart ⇒ each restart = "everything changed" false wakes (noisy dishonesty, the inverse failure) |
| daemon + persistent store (env or plumbed `database=`) | persistent file | Yes | full function |

Nothing in the repo sets the fourth cell up today. The cheap, checkable disclosure already exists and must be reused: `status` already returns `"persistent_workspace": self.store.persistent` (`shell.py:615`); the contract should require `memory.*`/`monitors.*` to **refuse or return an explicit `ephemeral: true` marker when `store.persistent is False`**, and `caps` to state "monitors tick only while the loom daemon runs." That converts silent no-ops into honest errors — the repo's own style (`slice_acd`: *"An unknown id is an ERROR, never a silent fallback"*, `acd.py:623-627`).

**Severity: MAJOR** — buildable, but the wake mechanism is undesigned, the fetch-context plumbing is unbudgeted, and the deployment matrix has three dishonest-by-default cells.

---

### Attack 5 — The privacy contract's "single local SQLite DB, inspectable via the existing db command" reaches exactly ONE of the real persistence surfaces — and monitor fetches will WRITE to the one surface that stores cookie VALUES (MAJOR)

**Claim under attack.** 01-proposal.md H2 privacy contract: *"All tables live in the single local SQLite DB the agent can already inspect with the existing `db` command (`webresearch/shell.py:270`)… deletion is a real command (`memory.forget origin=...` → honest row-count report)."*

**Attack.** Enumerated independently, the persistence surfaces are three SQLite files **plus two JSON files**, and the `db` command reaches only one of them:

1. **`~/.dosh/loom.sqlite`** — the registry ShellStore (`loom.py:43-47`, `_get_store` `:87-91`): checkpoints (and, if wired per Attack 1, the memory tables). The `db` command runs against the *shell's* store (`shell.py:786-787`) with a read-only authorizer that denies `load_extension`/`writefile`/`readfile` (`:270-283`). Under the daemon default the shell's store is `:memory:` — so in exactly the deployment where monitoring runs, **the agent cannot inspect loom.sqlite through `db` at all**.
2. **`~/.dosh/loom.db`** — the session journal (`loom_journal.py:4`, `DEFAULT_DB_PATH`; per-call connect/insert/close at `:23-36`): attach/detach events with payload. The registry points at loom.sqlite and the journal at loom.db — the audited S16 mismatch (`docs/AUDIT-SECURITY-2026-11-29.md:63`: *"journaling silently no-ops end-to-end"*). `db` cannot reach this file. For the privacy contract this cuts both ways: monitor attach/detach history is both un-auditable and un-forgettable-by-design; the contract must not claim journal-backed accountability.
3. **`<profile>/profile.sqlite`** — `Profile` (`profile.py:91-95`): a `cookies` table **with `value TEXT NOT NULL`** (`:103-109`, PK `(name, domain, path)`) and `storage (origin, key, value)` (`:135-136`), plus sibling `cookies.json`/`storage.json` (`:91-92`). `db` cannot reach it.

**The monitor interaction the contract never covers.** The research's own amendment (counterexample 6) requires monitors to pin fetch context (profile/partition). A monitor poll through a profiled session **writes the polled site's cookies — with values — and storage into profile.sqlite** (`session.py:264-265` `apply_to_client`; `:341-348` `save_storage`). That is persistent per-site state created by *unattended scheduled visits*, invisible to `memory.forget` (which can only touch the shell store) and to the `db` command. Note the repo elsewhere is careful about exactly this class of data — `cookies` command: *"values are never echoed"* (`shell.py:69`) — yet the proposal's privacy contract never mentions that monitoring creates it.

**What the v2 contract must say (per surface):** memory tables → ShellStore file, inspectable via `db` *only when the store is persistent* (Attack 1), deletable via `memory.forget` with row counts; monitor fetch context → profile.sqlite (+JSON siblings), deletable only via the existing profile deletion path, which `memory.forget` must either invoke or explicitly disclaim; journal → currently no-ops (S16), so no claim may rest on it. "Single SQLite DB" must be deleted from the proposal's wording — the research already flagged the count; the *unflagged* part is that monitor behavior makes the third surface a memory-system write path, and that the inspectability claim fails in the default daemon cell.

**Severity: MAJOR** — wording plus one real design requirement (monitor profile policy + forget-reach disclosure); no schema change, but the contract as written is false in production deployment and incomplete against the system's own write paths.

---

## What survives

Tried to break, could not:

- **The diff-cursor substrate for monitors** (`shell.py:985-1060`): cursor captured before filtering, "empty diff = nothing changed, no page resurrection," unhashed-blocks-always-returned. I could not construct a misreporting case within one fetch context — the context-mismatch failure is a fetch-context problem (Attack 4b), not a cursor-semantics defect.
- **The eviction-loop characterization** (`loom.py:288-306`): confirmed eviction-only; the research's "sibling coroutine, not the same task" correction is exactly right, and per-poll throwaway sessions make the monitor independent of both S15 (dead restore) and the LRU/TTL machinery.
- **The default-off `rank` flag as the only safe extension**: both lanes' substring semantics are pinned by tests (`tests/test_acd.py:51, 110-113`; `acd.rs:1030-1039`) — additive flag, no regression path. Checked; holds.
- **The index-size bound**: my independent derivation (16–21 MB at 100 sites × 194 blocks, 281k postings) confirms the proposal's linear bound is honest; page-scope BM25 needs no index; memory-scope needs only SQLite-scanned postings (1–4 ms/term). FTS5 verified present in both lanes (SQLite 3.53.4; libsqlite3-sys 0.30.1 build.rs:127-129) — stronger substrate than the proposal hedged for, though hand-rolled postings remain the right call for inspectable, per-origin-avgdl, prior-boosted scoring.
- **The token arithmetic's structure**: o + 40·k wake framing and the 1,616× operating-point claim are internally consistent with the map's own numbers (research re-derived them; I checked the formula shape against the real per-block cost ~101.5 chars mean).
- **"No memory/monitor tables exist today"**: my full enumeration of the shell dispatch (76 commands) and the schema blocks in both lanes contains no memory/monitor/schedule/cron command or table — the gap is real.
- **H5's rejection** (INT8 model cannot embed text): re-confirmed by the consumers cited (`neural.rs:35,105`); nothing in my feasibility pass reopened it, and it saves real effort by bounding scope.

## Scoring inputs

| Dimension | Score | Justification |
|---|---|---|
| Evidence | 8 | ~20 of the research's file:line citations re-verified this turn and held; the two misses (daemon does not persist the shell store; no shell query command / broken loom `browser_query` bridge) are counter-verified here, not merely doubted. |
| Feasibility | 6 | Substrates all exist and the additive design fits the repo, but the LOC estimates omit the persistence wiring (session/loom/cli, WAL), the region-signature derivation + second hash column, the wake-delivery mechanism, and any lane-parity decision — and the plan cites a nonexistent shell command. |
| Impact | 8 | Directly closes the map's own P0 admissions (substring-only `browser_query` at map:165; absent monitoring/modes 4–5 at map:22-23); ranked reading + cross-session recall + change-wakes unlock multiple task modes. |
| Novelty/Honesty | 8 | BM25-over-blocks with inspectable decomposition matches the repo's honesty style and the H5 rejection is exemplary; docked for the "single SQLite DB" and "riding loom's loop" phrasings that survive into a privacy/deployment contract, and the "k=1 ⇒ 50" class of over-claims the research already had to correct. |
| Risk-fit | 6 | Default-off flag keeps regression risk low, but: primary-lane divergence (Rust `browser_query` stays substring under the same tool name), unmitigated SQLite concurrency, and a 3-of-4-cells-dishonest deployment matrix are all unaddressed; the `persistent_workspace` status flag that would fix disclosure exists and goes unused. |

## Verification trail

1. `webresearch/shell.py` — `:139-148` ShellStore `:memory:` default + `persistent` flag; `:151-200` schema block (skills/snapshots/checkpoints/state_snapshots/sdk_endpoints/cost_ledger/research_*/video_sweep_audit); `:206-213` ALTER migration pattern; `:270-283` `db` authorizer (denies load_extension/writefile/readfile); `:459-467` DoshShell `WR_SESSION_DB` resolution ("Default stays in-memory"); `:495-508` execute routing; `:601-617` dispatch sample; full `name ==` branch enumeration (76 commands, no `query`); `:615` `persistent_workspace` in status; `:786-787` `db` → `self.store.query`; `:985-1005` read diff-cursor; `:1640` unknown-command ValueError.
2. `webresearch/session.py` — `:293-298` `shell` property → `DoshShell(self)` (no database); `:257-265` profile wiring (`apply_to_client`); `:311-348` profile storage load/save; `:722` `goto`; `:2277-2283` `Session.query` → `query_acd`.
3. `webresearch/loom.py` — `:43-47` `_default_db_path` (loom.sqlite); `:53-67` SessionEntry (`shell` lazy, `store` separate); `:78-91` max_live/TTL/`_get_store`; `:128-131` `Session(client, sid)` (no profile); `:196-208` `_restore_locked` (`startswith(session_id)`); `:258-283` `_checkpoint_and_close_locked` (checkpoint id `loom_{sid}_{ts}` at `:263`; writes via `entry.store`); `:288-296` evict filter; `:298-306` eviction loop + stop; `:345` start in `LoomDaemon.start()`; `:395-430` op dispatch (ping/list/attach/detach/command only).
4. `webresearch/loom_journal.py` — `:4` `~/.dosh/loom.db`; `:23-36` per-call connect/insert/close.
5. `webresearch/profile.py` — `:88-95` profile dir, `profile.sqlite`, `cookies.json`, `storage.json`; `:103-109` cookies schema with `value TEXT NOT NULL`; `:135-136` storage `(origin, key)`.
6. `webresearch/content.py` — `:54-56` SKIP_TAGS {nav, aside, form, footer}/SKIP_ROLES; `:308-330` `inside_chrome`.
7. `webresearch/acd.py` — `:32-49` BLOCK_SEL/REGION_SEL; `:108-128` `_emit` (content_hash = sha256(type:locator:text+rows)[:16], classify_node attaches category); `:135, :202` inside_chrome skips; `:605-617` `query_acd` (`needle in hay` at `:611`); `:623-627` slice error contract.
8. `webresearch/types.py:178-192` AcdBlock fields (incl. `cluster_id: str | None`); `dosh-browser-core/src/types.rs:330` mirror; `acd.rs:129` `cluster_id: None` (never assigned — grep across both lanes).
9. Query-path sites (grep `query_acd|browser_query`): `dispatch.py:168-172`; `tools.py:699`; `mcp.py:151-167` (bridge maps `browser_query` → `call_tool("query")`); `mcp_daemon_client.py:77-84` (op "command"); Rust `acd.rs:819`, `dispatch.rs:126-133`, `mcp.rs:142, 345-352`, test `acd.rs:1030-1039`; `tests/test_acd.py:51, 110-113`; `tests/test_phase5_commands.py:432`.
10. FTS5/SQLite versions: `python3` and `.venv/bin/python` both report sqlite 3.53.4 with FTS5 + FTS3 (live `CREATE VIRTUAL TABLE` check); `dosh-browser-core/Cargo.toml:49` `rusqlite = { version = "0.32", features = ["bundled"] }`; `Cargo.lock:1478` libsqlite3-sys; bundled `build.rs:127-129` compiles `-DSQLITE_ENABLE_FTS3`/`-DSQLITE_ENABLE_FTS5`.
11. `dosh-browser-core/src/shell.rs:144-196` — Rust mirror schema (no video_sweep_audit, no memory tables); `webresearch/config.py:207-216` — official-lane policy ("Rust … primary standalone browser binary").
12. `webresearch/cli.py:16-31` — `serve --daemon` flags (no DB flag); grep `environ[` in cli.py/loom.py: no hits; grep `WR_SESSION_DB` repo-wide: only `tests/test_mcp_session_persist.py` and `mcp.py:121` comment.
13. Grep `journal_mode|PRAGMA|busy_timeout|wal` over shell.py/loom.py/loom_journal.py/profile.py: only `PRAGMA table_info` in profile.py — no WAL/busy_timeout anywhere.
14. Arithmetic (derived this pass, in sandbox): 100 sites × 194 blocks = 19,400 blocks; postings 281,300; memory_blocks 5.8–7.8 MB; postings 9.8–11.3 MB; df 0.43–1.72 MB; total 16.1–20.7 MB (vs proposal linear bound 15.5 MB); per-term posting rows at 5–20% df = 970–3,880; cursor_hashes_json ≤ 3.3 KB/monitor (194 × 17 chars); 50-monitor heap ≈ 165 KB.
15. `docs/AUDIT-SECURITY-2026-11-29.md:60,63` — S15 (restore dead code) and S16 (journal/registry DB mismatch) re-read; checkpoint-id prefix mismatch independently confirmed from loom.py:204 vs :263.
