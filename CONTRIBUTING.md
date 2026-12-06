# Contributing to DOSH Browser

DOSH is a browser built from scratch for autonomous AI agents: an owned
HTTP transport, our own DOM/event engine (`webresearch/engine/minidom.js`),
our V8 embedding (`doshgentv8/`), and a pure-Rust core (`dosh-browser-core/`).
Before contributing, read [`AGENTS.md`](AGENTS.md) — it is the governing
contract for humans and agents in this repository.

## The one rule that overrides everything

No Chromium. No Playwright, no Puppeteer, no Selenium, no `rebrowser`,
`patchright`, or CDP of any kind — not as a fallback, not for "that one hard
page". If a page cannot be handled by the owned pipeline, the answer is to
implement more of the engine, never to reach for a browser binary.
`webresearch/engine/chromium.py` is a permanently disabled stub.

## Development setup

```bash
git clone https://github.com/asish231/dosh-browser.git
cd dosh-browser
cargo build --bin dosh                     # Rust core (prebuilt V8 downloads on first build)
python3 -m venv .venv
.venv/bin/pip install -e ".[test]"         # Python companion + test deps
```

## Running the tests

```bash
cargo test --manifest-path dosh-browser-core/Cargo.toml --lib   # Rust core
cargo test --manifest-path doshgentv8/Cargo.toml -p doshgentv8-core --lib  # V8 engine crate
.venv/bin/python -m pytest tests/ -q                            # Python companion
```

Some Python tests self-skip when an optional dependency is absent
(`yt-dlp`, the `doshgentv8_rust` V8 extension, live network probes) — read the
skip reason before assuming coverage.

## What a good change looks like

- **Hermetic tests from real captured markup.** `testhtml/test1.html` is a
  captured page; hand-written fixtures only prove assumptions you already
  had. Network-facing tests use `httpx.MockTransport`.
- **Honesty over success theater.** If a capability is missing, report
  `unavailable` with the reason; never fake a success the engine did not
  produce. Distinguish "the drag executed" from "the captcha passed".
- **Never assert on a substring of a whole page**, never match CSS class
  tokens by substring, and never drop controls silently.
- **Secrets live in `.env` only** (gitignored); never write a key into source,
  a test, a doc, or a commit.
- **No external browser engines** in `webresearch/`, tests, or the server.
  `research_repos/` is reading material only.

## Pull request checklist

- [ ] `cargo test` suites green (Rust core + doshgentv8-core)
- [ ] `.venv/bin/python -m pytest tests/ -q` green (or skips explained)
- [ ] New capabilities carry a regression test that fails without the change
- [ ] `AGENTS.md` / `README.md` claims updated to match reality (counts,
      statuses, capabilities) — docs that drift are treated as bugs
- [ ] No secrets, no invented commands, no fake benchmarks in the diff

## Reporting problems

Open a GitHub issue with the reproduction (URL or markup), the exact command,
and the honest output. For security reports, see [`SECURITY.md`](SECURITY.md).
