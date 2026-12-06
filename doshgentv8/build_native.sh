#!/usr/bin/env bash
# build_native.sh — compile OUR forked V8 and link it as the doshgentv8 engine.
#
# Verified against the real rusty_v8 152.2.0 build.rs contract (not guessed):
#   * V8_FROM_SOURCE=1  -> build_v8() + build_binding(); the crate downloads its
#     own gn/ninja (tools/ninja_gn_binaries.py) and Chromium clang, so depot_tools
#     is NOT required.
#   * The crate bundles a COMPLETE V8 15.2 checkout (v8/, build/, buildtools/,
#     third_party/libc++). We vendor it and apply our agentic fork edits to that
#     15.2 tree, so source version == binding version (no 15.9/15.2 mismatch).
#   * build_binding() runs bindgen and REQUIRES Clang 21.1+ via LIBCLANG_PATH.
#     Apple clang 21.0 is one minor short -> use Homebrew LLVM.
#   * GN args are derived from cargo features: v8_enable_pointer_compression=true
#     (our Cargo.toml enables it), v8_enable_sandbox=false, is_debug=false,
#     host_cpu/target_cpu="arm64" on Apple Silicon. Extra args via GN_ARGS.
#
# This script is STAGED and guarded. It never deletes anything. The actual
# compile needs ~15-25 GB free disk, network, and 30-90 min on 10 cores.
#
# Usage:
#   ./build_native.sh check     # verify prerequisites only (safe, no writes)
#   ./build_native.sh vendor    # copy the crate into vendor/v8 (one-time)
#   ./build_native.sh build     # V8_FROM_SOURCE compile + link (long)
#   ./build_native.sh parity    # run the bridge + product parity suite
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(cd "$HERE/.." && pwd)"
VENDOR="$HERE/vendor/v8"
STAGE="${1:-check}"

# The crate version core/Cargo.toml depends on. Keep in sync.
V8_CRATE_VERSION="152.2.0"

log()  { printf '\033[1;34m[native]\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[warn]\033[0m %s\n' "$*"; }
die()  { printf '\033[1;31m[fail]\033[0m %s\n' "$*" >&2; exit 1; }

find_registry_crate() {
  local d
  for d in "$HOME"/.cargo/registry/src/*/v8-"$V8_CRATE_VERSION"; do
    [ -d "$d" ] && { printf '%s' "$d"; return 0; }
  done
  return 1
}

llvm_libclang() {
  # bindgen needs Clang 21.1+; prefer Homebrew LLVM, fall back to brew --prefix.
  if command -v brew >/dev/null 2>&1; then
    local p; p="$(brew --prefix llvm 2>/dev/null || true)"
    if [ -n "$p" ] && [ -d "$p/lib" ]; then printf '%s/lib' "$p"; return 0; fi
  fi
  for p in /opt/homebrew/opt/llvm/lib /usr/local/opt/llvm/lib /usr/lib/llvm-21/lib; do
    [ -d "$p" ] && { printf '%s' "$p"; return 0; }
  done
  return 1
}

cmd_check() {
  log "Prerequisite check (no writes)"
  local ok=1

  # Disk: V8 from-source needs headroom for objects + downloaded clang/toolchain.
  local avail_kb avail_gb
  avail_kb="$(df -k "$REPO" | awk 'NR==2{print $4}')"
  avail_gb=$(( avail_kb / 1024 / 1024 ))
  if [ "$avail_gb" -ge 30 ]; then
    log "disk: ${avail_gb} GB free (>=30 GB OK)"
  else
    warn "disk: only ${avail_gb} GB free; need >=30 GB."
    warn "Reclaim regenerable Cargo artifacts (CONFIRM before running):"
    warn "  cargo clean --manifest-path $REPO/Cargo.toml"
    warn "  cargo clean --manifest-path $REPO/dosh-browser-core/Cargo.toml"
    warn "  cargo clean --manifest-path $HERE/Cargo.toml"
    ok=0
  fi

  command -v python3 >/dev/null 2>&1 && log "python3: $(python3 --version 2>&1)" \
    || { warn "python3 missing (crate build scripts need it)"; ok=0; }

  local lc
  if lc="$(llvm_libclang)"; then
    local cv; cv="$("$lc/../bin/clang" --version 2>/dev/null | head -1 || echo unknown)"
    log "LIBCLANG_PATH candidate: $lc  ($cv)"
    case "$cv" in
      *"version 21.0"*|*"version 20"*|*"version 19"*)
        warn "bindgen requires Clang 21.1+; run: brew install llvm"; ok=0 ;;
    esac
  else
    warn "no LLVM 21+ libclang found; run: brew install llvm"; ok=0
  fi

  if find_registry_crate >/dev/null; then
    log "v8 crate $V8_CRATE_VERSION present in cargo registry (vendor source)"
  else
    warn "v8 crate not in registry; run a cargo build first to fetch it"; ok=0
  fi

  [ -d "$VENDOR/v8" ] && log "vendored fork tree present: $VENDOR/v8" \
    || warn "not vendored yet; run: ./build_native.sh vendor"

  if [ "$ok" = 1 ]; then log "CHECK PASSED"; else warn "CHECK INCOMPLETE — resolve the items above"; fi
}

cmd_vendor() {
  local src; src="$(find_registry_crate)" || die "v8 crate not in registry; cargo build first"
  if [ -d "$VENDOR/v8" ]; then
    log "already vendored at $VENDOR (skip copy; delete it manually to re-vendor)"
  else
    log "vendoring crate $src -> $VENDOR"
    mkdir -p "$HERE/vendor"
    cp -R "$src" "$VENDOR"
    chmod -R u+w "$VENDOR"
    log "vendored. Next: apply fork edits to $VENDOR/v8 (see patches-15.2/), then"
    log "add to $HERE/Cargo.toml:"
    log "    [patch.crates-io]"
    log "    v8 = { path = \"vendor/v8\" }"
  fi
}

cmd_build() {
  [ -d "$VENDOR/v8" ] || die "not vendored; run: ./build_native.sh vendor"
  grep -q 'patch.crates-io' "$HERE/Cargo.toml" 2>/dev/null \
    || die "add [patch.crates-io] v8 = { path = \"vendor/v8\" } to $HERE/Cargo.toml first"
  local lc; lc="$(llvm_libclang)" || die "need Clang 21.1+ (brew install llvm)"
  log "building forked V8 from source (this downloads gn/ninja/clang, then compiles)"
  log "LIBCLANG_PATH=$lc"
  ( cd "$HERE" && \
    V8_FROM_SOURCE=1 \
    LIBCLANG_PATH="$lc" \
    PYO3_PYTHON="${PYO3_PYTHON:-$REPO/.venv/bin/python}" \
    cargo build --release )
  log "build done. Artifact: $HERE/target/release/libdoshgentv8_rust.dylib"
}

cmd_parity() {
  log "running bridge parity (fork vs QuickJS oracle)"
  ( cd "$HERE" && "${PYO3_PYTHON:-$REPO/.venv/bin/python}" test_rust_bridge.py )
  log "running product test suite"
  ( cd "$REPO" && .venv/bin/python -m pytest tests/ -q )
}

case "$STAGE" in
  check)  cmd_check ;;
  vendor) cmd_vendor ;;
  build)  cmd_build ;;
  parity) cmd_parity ;;
  *) die "unknown stage '$STAGE' (use: check|vendor|build|parity)" ;;
esac