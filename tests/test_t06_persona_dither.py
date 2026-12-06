"""Topic 06 — the persona-keyed coordinate dither: the invariant ladder.

(i) cross-lane seed parity — the Python derivation (webresearch.persona_noise)
    equals the pinned Rust value (persona.rs::test_cross_lane_seed_parity
    holds the same pin from the Rust side);
(ii) putImageData → getImageData bit-exact (the spec-verbatim lane never
     dithers);
(iii) same-size canvas→canvas blit is bit-exact vs the dithered source
     (the blit exemption: the pixels already ARE the dithered truth);
(iv) determinism — the same seed across two sessions produces identical
     canvas bytes; no seed ⇒ the dither is inert (the honest undithered
     state, disclosed in the metadata);
(v) the flip envelope — a solid fill over a raster flips channels within
     the dither's expected activity range (over- and under-dithering both
     fail);
(vi) the metadata flip — determinism.noise / persona_seed carry the honest
     state on both paths.
"""

import json
import os

from quickjs import Context

from webresearch.engine.runtime import MINIDOM_JS, _host_parse_html
from webresearch.engine.tree import html_to_tree
from webresearch.persona_noise import (
    DITHER_VERSION,
    FIXTURE_PERSONA_KEY,
    FIXTURE_PROFILE_ID,
    fixture_noise_seed,
    noise_seed,
)


def _ctx(html: str = "<html><body><canvas id='c' width='16' height='16'></canvas></body></html>",
         noise: str | None = None) -> Context:
    ctx = Context()
    ctx.add_callable("host_parse_html", _host_parse_html)
    if noise:
        ctx.eval(f"globalThis.__WR_PERSONA_NOISE = {json.dumps(noise)};")
    ctx.eval(MINIDOM_JS)
    ctx.eval(f"__load({json.dumps(html_to_tree(html))}, 'https://example.com/');")
    return ctx


def test_i_seed_derivation_matches_the_rust_parity_pin():
    """The Python lane's fixture seed — the SAME value the Rust parity test
    pins (persona.rs::test_cross_lane_seed_parity_with_python)."""
    seed = fixture_noise_seed()
    assert seed == "0bc201a5d863fdbf7ee25cded888a24eff03b06775c521a3e1cbe9e930ec13ee", (
        "the cross-lane parity pin drifted — update BOTH lanes' pins together"
    )
    # Profile-scoped: a different profile derives a different seed.
    other = noise_seed(FIXTURE_PERSONA_KEY, FIXTURE_PROFILE_ID + 1)
    assert other != seed
    # 32-byte key required (the wire form is pinned).
    try:
        noise_seed(b"short", FIXTURE_PROFILE_ID)
        raise AssertionError("a short key must refuse")
    except ValueError:
        pass


def test_ii_put_imagedata_get_imagedata_bit_exact():
    """The spec-verbatim lane: putImageData replaces the rect wholesale —
    the dither never applies there, and the round-trip is bit-exact."""
    ctx = _ctx(noise=fixture_noise_seed())
    ctx.eval("""
      var c = document.getElementById('c').getContext('2d');
      var img = c.createImageData(16, 16);
      for (var i = 0; i < img.data.length; i++) img.data[i] = (i * 7) % 256;
      c.putImageData(img, 0, 0);
      var got = c.getImageData(0, 0, 16, 16);
      var same = true;
      for (var j = 0; j < img.data.length; j++) {
        if (img.data[j] !== got.data[j]) { same = false; break; }
      }
      globalThis.__bitexact = same;
    """)
    assert ctx.eval("globalThis.__bitexact") is True


def test_iii_same_size_blit_is_bit_exact_vs_the_dithered_source():
    """The blit exemption: canvas→canvas same-size drawImage carries the
    source's dithered pixels VERBATIM — never a second application."""
    ctx = _ctx(
        "<html><body><canvas id='a' width='16' height='16'></canvas>"
        "<canvas id='b' width='16' height='16'></canvas></body></html>",
        noise=fixture_noise_seed(),
    )
    ctx.eval("""
      var a = document.getElementById('a').getContext('2d');
      var b = document.getElementById('b').getContext('2d');
      a.fillStyle = '#8040c0';
      a.fillRect(0, 0, 16, 16);
      b.drawImage(document.getElementById('a'), 0, 0);
      var pa = a.getImageData(0, 0, 16, 16);
      var pb = b.getImageData(0, 0, 16, 16);
      var same = true;
      for (var j = 0; j < pa.data.length; j++) {
        if (pa.data[j] !== pb.data[j]) { same = false; break; }
      }
      globalThis.__blitexact = same;
      /* And the fill WAS dithered (not the raw color): */
      var flips = 0;
      for (var k = 0; k < pa.data.length; k += 4) {
        if (pa.data[k] !== 0x80 || pa.data[k + 1] !== 0x40 || pa.data[k + 2] !== 0xc0) flips++;
      }
      globalThis.__flippedPixels = flips;
    """)
    assert ctx.eval("globalThis.__blitexact") is True, "the blit must carry the dither verbatim"
    assert ctx.eval("globalThis.__flippedPixels") > 0, "the fill must be dithered at all"


