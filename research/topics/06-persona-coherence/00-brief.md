# Brief 06 — Persona Coherence (Fingerprint Entropy Math)

## Problem
The engine's identity is internally contradictory, and fingerprinting vendors see it:
1. UA frozen at Chrome 124 (`fetch.rs:48`) over an engine that is actually V8 15.2 linked as `rusty_v8 152.2.0` — version-coherence scripts (CreepJS-class) flag UA-vs-JS-feature mismatches.
2. `webresearch/device.py:1-8` deliberately reports REAL host facts ("Nothing here is fabricated") — which can contradict the macOS-Chrome persona when running on a Linux box.
3. Canvas/WebGL are deterministic software rasters → low-entropy fingerprint surfaces (a real browser's canvas hash varies with GPU/driver).
4. Incoherent static trio: `screen` 1920×1080, `devicePixelRatio` hardcoded 2 (`minidom.js:11937`), `visualViewport` static 1280×720 (`:11938-11948`).
5. Incoherent permissions: `Permissions.query` → granted for everything (`:11617-11624`) vs geolocation `PERMISSION_DENIED` (`:11685`) vs `Notification.permission "denied"` (`:11950-11960`).
6. Audio decode honest-silent; no font enumeration; WebGL vendor/renderer strings (verify what they say — grep).
7. The no-forgery rule: the honest path is a **consistent synthetic persona**, not forged hardware attestation (which is a stated non-goal).

## What the research must answer
1. **The persona model:** one JSON persona document (Chrome version V, OS, GPU class, screen/DPR triple, timezone, locale, installed-font set, media devices, WebRTC IP behavior) that EVERY surface reads from — UA, sec-ch-ua, navigator.*, screen/visualViewport/devicePixelRatio, WebGL strings, canvas noise policy, permissions, Intl. Today's code has these scattered (device.py, fetch.rs, minidom.js shims) — prove the single-source design kills the contradiction class by enumerating every current read site (grep them).
2. **Entropy math (required, worked):** model the fingerprint as a random vector; compute the current persona's entropy H(current) vs a coherent persona's H(target) vs a real Chrome population's H(real). Derive: (a) Shannon entropy of each surface's value distribution (state assumptions, count categories explicitly — e.g., screen sizes from a fixed top-k list); (b) the DETECTION model: a vendor sees inconsistencies as a likelihood ratio — derive the probability that the current incoherent trio (screen/DPR/viewport) occurs in the real population (P(trio) ≈ product of marginals if independent — justify or refute independence); (c) canvas/WebGL hash entropy under deterministic software rendering (derive the bits of entropy = log2(number of distinct achievable outputs) — for a deterministic raster it's ~0 within a build; show why that alone is a strong bot signal and what honest noise (seeded per-profile, disclosed) adds).
3. **Version-sync lifecycle:** UA/sec-ch-ua/navigator must move together with the V8 build; derive the drift table (Chrome N ↔ V8 M mapping — cite the actual mapping for the versions in play, 124↔V8 ?, 15.2↔Chrome ~?) and the update policy (refresh cadence, tied to the fork compile story).
4. **Honesty contract:** every synthetic value must be internally consistent but never claim hardware attestation; the persona file is disclosed, seeded, and reproducible (deterministic per profile id) — no per-request randomness (derive why per-request randomness is itself detectable: entropy instability across visits).
5. **Permissions coherence:** derive the coherent permission state machine (Notification denied + geolocation prompt-denied + query reflecting BOTH) — one source of truth.

## Success looks like
The persona document schema, the entropy model with worked numbers for the top surfaces, the enumeration of every read site that migrates, the drift-table derivation, the seeded-noise policy with its disclosure text, and the test plan (coherence invariant tests: any surface pair contradiction = test failure).
