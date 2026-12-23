# Android app

- Kotlin shows what the core returns and decides nothing: no calculations, no SQL, no HTTP. A new capability starts in a Rust crate.
- Screens read with `Core.query`, which reads again after every write; writes go through `Core.write`, `Core.send` when nobody waits for them, or `Core.writeOverNetwork` when they wait for the network. Pure bridge functions that read no data may be called directly.
- The bindings (`de.hugin.bridge`) are generated on every build. Never edit or commit them.
- Every UI string is a string resource; one with a counted word is a plural, or lint fails; it also takes `%d kcal` for one, so units use `%.0f`. Colours, type and spacing come from `ui/theme`, never raw values in a screen.
- Screens follow `docs/design/`. A screen without a design is derived from the designed ones.
- No DI framework, no Google Play Services.
- SDK, NDK and ABI versions live in `nix/android.nix`, library versions in `gradle/libs.versions.toml`.
- Secrets (Garmin key, Claude API key) are stored encrypted with the Android Keystore and handed to the core per call. They are typed in `PasswordField`, which hides them from accessibility services.
- A document from the file picker may be an existing file of the user: delete it only if the app wrote to it or it is empty.
- After a UI change in a local session, look at it: `nix develop -c just emulator` as a background task (it runs until `just emulator-stop`), `just run`, then read `target/screenshot.png`. `just tap <text>`, `just hide-keyboard` and `adb shell input text` operate the app, `just clock <time>` changes the day, `just seed <sql>` loads made-up data, `just sql <query>` reads it. `HUGIN_ABI=x86_64 just apk` builds a release version for the emulator. For the on-screen keyboard: `adb shell settings put secure show_ime_with_hard_keyboard 1`. `just tap` sees nothing in the shade while a notification counts: tap by coordinates. To be asked for a permission again: `adb shell pm revoke`, then `pm clear-permission-flags`. Cloud sessions have no emulator.
