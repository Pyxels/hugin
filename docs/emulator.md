# Emulator

Look at every UI change in it. Cloud sessions have none.

- Start: `nix develop -c just emulator` as a background task; it runs until `just emulator-stop`. Then `just run` and read `target/screenshot.png`.
- Operate: `just tap <text>`, `just type <field> <text>`, `just hide-keyboard`. `just tap <text> 1 stay` is faster when the text is on screen. In the notification shade tap by coordinates.
- What must survive: `just kill`, `just rotate 1`, `just font 1.5`, `just network off` or `slow`. A font change closes dialogs and some sheets: set the size first.
- Data: `just reset` for a clean start, `just seed <sql>` loads made-up data and restarts the app, so seed before navigating, `just sql <query>` reads. Garmin values on screen come from `daily_metric`.
- Day: `just clock <time>`.
- On-screen keyboard: `adb shell settings put secure show_ime_with_hard_keyboard 1`.
- Permission asked again: `adb shell pm revoke`, then `pm clear-permission-flags`.
- Notifications: `just run` removes them. `adb logcat -b events -d | grep notification_alert` shows whether one made a sound.
- An expanded sheet needs two back presses.
- Camera: `just emulator "-no-window -camera-back imagefile:<png>"` shows it a picture, read again whenever the camera opens: a small barcode made with `zint-qt`, or a photo about 1000 px wide at the left of a 1500 x 2000 canvas. `none` for both cameras gives no camera.
- Release build: `nix develop -c env HUGIN_ABI=x86_64 just apk`; the shell itself sets another ABI.
