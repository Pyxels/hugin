# Emulator

Look at every UI change in it. Cloud sessions have none. Agents never touch a connected phone: `just phone` and `just fetch-reports` are the user's. The dev shell sets `ANDROID_SERIAL` to the emulator; without the shell pass `-s emulator-5554`.

- Start: `nix develop -c just emulator` as a background task; it runs until `just emulator-stop`, or until the shell or agent that started it ends. Then `just run` and read `target/screenshot.png`.
- Operate: `just tap <text>`, `just type <field> <text>`, `just hide-keyboard`. `just tap <text> 1 stay` is faster when the text is on screen. In the notification shade tap by coordinates. A tab may share its name with a heading on the screen: tap it by coordinates.
- Many steps in one go, much faster: `tools/drive.py`, whose first lines say how.
- Many states of the same data: seed, `save()`, enter the keys, whose first sync changes the data, then `restore(<time>, <sql>)` for each, all in `tools/drive.py`. The keys stay.
- Type only with `just type <field> <text>`: plain `input text` is lost without a word when no field has the focus, as in a sheet that just opened.
- Double tap everything that adds, removes or toggles, in both directions, with both taps in one `adb shell "input tap X Y; input tap X Y"`: parallel calls lose taps.
- A tap within 2 s after a swipe only stops the scrolling. Tap Undo directly after the action, without a `show()` between: the message is gone after seconds. Close a sheet with Back. `just tap` scrolls down only: go to the top first. A field can share its text with its label: `just type Time 50 2`, `just type "API key" <key> 2`, for Claude after `just tap Agree` at the end of the consent and `just tap "Paste the key"`. Wait for an animation before a screenshot, or read the texts with `adb shell uiautomator dump`; TalkBack is not installed, and the dump lacks state descriptions and custom actions. A drag is `input motionevent DOWN`, `MOVE` and `UP` in one `adb shell`. `just reset` deletes exports too; to try an import use `adb shell pm clear de.hugin.app.debug`.
- Toasts are missing from the `uiautomator` dump: only a screenshot shows them.
- What must survive: `just kill`, `just rotate 1`, `just font 1.5`, `just network off` or `slow`. Doze is `dumpsys deviceidle enable deep`, then `force-idle`; `unforce` and `disable deep` end it. `just density 480` is 360 dp wide, 540 is 320 dp, `reset` normal; `size(360, 2)` in `tools/drive.py` sets the font too. A layout change is looked at with 360 dp at font 2 and 320 dp at font 1, with one long word as a name and one name of two lines. A font change closes dialogs and some sheets: set the size first.
- Data: `just reset` for a clean start (it leaves the app closed: `just run`), `just seed-year` resets and loads a year of made-up data (`just try-seed` tries it without an emulator), `just seed <sql>` your own, and restarts the app at Today (`just kill` returns to the last screen), so seed before navigating, `just sql <query>` reads; deleted rows stay with `deleted_at`. Garmin values in habits, check-ins and targets come from `daily_metric`, the cards on Today and Health from the `garmin_*` tables.
- Claude and Garmin with made-up answers: `tools/fake-claude.py` and `tools/fake-garmin.py`, whose first lines say how. `HUGIN_CLAUDE_HOST` and `HUGIN_GARMIN_HOST` point a debug build at them.
- The seeds count as just synced for an hour. Never synced: `just reset`, or `just seed "UPDATE garmin_sync SET synced_at = NULL; DELETE FROM garmin_kind"`.
- Design week of the training: `just seed-week`, which also sets the clock. Its morning check-in is done; to see the card: `just seed "DELETE FROM checkin WHERE day = '2027-02-18'"`.
- Day: `just clock <time>`, before `just seed-year`, which counts from the emulator's day. After moving the clock on, run it again, or set `until_day` of `activity` in `metric_complete` to the new day: until then a missed workout counts as still to come, and a new week suggests no calories for training. The morning check-in shows only in the morning: `just clock "<day> 08:00:00"`. With the clock far ahead real HTTPS requests fail: use the fake servers.
- A new day begins at 4:00. To see an open screen cross it, `restore("<day> 03:59:00")`, open the screen, then in the steps `while shell("date +%H%M").strip() < "0400": time.sleep(1)`.
- On-screen keyboard: `adb shell settings put secure show_ime_with_hard_keyboard 1`.
- `just reset`, `just seed-year` and any `pm clear` lose the Claude and Garmin keys and the camera permission: enter them afterwards.
- Permission asked again: `adb shell pm revoke`, then `pm clear-permission-flags`.
- Notifications: `just run` removes them. `adb logcat -b events -d | grep notification_alert` shows whether one made a sound.
- An expanded sheet needs two back presses.
- Back gesture: `adb shell cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.gestural`, back to buttons with `...navbar.threebutton`.
- Camera: `just emulator "-no-window -camera-back imagefile:<png>"` shows it a picture, read again whenever the camera opens: a small barcode made with `zint-qt`, or a photo about 1000 px wide at the left of a 1500 x 2000 canvas. `none` for both cameras gives no camera.
- File picker: it opens in the last folder used, and Back goes up a folder before it cancels.
- Private data: `just run` saves a screenshot in `target/`, so install with `gradle installDebug` from `android/`, keep pictures outside the repository and end with `just reset`.
- Before `just check`: `just fmt`, as `check` fails on a file that a hook has to change.
- Release build: `just apk x86_64`.
