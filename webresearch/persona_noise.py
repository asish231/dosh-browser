"""Topic 06 — the persona-keyed noise seed derivation (§2).

``noise_seed = HMAC-SHA256(
    key    = persona_key [32 raw bytes],
    message = profile_id [16 raw bytes, big-endian]
              || 0x00
              || "canvas-noise/v" [UTF-8]
              || dither_version [u16, big-endian])``

**No hex-encoding, no stringification** — explicit separators, the version a
2-byte BE integer. Profile-scoped through the key; persona-versioned
through the derivation domain (a version bump re-derives, never re-rolls).
The seed is independent of the engine PRNG lane (two sessions, one
profile ⇒ identical canvas bytes — the test). The Rust lane
(`persona.rs::noise_seed`) implements the identical concat; the
cross-lane seed-parity test asserts byte-equality on the fixture persona
(the pin that makes topic-03 golden byte-identity diagnosable).
"""

from __future__ import annotations

import hashlib
import hmac

DITHER_VERSION = 1
_DERIVATION_DOMAIN = b"canvas-noise/v"

# The pinned fixture persona (CI uses a fixed test key — never a real
# profile's material): the parity + golden tests derive from this.
FIXTURE_PERSONA_KEY = bytes.fromhex(
    "8f2a41d3c67b05e8941f2a3b5c7d9e0f1a2b3c4d5e6f708192a3b4c5d6e7f809"
)
FIXTURE_PROFILE_ID = 0x0042


def noise_seed(persona_key: bytes, profile_id: int) -> str:
    """Derive the canvas-noise seed (hex string, ≥32 chars for the engine).

    The engine consumes the first 16 bytes as its PRF mix inputs; the full
    digest travels so the value IS the seed (never a seedId — the raster is
    JS-side).
    """
    if len(persona_key) != 32:
        raise ValueError("persona_key must be exactly 32 raw bytes")
    message = (
        profile_id.to_bytes(16, "big")
        + b"\x00"
        + _DERIVATION_DOMAIN
        + DITHER_VERSION.to_bytes(2, "big")
    )
    digest = hmac.new(persona_key, message, hashlib.sha256).digest()
    return digest.hex()


def fixture_noise_seed() -> str:
    """The CI/fixture persona's seed — the pinned cross-lane parity value."""
    return noise_seed(FIXTURE_PERSONA_KEY, FIXTURE_PROFILE_ID)
