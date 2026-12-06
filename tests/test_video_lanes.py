"""Hermetic tests for the real transcript / audio_only / sweep lanes.

The yt-dlp subprocess is faked at the asyncio seam (same style as
test_video_download.py): the fake writes REAL files into the output
directory the argv specifies, so hashing, text extraction, format
selection, budget enforcement, and audit persistence are exercised for
real. Absence/policy paths must never spawn a subprocess.
"""

import hashlib
import json
import os

import httpx
import pytest

from webresearch import video
from webresearch.shell import ShellStore

VTT = """WEBVTT
Kind: captions
Language: en

00:00:01.000 --> 00:00:03.000
Hello world

00:00:03.000 --> 00:00:05.000
Second line
"""

SRT = """1
00:00:01,000 --> 00:00:03,000
Bonjour le monde

2
00:00:03,000 --> 00:00:05,000
Deuxieme ligne
"""


class FakeProc:
    def __init__(self, argv, writes=None, lines=None, returncode=0, stderr=b""):
        self.argv = list(argv)
        self.writes = writes or {}
        self.lines = lines or []
        self.returncode = returncode
        self.stderr = stderr
        self.killed = False

    async def communicate(self):
        out_dir = os.path.dirname(self.argv[self.argv.index("-o") + 1])
        for name, content in self.writes.items():
            with open(os.path.join(out_dir, name), "wb") as fh:
                fh.write(content if isinstance(content, bytes) else content.encode())
        stdout = ("\n".join(self.lines) + "\n").encode() if self.lines else b""
        return stdout, self.stderr

    def kill(self):
        self.killed = True


def _install_fake(monkeypatch, factory):
    spawned = []

    async def fake_exec(*argv, **kwargs):
        proc = factory(argv)
        spawned.append(proc)
        return proc

    monkeypatch.setattr(video.asyncio, "create_subprocess_exec", fake_exec)
    return spawned


def _meta_lines(title="Big Buck Bunny", extractor="archive.org",
                page="https://archive.org/details/x", duration="596.46"):
    return [json.dumps(title), json.dumps(extractor), duration, json.dumps(page)]


def _transcript_lines(title="Big Buck Bunny", extractor="archive.org",
                      page="https://archive.org/details/x", requested=None):
    # get_transcript prints title, extractor, webpage_url, requested_subtitles.
    return [json.dumps(title), json.dumps(extractor), json.dumps(page),
            json.dumps(requested) if requested is not None else "null"]


# ---------------------------------------------------------------- transcript


@pytest.mark.asyncio
async def test_transcript_captures_hashes_and_extracts_real_file(monkeypatch, tmp_path):
    def factory(argv):
        assert "--skip-download" in argv
        assert "--write-subs" in argv
        return FakeProc(
            argv,
            writes={"Big Buck Bunny.en.vtt": VTT},
            lines=_transcript_lines(requested={"en": {"ext": "vtt"}}),
        )

    spawned = _install_fake(monkeypatch, factory)
    rec = await video.get_transcript("https://archive.org/details/x", dest_dir=str(tmp_path))
    assert len(spawned) == 1
    assert rec.verified is True
    assert rec.error == ""
    assert rec.title == "Big Buck Bunny"
    assert rec.extractor == "archive.org"
    assert rec.sub_format == "vtt"
    assert rec.lang == "en"
    assert rec.text == "Hello world\nSecond line"
    assert rec.text_truncated is False
    raw = open(rec.path, "rb").read()
    assert rec.sha256 == hashlib.sha256(raw).hexdigest()
    assert rec.bytes == len(raw)
    assert rec.available == [{"lang": "en", "ext": "vtt"}]


@pytest.mark.asyncio
async def test_transcript_prefers_requested_language(monkeypatch, tmp_path):
    def factory(argv):
        return FakeProc(
            argv,
            writes={"T.fr.vtt": SRT.replace("Bonjour", "French"), "T.en.vtt": VTT},
            lines=_transcript_lines(title="T"),
        )

    _install_fake(monkeypatch, factory)
    rec = await video.get_transcript("https://archive.org/details/x", langs="en.*", dest_dir=str(tmp_path))
    assert rec.verified is True
    assert rec.lang == "en"
    assert "Hello world" in rec.text


@pytest.mark.asyncio
async def test_transcript_no_subtitles_is_honest(monkeypatch, tmp_path):
    def factory(argv):
        return FakeProc(argv, writes={}, lines=_transcript_lines())

    _install_fake(monkeypatch, factory)
    rec = await video.get_transcript("https://archive.org/details/x", dest_dir=str(tmp_path))
    assert rec.verified is False
    assert rec.text == ""
    assert "no subtitles" in rec.error


@pytest.mark.asyncio
async def test_transcript_absent_ytdlp_never_spawns(monkeypatch):
    async def _fail(*a, **kw):
        raise AssertionError("must not spawn")

    monkeypatch.setattr(video, "_ytdlp_version", lambda: "")
    monkeypatch.setattr(video.asyncio, "create_subprocess_exec", _fail)
    rec = await video.get_transcript("https://www.youtube.com/watch?v=x")
    assert rec.verified is False
    assert "yt-dlp is not installed" in rec.error


@pytest.mark.asyncio
async def test_transcript_policy_and_direct_media_refused(monkeypatch):
    async def _fail(*a, **kw):
        raise AssertionError("must not spawn")

    monkeypatch.setattr(video.asyncio, "create_subprocess_exec", _fail)
    rec = await video.get_transcript("https://www.netflix.com/watch/1")
    assert rec.policy == "refused" and "DRM" in rec.error
    rec2 = await video.get_transcript("https://cdn.example.com/clip.mp4")
    assert rec2.verified is False
    assert "subtitle" in rec2.error


