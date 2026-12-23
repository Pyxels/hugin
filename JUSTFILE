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

# Starts the emulator in the background, headless unless other flags are given; the first run downloads it and creates its device. `adb emu kill` stops it
emulator *flags="-no-window":
    #!/usr/bin/env bash
    set -euo pipefail
    out="$(nix build .#emulator --no-link --print-out-paths)"
    export ANDROID_HOME="$out/libexec/android-sdk" ANDROID_SDK_ROOT="$out/libexec/android-sdk"
    if ! "$out/bin/avdmanager" list avd -c | grep -qx hugin; then
        image="$(cd "$ANDROID_HOME/system-images" && echo */*/*)"
        echo no | "$out/bin/avdmanager" create avd -n hugin -d pixel_8 -k "system-images;${image//\//;}" > /dev/null
    fi
    if ! adb devices | grep -q "^emulator-5554"; then
        nohup "$out/bin/emulator" -avd hugin -port 5554 {{ flags }} > /dev/null 2>&1 &
    fi
    adb -s emulator-5554 wait-for-device
    until [ "$(adb -s emulator-5554 shell getprop sys.boot_completed | tr -d '\r')" = 1 ]; do sleep 2; done
    echo "The emulator runs as emulator-5554."

# Installs the debug build on the connected phone or emulator, next to the released app, starts it and saves target/screenshot.png
run:
    cd android && gradle --console=plain -q installDebug
    adb shell am start -W -n de.hugin.app.debug/de.hugin.app.MainActivity > /dev/null
    sleep 1
    adb exec-out screencap -p > target/screenshot.png
