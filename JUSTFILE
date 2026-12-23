# Tools come from the flake dev shell (direnv, or `nix develop -c just <recipe>`).

set shell := ["bash", "-euo", "pipefail", "-c"]

_default:
    @{{ just_executable() }} --list

# The gate before every commit and in CI: hooks, crate boundaries, clippy, Rust tests, Android lint and debug build
check:
    prek run --all-files
    cargo metadata --no-deps --format-version 1 | jq -e -f nix/boundaries.jq > /dev/null
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    cd android && gradle --console=plain lintDebug assembleDebug

# Release APK, signed with the release key when set, else the debug key: android/app/build/outputs/apk/release
apk:
    cd android && gradle --console=plain assembleRelease

# Installs the debug build on the phone connected over adb, next to the released app
install:
    cd android && gradle --console=plain installDebug