def test_subtitle_to_text_strips_timestamps_and_dupes():
    text = video._subtitle_to_text(VTT, ".vtt")
    assert text == "Hello world\nSecond line"
    srt = video._subtitle_to_text(SRT, ".srt")
    assert srt == "Bonjour le monde\nDeuxieme ligne"
    rolling = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nsame line\n\n00:00:02.000 --> 00:00:03.000\nsame line\n"
    assert video._subtitle_to_text(rolling, ".vtt") == "same line"


# ---------------------------------------------------------------- audio_only


@pytest.mark.asyncio
async def test_audio_only_selects_ba_and_hashes(monkeypatch, tmp_path):
    payload = b"fake-audio-bytes" * 100

    def factory(argv):
        fmt = argv[argv.index("-f") + 1]
        assert fmt == "ba", f"audio_only must request strict ba, got {fmt}"
        path = os.path.join(os.path.dirname(argv[argv.index("-o") + 1]), "T.m4a")
        return FakeProc(argv, writes={"T.m4a": payload}, lines=_meta_lines(title="T") + [path])

    _install_fake(monkeypatch, factory)
    rec = await video.audio_only("https://archive.org/details/x", dest_dir=str(tmp_path))
    assert rec.audio_only is True
    assert rec.verified is True
    assert rec.bytes == len(payload)
    assert rec.sha256 == hashlib.sha256(payload).hexdigest()
    assert rec.format == "ba"


@pytest.mark.asyncio
async def test_audio_only_direct_video_file_refused_without_demux(monkeypatch):
    async def _fail(*a, **kw):
        raise AssertionError("must not spawn")

    monkeypatch.setattr(video.asyncio, "create_subprocess_exec", _fail)
    rec = await video.audio_only("https://cdn.example.com/clip.mp4")
    assert rec.verified is False
    assert "demux" in rec.error


@pytest.mark.asyncio
async def test_audio_only_direct_audio_file_streams(tmp_path):
    payload = b"mp3-bytes" * 50

    def handler(request):
        return httpx.Response(200, content=payload, headers={"content-type": "audio/mpeg"})

    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as client:
        rec = await video.audio_only("https://cdn.example.com/track.mp3", client, dest_dir=str(tmp_path))
    assert rec.lane == "direct"
    assert rec.audio_only is True
    assert rec.verified is True
    assert rec.sha256 == hashlib.sha256(payload).hexdigest()


# ---------------------------------------------------------------- sweep


@pytest.mark.asyncio
async def test_sweep_real_downloads_refusals_budget_and_audit(tmp_path):
    payload_a = b"video-a" * 200
    payload_b = b"video-b" * 200

    def handler(request):
        url = str(request.url)
        if url.endswith("/a.mp4"):
            return httpx.Response(200, content=payload_a, headers={"content-type": "video/mp4"})
        if url.endswith("/b.mp4"):
            return httpx.Response(200, content=payload_b, headers={"content-type": "video/mp4"})
        raise AssertionError(f"unexpected {url}")

    store = ShellStore(tmp_path / "audit.sqlite")
    try:
        async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as client:
            report = await video.sweep(
                [
                    "https://cdn.example.com/a.mp4",
                    "https://www.netflix.com/watch/1",
                    "https://cdn.example.com/b.mp4",
                ],
                client,
                dest_dir=str(tmp_path),
                total_max_bytes=len(payload_a),  # budget exhausted by the first download
                store=store,
            )
        assert report["total"] == 3
        assert report["completed"] == 1
        assert report["refused"] == 1
        assert report["skipped"] == 1
        assert report["bytes_total"] == len(payload_a)
        a, drm, b = report["results"]
        assert a["verdict"] == "verified"
        assert a["sha256"] == hashlib.sha256(payload_a).hexdigest()
        assert drm["verdict"] == "refused" and "DRM" in drm["policy_reason"]
        assert b["verdict"] == "skipped_budget"
        assert b["sha256"] == ""
        # Audit rows really persisted.
        rows = store.conn.execute(
            "SELECT url, verdict, sha256, bytes FROM video_sweep_audit WHERE sweep_id = ? ORDER BY id",
            (report["sweep_id"],),
        ).fetchall()
        assert len(rows) == 3
        assert rows[0][1] == "verified" and rows[0][2] == a["sha256"]
        assert rows[1][1] == "refused"
        assert rows[2][1] == "skipped_budget"
        assert report["persisted"] is True
    finally:
        store.close()


@pytest.mark.asyncio
async def test_sweep_validation(tmp_path):
    with pytest.raises(ValueError):
        await video.sweep([])
    with pytest.raises(ValueError):
        await video.sweep(["https://x.test/a.mp4"] * (video.SWEEP_MAX_URLS + 1))
    with pytest.raises(ValueError):
        await video.sweep(["https://x.test/a.mp4"], total_max_bytes=0)


@pytest.mark.asyncio
async def test_sweep_without_store_reports_not_persisted(tmp_path):
    payload = b"x" * 100

    def handler(request):
        return httpx.Response(200, content=payload, headers={"content-type": "video/mp4"})

    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as client:
        report = await video.sweep(["https://cdn.example.com/a.mp4"], client, dest_dir=str(tmp_path))
    assert report["persisted"] is False
    assert report["completed"] == 1
