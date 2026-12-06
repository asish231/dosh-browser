"""Test-suite conftest.

The Python engine's fetch lane now enforces the SSRF IpFilter (Phase 0
item 8 — the audit's cloud-metadata exhibit). The filter honors
``WR_ALLOW_PRIVATE_IPS=1`` exactly for local test runs (the knob is
documented at webresearch/engine/ip_filter.py): the suite's hermetic
mock-transport tests use hostnames like ``test.local`` that the filter
would otherwise block. Tests that verify the SSRF gate itself must
monkeypatch-delenv this variable to re-arm the filter.
"""

import os

os.environ.setdefault("WR_ALLOW_PRIVATE_IPS", "1")