def test_iv_determinism_same_seed_identical_bytes():
    """Same seed across two sessions ⇒ identical canvas bytes (the seed is
    independent of the engine PRNG lane); no seed ⇒ inert."""
    def canvas_bytes(noise: str | None) -> list[int]:
        ctx = _ctx(noise=noise)
        ctx.eval("""
          var c = document.getElementById('c').getContext('2d');
          c.fillStyle = '#336699';
          c.fillRect(0, 0, 16, 16);
          var d = c.getImageData(0, 0, 16, 16).data;
          globalThis.__bytes = [];
          for (var i = 0; i < d.length; i++) globalThis.__bytes.push(d[i]);
        """)
        return ctx.eval("JSON.stringify(globalThis.__bytes)")

    seeded1 = canvas_bytes(fixture_noise_seed())
    seeded2 = canvas_bytes(fixture_noise_seed())
    assert seeded1 == seeded2, "same seed across sessions => identical bytes"

    # A different persona's seed => different bytes (the noise is real).
    other = noise_seed(bytes([i ^ 0x5A for i in FIXTURE_PERSONA_KEY]), FIXTURE_PROFILE_ID)
    seeded_other = canvas_bytes(other)
    assert seeded_other != seeded1, "two personas differ in canvas noise"

    # No seed => the dither is inert: the raw fill, bit-exact.
    inert = canvas_bytes(None)
    ctx0 = _ctx(noise=None)
    ctx0.eval("""
      var c = document.getElementById('c').getContext('2d');
      c.fillStyle = '#336699';
      c.fillRect(0, 0, 16, 16);
      globalThis.__raw = JSON.stringify(Array.from(c.getImageData(0, 0, 16, 16).data));
    """)
    assert inert == ctx0.eval("globalThis.__raw")


def test_v_flip_envelope_on_a_solid_fill():
    """A solid fill over a 16×16 raster: the flipped-channel fraction stays
    within the dither's expected activity range (~30% ± tolerance) — over-
    and under-dithering both fail the envelope."""
    ctx = _ctx(noise=fixture_noise_seed())
    ctx.eval("""
      var c = document.getElementById('c').getContext('2d');
      c.fillStyle = '#808080';
      c.fillRect(0, 0, 16, 16);
      var d = c.getImageData(0, 0, 16, 16).data;
      var flipped = 0, channels = 0;
      for (var i = 0; i < d.length; i += 4) {
        for (var ch = 0; ch < 3; ch++) {
          channels++;
          if (d[i + ch] !== 0x80) flipped++;
        }
      }
      globalThis.__rate = flipped / channels;
    """)
    rate = ctx.eval("globalThis.__rate")
    assert 0.15 <= rate <= 0.45, f"the flip rate must stay in the envelope, got {rate:.3f}"


def test_vi_metadata_flip_carries_the_honest_state():
    """The capture metadata's determinism block: seeded ⇒ the dither version
    + the seed's identity prefix; unseeded ⇒ the honest absence."""
    ctx = _ctx(noise=fixture_noise_seed())
    ctx.eval("__screenshotSVG()")
    meta = json.loads(ctx.eval("__captureMetadata()"))
    d = meta["determinism"]
    assert "persona-keyed coordinate dither" in d["noise"], d
    assert f"v{DITHER_VERSION}" in d["noise"], d
    assert d["persona_seed"] == fixture_noise_seed()[:16], d

    ctx2 = _ctx(noise=None)
    ctx2.eval("__screenshotSVG()")
    meta2 = json.loads(ctx2.eval("__captureMetadata()"))
    d2 = meta2["determinism"]
    assert d2["noise"].startswith("none"), d2
    assert d2["persona_seed"] is None, d2
