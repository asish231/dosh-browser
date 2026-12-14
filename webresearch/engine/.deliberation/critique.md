# CRITIQUE — challenge rounds

## Round 1 (pre-implementation, full question bank pass)

O1. "Embedding Helvetica outlines is a licensing consideration."
  → RESOLVED: user explicitly directed Option A with system fonts; flag the
    consideration in the integration guide + final report. No network downloads.

O2. "Analytic coverage derivation could be wrong (sign/area errors)."
  → RESOLVED: T2 brute-force reference test over all 96 glyphs must pass
    within 0.02; T9 proves the test can fail (broken rasterizer detected).

O3. "Winding orientation uncertainty (TT CW vs CCW, y-flip)."
  → RESOLVED: accumulate signed; final coverage = clamp(|Σ|,0,1); verified by
    T2 reference (which uses true winding by ray casting).

O4. "Composite/implied-midpoint glyph formats could corrupt data."
  → RESOLVED: fontTools BasePen normalizes both; extractor asserts invariants
    (contour starts on-curve, no adjacent off-curve pairs).

O5. "Advance-table swap could break layout tests."
  → RESOLVED: existing assertions are relational (AV<2A, MMM>2·iii); quantified
    delta small vs current approximations; run layout suites after swap.

O6. "QuickJS/ES5 compatibility."
  → RESOLVED: ES5 style only (var, no arrows), no Node APIs in engine code;
    engine tests execute under quickjs.

O7. "Performance of per-call rasterization."
  → RESOLVED: measure (T10); add nothing unless needed; est. ~1ms/string.

O8. "Determinism must hold (persona dither is separate)."
  → RESOLVED: pure float math, no Date/random; T8 byte-identical runs;
    existing determinism test kept (updated semantics).

O9. "Counters metadata shape must survive."
  → RESOLVED: keep 3 fields; glyphs_resampled stays 0 (honest), tests updated
    to new contract; disclosure strings updated (no stale 5x7 claims).

O10. "Pre-mortem: months later, turnstile hash still mismatches Chrome."
  → PARTIAL/residual risk, disclosed: exact Chrome parity depends on font
    chosen by page, hinting, gamma, LCD-vs-gray. Chrome canvas 2D defaults to
    grayscale AA (matches), Helvetica is macOS sans-serif default (matches).
    Subpixel positioning kept (fractional x). Residual risk listed in report.

O11. "measureText ink-box change could break consumers."
  → RESOLVED: only increases realism; relational tests pass; the H4' property
    concerns positions, which stay __glyphPositions-based.

O12. "Scope creep into layout engine."
  → RESOLVED: advance/kern tables are shared by design (layout + canvas must
    agree, like a real browser); no other layout code touched.

Round 1 result: no unresolved objections. Plan approved.
