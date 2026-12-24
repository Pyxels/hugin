#!/usr/bin/env bash
# Builds the Rust core for the app. Gradle runs it (app/build.gradle.kts).
#   build-rust.sh bindings <dir>: the Kotlin bindings, from an unstripped host build
#   build-rust.sh library <profile> <dir> <min-sdk> <abi>...: the library, cross-compiled for Android
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in
  bindings)
    cargo build -p hugin-bridge --lib
    cargo run -q -p hugin-bindgen -- generate \
      --library "${CARGO_TARGET_DIR:-target}/debug/libhugin_bridge.so" --language kotlin --out-dir "$2" --no-format
    ;;
  library)
    profile="$2" out="$3" min_sdk="$4"
    shift 4
    targets=()
    for abi in "$@"; do targets+=(-t "$abi"); done
    cargo ndk "${targets[@]}" -P "$min_sdk" -o "$out" build -p hugin-bridge --lib --profile "$profile"
    ;;
  *)
    echo "usage: build-rust.sh bindings <dir> | library <profile> <dir> <min-sdk> <abi>..." >&2
    exit 2
    ;;
esac
