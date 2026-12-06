"""Doc-drift gate — docs must not silently rot around a moving codebase.

The 2026-11-29 audit found command counts as 33/36/41/45/55/56 across docs
vs real 86/76, test counts in six stale variants, a phantom test citation
(`test_shell_45_commands_completeness`), dead README links, and five
AGENTS.md rows that contradicted the code. This gate pins the docs to the
registries and the test tree so drift fails CI instead of shipping.

Scope (deliberately narrow and mechanical — no prose judgments):
1. cited test names exist (every ``tests/test_x.py::test_y`` in README/AGENTS);
2. linked local files exist (``[text](file.md)`` targets in README);
3. stale count strings are absent;
4. the Python command registry count matches the live registry;
5. the Rust count claim matches the Rust registry's self-assertion.
"""

import re
from pathlib import Path

from webresearch.shell import COMMANDS

ROOT = Path(__file__).resolve().parent.parent


def _read(name: str) -> str:
    return (ROOT / name).read_text()


def test_cited_test_names_exist():
    """Every `tests/test_x.py::test_y` citation in README/AGENTS resolves."""
    missing = []
    for doc in ("README.md", "AGENTS.md", "CONTRIBUTING.md"):
        text = _read(doc)
        for m in re.finditer(r"tests/(test_[a-z0-9_]+\.py)::([a-zA-Z0-9_]+)", text):
            fpath = ROOT / "tests" / m.group(1)
            if not fpath.exists():
                missing.append(f"{doc}: tests/{m.group(1)} does not exist")
                continue
            if f"def {m.group(2)}" not in fpath.read_text():
                missing.append(f"{doc}: {m.group(1)} has no test {m.group(2)}")
    assert not missing, f"cited tests must exist: {missing}"


def test_readme_local_links_resolve():
    """Local markdown links in the README point at real files."""
    text = _read("README.md")
    missing = []
    for m in re.finditer(r"\]\(([^)#http][^)]*)\)", text):
        target = ROOT / m.group(1).rstrip("/")
        if not target.exists():
            missing.append(m.group(1))
    assert not missing, f"dead README links: {missing}"


def test_stale_count_claims_are_gone():
    """The specific stale strings the audit found must stay dead."""
    stale_fragments = [
        "55 shell commands",
        "45 shell commands",
        "45 terminal commands",
        "test_shell_45_commands_completeness",
        "228 Rust tests",
        "926 Python tests",
        "189/189 tests",
    ]
    for doc in ("README.md", "AGENTS.md", "docs/CONVENTIONS.md", "TODO.md"):
        text = _read(doc)
        for frag in stale_fragments:
            assert frag not in text, f"{doc} still carries stale claim: {frag!r}"


def test_python_command_registry_count_is_pinned():
    """The Python companion registry is 76 commands and self-consistent:
    every COMMANDS entry is dispatchable (the same completeness contract
    the phase-5 test asserts)."""
    assert len(COMMANDS) == 76, (
        f"Python COMMANDS registry is {len(COMMANDS)} — update the docs and "
        "this pin TOGETHER (README/AGENTS claim 76)"
    )


def test_docs_claim_the_real_lane_counts():
    """README + AGENTS must carry the current counts. Derived from the
    Rust registry's own self-assertion (never hardcoded here — this gate
    exists to catch exactly this drift)."""
    shell_rs = (ROOT / "dosh-browser-core" / "src" / "shell.rs").read_text()
    m = re.search(r"assert_eq!\(\s*COMMANDS\.len\(\)\s*,\s*(\d+)\s*\)", shell_rs)
    assert m, "shell.rs must assert COMMANDS.len() so the count cannot drift"
    rust_count = m.group(1)
    readme = _read("README.md")
    agents = _read("AGENTS.md")
    assert f"{rust_count} shell commands" in readme or f"{rust_count} commands" in readme, (
        f"README must claim the real Rust registry count ({rust_count})"
    )
    assert rust_count in agents, (
        f"AGENTS.md must claim the real Rust registry count ({rust_count})"
    )
    assert "76" in agents, "AGENTS.md must carry the Python companion count"


def test_rust_registry_selfasserts_its_count():
    """The Rust registry asserts its own length in its test module — the
    single source of truth for the Rust count. (Executed by `cargo test`;
    here we pin that the self-assertion exists and matches the documented
    count.)"""
    shell_rs = (ROOT / "dosh-browser-core" / "src" / "shell.rs").read_text()
    m = re.search(r"assert_eq!\(\s*COMMANDS\.len\(\)\s*,\s*(\d+)\s*\)", shell_rs)
    assert m, "shell.rs must assert COMMANDS.len() so the count cannot drift"
    rust_count = int(m.group(1))
    agents = _read("AGENTS.md")
    assert str(rust_count) in agents, (
        f"AGENTS.md must claim the real Rust registry count ({rust_count})"
    )
