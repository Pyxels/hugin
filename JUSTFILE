# Tools come from the flake dev shell (direnv, or `nix develop -c just <recipe>`).

set shell := ["bash", "-euo", "pipefail", "-c"]

# Every recipe uses the emulator, only `just phone` and `just fetch-reports` a connected phone
export ANDROID_SERIAL := "emulator-5554"

root := 'adb -s emulator-5554 root > /dev/null; until adb -s emulator-5554 shell true 2> /dev/null; do sleep 0.5; done' # right after a boot the device is offline for a moment
open := "am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n de.hugin.app.debug/de.hugin.app.MainActivity"

_default:
    @{{ just_executable() }} --list

# The gate before every commit and in CI: hooks, crate boundaries, clippy, Rust tests, Android lint and debug build
check:
    git add -N . # hooks skip untracked files
    prek run --all-files
    cargo metadata --no-deps --format-version 1 | jq -e -f nix/boundaries.jq > /dev/null
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace --quiet
    cd android && gradle --console=plain --quiet lintDebug assembleDebug
    @echo "check passed"

# Formats everything; `check` fails on a file a hook had to change
fmt:
    git add -N .
    prek run --all-files > /dev/null || prek run --all-files

# Release APK, signed with the release key when set, else the debug key: android/app/build/outputs/apk/release
apk abi=env("HUGIN_ABI", ""):
    cd android && HUGIN_ABI={{ abi }} gradle --console=plain assembleRelease
    ls -lh android/app/build/outputs/apk/release/*.apk

# Runs the emulator until `just emulator-stop`, headless unless other flags are given; the first run downloads it and creates its device
emulator *flags="-no-window":
    #!/usr/bin/env bash
    set -euo pipefail
    out="$(nix build .#emulator --no-link --print-out-paths)"
    export ANDROID_HOME="$out/libexec/android-sdk" ANDROID_SDK_ROOT="$out/libexec/android-sdk"
    if ! "$out/bin/avdmanager" list avd -c | grep -qx hugin; then
        image="$(cd "$ANDROID_HOME/system-images" && echo */*/*)"
        echo no | "$out/bin/avdmanager" create avd -n hugin -d pixel_8 -k "system-images;${image//\//;}" > /dev/null
    fi
    if pgrep -f -- "-avd hugin" > /dev/null; then
        echo "The emulator already runs."
        exit 0
    fi
    rm -rf ~/.android/avd/hugin.avd/*.lock
    # A test may have left the network off
    (
        until [ "$(timeout 5 adb -s emulator-5554 shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" = 1 ]; do
            sleep 2
            kill -0 $$ 2> /dev/null || exit 0
        done
        adb -s emulator-5554 shell "svc wifi enable; svc data enable"
    ) &
    # Resumed from a snapshot it shuts itself down within a minute
    exec "$out/bin/emulator" -avd hugin -port 5554 -no-snapshot {{ flags }}

# Stops the emulator and waits until it is gone
emulator-stop:
    #!/usr/bin/env bash
    set -euo pipefail
    timeout 5 adb -s emulator-5554 emu kill > /dev/null 2>&1 || true
    for _ in {1..30}; do
        pgrep -f -- "-avd hugin" > /dev/null || exit 0
        sleep 1
    done
    echo "The emulator is still running." >&2
    exit 1

# Waits for the emulator, installs the debug build next to the released app, starts it and saves target/screenshot.png
run:
    @command -v gradle > /dev/null || { echo "Not in the dev shell: nix develop -c just run" >&2; exit 1; }
    for _ in {1..45}; do [ "$(timeout 5 adb shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" = 1 ] && break; sleep 2; done
    adb get-state > /dev/null
    cd android && gradle --console=plain -q installDebug
    adb shell {{ open }} > /dev/null
    sleep 1
    adb exec-out screencap -p > target/screenshot.png

# For the user only, never for agents: installs the debug build on the connected phone, next to the released app and with its data kept
phone:
    #!/usr/bin/env bash
    set -euo pipefail
    command -v gradle > /dev/null || { echo "Not in the dev shell: nix develop -c just phone" >&2; exit 1; }
    phone="$({{ just_executable() }} _phone)"
    # Never at the fake servers.
    (cd android && env -u HUGIN_CLAUDE_HOST -u HUGIN_GARMIN_HOST gradle --console=plain -q assembleDebug)
    adb -s "$phone" install -r android/app/build/outputs/apk/debug/app-debug.apk
    adb -s "$phone" shell {{ open }} > /dev/null

# For the user only, never for agents: unzips all feedback reports saved in the Download folder of the connected phone, each file into its own folder under reports/, and deletes each file on the phone once that worked
fetch-reports:
    #!/usr/bin/env bash
    set -euo pipefail
    phone="$({{ just_executable() }} _phone)"
    {{ just_executable() }} _fetch-reports "$phone"

# The serial number of the one connected phone, never the emulator
_phone:
    #!/usr/bin/env bash
    set -euo pipefail
    mapfile -t phones < <(adb devices | awk '$2 == "device" && $1 !~ /^emulator-/ { print $1 }')
    if [ "${#phones[@]}" -ne 1 ]; then
        echo "Needs exactly one phone with USB debugging allowed, found ${#phones[@]}:" >&2
        adb devices -l | grep -v '^emulator-' >&2
        exit 1
    fi
    echo "${phones[0]}"

_fetch-reports device:
    #!/usr/bin/env bash
    set -euo pipefail
    files="$(adb -s {{ device }} shell ls -1 /sdcard/Download | tr -d '\r')"
    # Only what Hugin and the file picker name: nothing else may ever be deleted
    pattern='^hugin-feedback-[0-9]{4}-[0-9]{2}-[0-9]{2}( \([0-9]+\))?\.zip$'
    mapfile -t names < <(grep -E "$pattern" <<< "$files")
    if [ "${#names[@]}" -eq 0 ]; then
        echo "No reports in Download. In Hugin: Settings, Feedback, Reports, Save all." >&2
        exit 1
    fi
    mkdir -p reports
    zip="$(mktemp reports/.zip-XXXXXX)"
    trap 'rm -f "$zip"' EXIT
    failed=0
    for name in "${names[@]}"; do
        folder="reports/${name%.zip}"
        n=2
        while [ -e "$folder" ]; do folder="reports/${name%.zip}-$((n++))"; done
        if ! { adb -s {{ device }} pull -q "/sdcard/Download/$name" "$zip" \
            && unzip -tqq "$zip" && unzip -q "$zip" -d "$folder" && [ -s "$folder/reports.json" ]; }; then
            rm -rf "$folder"
            echo "Failed, and still on the phone: $name" >&2
            failed=1
        elif adb -s {{ device }} shell "rm '/sdcard/Download/$name'"; then
            echo "$folder"
        else
            echo "$folder, but the file could not be deleted from the phone: $name" >&2
            failed=1
        fi
    done
    exit "$failed"

# Taps the element with exactly this text or content description, the nth (or `last`) in a list of all matches if there are several; scrolls down to find it, unless a dialog or sheet is open or it is told not to: `just tap <text> 1 stay`
tap text n="" scroll="":
    #!/usr/bin/env bash
    set -euo pipefail
    last=""
    IFS=' x' read -r width height <<< "$(adb shell wm size | tail -1 | grep -o '[0-9]*x[0-9]*')"
    for _ in {1..10}; do
        # No-break spaces look like normal ones
        screen="$(timeout 20 adb exec-out uiautomator dump /dev/tty | sed 's/\xc2\xa0\|\xe2\x80\xaf/ /g')"
        bounds="$(grep -oP '<node[^>]*(text|content-desc)="\Q{{ text }}\E"[^>]*bounds="\K[^"]*' <<< "$screen" | sed -n '{{ if n == "last" { "$" } else { n } }}p' || true)"
        [ -z "$bounds" ] && [ "$screen" != "$last" ] && [ "{{ scroll }}" != stay ] || break
        # A dialog or sheet is a second window, and a swipe would close it or move what is below
        [ "$(adb shell dumpsys window windows | grep -c 'Window #.* de.hugin.app.*MainActivity}')" -le 1 ] || break
        last="$screen"
        adb shell input swipe $((width / 2)) $((height * 3 / 5)) $((width / 2)) $((height * 3 / 10)) 300
        sleep 1
    done
    if [ -z "$bounds" ]; then
        echo "Not found: {{ text }}. On screen now:" >&2
        grep -oP '(text|content-desc)="\K[^"]+' <<< "$screen" | head -30 | paste -sd "|" >&2 || true
        exit 1
    fi
    if [ "$(wc -l <<< "$bounds")" -gt 1 ]; then
        echo "Several match, choose one with \`just tap '{{ text }}' <n>\`:" >&2
        nl <<< "$bounds" >&2
        exit 1
    fi
    read -r left top right bottom <<< "$(tr -c '0-9\n' ' ' <<< "$bounds")"
    adb shell input tap $(((left + right) / 2)) $(((top + bottom) / 2))

# Taps a field like `just tap`, types into it and hides the keyboard: `just type <field> <text>`, ASCII only
type field text n="": (tap field n)
    @sleep 0.5
    @adb shell "input text $(printf %q {{ quote(replace(text, " ", "%s")) }})"
    @sleep 0.5
    @{{ just_executable() }} hide-keyboard

# Hides the on-screen keyboard; does nothing when there is none, unlike the back key
hide-keyboard:
    #!/usr/bin/env bash
    set -euo pipefail
    shown() { adb shell dumpsys input_method | grep mInputShown=true > /dev/null; }
    shown || exit 0
    adb shell input keyevent BACK
    # Still closing it would look open to the next call, whose back key would then leave the screen
    for _ in {1..20}; do
        shown || exit 0
        sleep 0.2
    done

# Sets the emulator's clock, such as "2026-12-31 23:59:30"; without a time, or after a restart, it follows the real one again
clock time="":
    @{{ root }}
    @adb -s emulator-5554 shell settings put global auto_time {{ if time == "" { "1" } else { "0" } }}
    @adb -s emulator-5554 shell "date '{{ if time == "" { datetime("%Y-%m-%d %H:%M:%S") } else { time } }}'" > /dev/null
    @adb -s emulator-5554 shell am broadcast -a android.intent.action.TIME_SET > /dev/null

# Turns the emulator's network `on`, `off` or `slow`, which adds 2.5 s to every answer
network state:
    @{{ root }}
    @adb -s emulator-5554 shell "for device in wlan0 eth0; do tc qdisc del dev \$device root 2> /dev/null; {{ if state == "slow" { "tc qdisc add dev \\$device root netem delay 2500ms" } else { "true" } }}; done; svc wifi {{ if state == "off" { "disable" } else { "enable" } }}; svc data {{ if state == "off" { "disable" } else { "enable" } }}"

# Shows what a query finds in the debug app's database on the emulator, while the app runs
sql query:
    @{{ root }}
    @adb -s emulator-5554 shell "sqlite3 -readonly -header -cmd '.timeout 5000' /data/data/de.hugin.app.debug/files/hugin.db" <<< {{ quote(query) }}

# Runs SQL on the debug app's database on the emulator and restarts the app
seed sql:
    @{{ root }}
    @adb -s emulator-5554 shell am force-stop com.android.documentsui # a file picker left open would cover the app
    @adb -s emulator-5554 shell am force-stop de.hugin.app.debug
    @adb -s emulator-5554 shell "test -s /data/data/de.hugin.app.debug/files/hugin.db || { {{ open }} > /dev/null; sleep 3; am force-stop de.hugin.app.debug; }" # the app creates its database
    @adb -s emulator-5554 shell "sqlite3 /data/data/de.hugin.app.debug/files/hugin.db" <<< {{ quote("PRAGMA foreign_keys = ON; " + sql) }}
    @adb -s emulator-5554 shell {{ open }} > /dev/null

# Resets the debug app on the emulator, then loads a year of made-up data up to today into it
seed-year: reset
    @{{ just_executable() }} seed "$(cat tools/seed-year.sql)"

# Loads the week of the training designs on top of that year, and sets the clock to its Thursday, 18 February 2027
seed-week: (clock "2027-02-18 07:30:00") seed-year
    @{{ just_executable() }} seed "$(cat tools/seed-week.sql)"

# Loads the made-up year into a new database, target/seed.db, without an emulator, and shows its row counts; tries the design week on a copy
try-seed:
    rm -f target/seed.db*
    HUGIN_DB="$PWD/target/seed.db" cargo test --quiet -p hugin-bridge --lib -- --ignored new_database > /dev/null
    sqlite3 -bail target/seed.db < tools/seed-year.sql
    cp target/seed.db target/seed-week.db
    (echo "PRAGMA foreign_keys = ON;"; cat tools/seed-week.sql) | sqlite3 -bail target/seed-week.db # with -bail and -cmd together it reads no input
    sqlite3 target/seed.db "SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name" | while read -r table; do echo "$table $(sqlite3 target/seed.db "SELECT count(*) FROM \"$table\"")"; done | column -t

# Asks the coach a question about the data of `just try-seed` with the key in the file $HUGIN_CLAUDE_KEY, and shows what it looks up, answers, proposes and costs: `just ask <question> sonnet`. $HUGIN_NOW, such as 2026-12-23T18:30:00, is the time it is asked at, else now. `after` goes on with the last conversation: `go-on`, or `accept`, `decline` or `take-back` for its cards first
ask question model="opus" after="":
    @test -f target/seed.db || { echo "First: just try-seed" >&2; exit 1; }
    @HUGIN_DB="$PWD/target/seed.db" HUGIN_NOW="${HUGIN_NOW:-$(date +%FT%T)}" HUGIN_MODEL={{ quote(model) }} HUGIN_AFTER={{ quote(after) }} HUGIN_QUESTION={{ quote(question) }} HUGIN_CLAUDE_KEY="${HUGIN_CLAUDE_KEY:-$HOME/.config/hugin/claude-key}" cargo test --quiet -p hugin-bridge --lib -- --ignored --nocapture ask_claude

# Deletes all data of the debug app on the emulator with its exports and stops it, for a clean start
reset:
    @adb -s emulator-5554 shell "pm clear de.hugin.app.debug > /dev/null; rm -f /sdcard/Documents/hugin-*.db* /sdcard/Download/hugin-*.db* /sdcard/Download/hugin-feedback-*.zip"

# Kills the debug app in the background, as the system does when memory is short, and opens it again
kill:
    @adb -s emulator-5554 shell input keyevent HOME
    @sleep 2
    @adb -s emulator-5554 shell am kill de.hugin.app.debug
    @sleep 1
    @if adb -s emulator-5554 shell pidof de.hugin.app.debug > /dev/null; then echo "The app is still running." >&2; exit 1; fi
    @adb -s emulator-5554 shell {{ open }} > /dev/null

# Turns the emulator's screen: 0 is upright, 1 is on its side
rotate side:
    @adb -s emulator-5554 shell "settings put system accelerometer_rotation 0; settings put system user_rotation {{ side }}"

# Sets how many pixels an inch of the emulator has: 480 makes it 360 dp wide, 540 makes it 320 dp, `reset` is normal
density pixels:
    @adb -s emulator-5554 shell wm density {{ pixels }} > /dev/null

# Sets the emulator's font size, such as 1.5; 1 is normal
font scale:
    @adb -s emulator-5554 shell settings put system font_scale {{ scale }}
