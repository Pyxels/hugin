#!/usr/bin/env bash
# Builds the Rust core for the app. Gradle runs it (app/build.gradle.kts).
#   build-rust.sh bindings <dir>: the Kotlin bindings, from an unstripped host build
#   build-rust.sh library <profile> <dir> <abi> <min-sdk>: the library, cross-compiled for Android
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in
  bindings)
    cargo build -p hugin-bridge --lib
    cargo run -q -p hugin-bindgen -- generate \
      --library target/debug/libhugin_bridge.so --language kotlin --out-dir "$2" --no-format
    ;;
  library)
    cargo ndk -t "$4" -P "$5" -o "$3" build -p hugin-bridge --lib --profile "$2"
    ;;
  *)
    echo "usage: build-rust.sh bindings <dir> | library <profile> <dir> <abi> <min-sdk>" >&2
    exit 2
    ;;
esac
