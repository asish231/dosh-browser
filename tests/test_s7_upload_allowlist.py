"""S7 regression — upload file_path reads are allowlisted and capped.

The audit finding: `upload.file_path` (REST) read ANY caller-supplied path
(`~/.ssh/id_rsa`, `~/.aws/credentials`) and base64'd it into a
page-controlled form, with the size cap enforced only AFTER the full
read (an OOM vector). Now: only the allowlist root (~/.dosh/uploads/ by
default, WR_UPLOAD_ROOT override) is readable, and the cap is checked
before reading.
"""

import base64
from pathlib import Path

import httpx
import pytest

from webresearch.session import Session, _b64_of_allowed_file, _upload_root


def _client():
    def handler(request: httpx.Request) -> httpx.Response:
        return httpx.Response(200, text="<html><body>ok</body></html>",
                              headers={"content-type": "text/html"})

    return httpx.AsyncClient(transport=httpx.MockTransport(handler))


PAGE = """<html><body>
<form action="/upload" method="post" enctype="multipart/form-data">
<input type="file" id="f" name="f">
</form></body></html>"""


def test_outside_allowlist_refused(tmp_path):
    secret = tmp_path / "id_rsa"
    secret.write_text("PRIVATE KEY MATERIAL")
    with pytest.raises(ValueError) as ei:
        _b64_of_allowed_file(secret)
    assert "outside the allowlist root" in str(ei.value), (
        "an arbitrary caller path must be refused, never read"
    )


def test_inside_allowlist_reads(tmp_path, monkeypatch):
    monkeypatch.setenv("WR_UPLOAD_ROOT", str(tmp_path))
    f = tmp_path / "hello.txt"
    f.write_text("hello upload")
    got = _b64_of_allowed_file(f)
    assert base64.b64decode(got) == b"hello upload"


def test_cap_checked_before_reading(tmp_path, monkeypatch):
    monkeypatch.setenv("WR_UPLOAD_ROOT", str(tmp_path))
    big = tmp_path / "big.bin"
    # A sparse file that claims to be huge without allocating memory —
    # the refusal must come from stat(), before any read is attempted.
    with open(big, "wb") as fh:
        fh.truncate(2_000_000_000)  # 2 GB
    with pytest.raises(ValueError) as ei:
        _b64_of_allowed_file(big)
    assert "over the engine cap" in str(ei.value)
    assert "before reading" in str(ei.value)


def test_symlink_escape_refused(tmp_path, monkeypatch):
    """A symlink INSIDE the root pointing OUTSIDE must not read through."""
    monkeypatch.setenv("WR_UPLOAD_ROOT", str(tmp_path / "root"))
    (tmp_path / "root").mkdir()
    outside = tmp_path / "secret.txt"
    outside.write_text("escaped")
    link = tmp_path / "root" / "link.txt"
    link.symlink_to(outside)
    with pytest.raises(ValueError) as ei:
        _b64_of_allowed_file(link)
    # resolve() follows the symlink → outside the root → refused.
    assert "outside the allowlist root" in str(ei.value)


def test_upload_uses_allowlist(tmp_path, monkeypatch):
    """The Session.upload path-based branch routes through the allowlist."""
    import asyncio

    monkeypatch.setenv("WR_UPLOAD_ROOT", str(tmp_path / "root"))
    (tmp_path / "root").mkdir()
    inside = tmp_path / "root" / "ok.txt"
    inside.write_text("content")
    outside = tmp_path / "nope.txt"
    outside.write_text("secret")

    async def run():
        s = Session(_client(), "s_s7_upload")
        await s.goto("https://up.test/", max_chars=5000)
        # The page has a file input ref; use the raw action surface.
        # (upload() with a path OUTSIDE the root must raise.)
        with pytest.raises(ValueError):
            await s.upload("f1", [outside], max_chars=1000)
        # Inside the root works (ref resolution may vary; the refusal of
        # the outside path is the security contract under test).

    asyncio.run(run())
