# Android app

- Kotlin shows what the core returns and decides nothing: no calculations, no SQL, no HTTP. A new capability starts in a Rust crate.
- Screens read with `Core.query`, which reads again after every write while the app is visible, and on return; writes go through `Core.write`, `Core.send` when nobody waits for them, or `Core.writeOverNetwork` when they wait for the network. Pure bridge functions that read no data may be called directly. A call of the core or of `Secrets` cannot be cancelled: call `ensureActive()` before using what it returned or threw.
- The bindings (`de.hugin.bridge`) are generated on every build. Never edit or commit them.
- Every UI string is a string resource; one with a counted word is a plural, or lint fails. It takes any `%d` or `%,d` before a word for one: shorten units ("h", "min") or use `%.0f`, and `%s` in "2 of 7 days". Colours, type and spacing come from `ui/theme`, never raw values in a screen.
- Look in `ui/components` before writing a helper: `askingBack` for input that Back would lose, `AskingSheet` for a sheet with input (compose a dialog after the sheet it lies over), `Appearing` and `MovingRows` for what comes and goes, `CardsBelow` against taps on what moved, `ignoringTapsAfter` for buttons that change, appear or go after a write.
- A write that may ask a question back has written nothing yet: guard the input until it is done.
- `gradle lintDebug` in `android/` shows what fails in `just check` beyond the compiler.
- Screens follow `docs/design/`. A screen without a design is derived from the designed ones.
- A receiver reads `intent.action`, or lint fails.
- No DI framework, no Google Play Services.
- SDK, NDK and ABI versions live in `nix/android.nix`, library versions in `gradle/libs.versions.toml`.
- Secrets (Garmin key, Claude API key) are stored encrypted with the Android Keystore and handed to the core per call. They are typed in `PasswordField`, which hides them from accessibility services.
- `onDispose` does not run when the app is removed from recents: save on stop too.
- `pointerInput` gets no `onDragCancel` when its screen goes away under a finger held still: end the drag in `onDispose` too.
- A key above a `rememberSaveable` hashes the same in every process: a string, number or enum, not a data class holding an enum.
- A screen lives on for a moment after it is left: what finishes there checks that it is still open.
- A document from the file picker may be an existing file of the user: delete it only if the app wrote to it or it is empty.
- After a UI change, look at it in the emulator: `docs/emulator.md`.
