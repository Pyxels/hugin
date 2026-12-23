# Decisions

Settled. Do not reopen without the user. New ones: `/adr`.

1. **Local-first Android app, no server.** Server and web may follow, so user-authored rows are sync-ready: UUIDv7 id, `updated_at`, soft delete.
2. **Rust core, Compose UI, UniFFI bridge.** The logic is tested on the host without an emulator and can serve a later server.
3. **The core owns the database and the network.** Kotlin has no SQL and no HTTP.
4. **The core is blocking, without an async runtime.** Kotlin calls it off the main thread. Simpler than async across the bridge.
5. **Kotlin announces changes.** Every write goes through `Core.write`, or `Core.writeOverNetwork` if it waits for the network, which tells screens to query again. No callbacks from Rust.
6. **One crate per module, none depending on another.** Shared daily numbers go through `daily_metric` in the store.
7. **Tests only for silent-failure logic in Rust.** No Android or UI tests: the UI is checked by using the app.
8. **Everything comes from the nix dev shell,** locally, in CI and in cloud sessions. No Gradle wrapper, no rustup.
9. **Specs are markdown files in `docs/specs/`.** No issue tracker.
10. **Food data:** Open Food Facts, BLS 4.0 (German names), own foods, the Claude API with the user's own key.
11. **Body weight is entered by hand,** not read from Garmin.
12. **Releases:** release-please on `master`, a signed APK on the GitHub release, arm64 only.
13. **Debug builds install as `de.hugin.app.debug`,** so development never touches real data.
14. **The emulator is for looking, not for tests.** Agents start it to see a screen and catch a crash; nothing in `just check` or CI uses it.
15. **The look is Calm, light theme only.** One theme keeps every screen and chart colour checked once; `docs/design/` holds the tokens and screens.
16. **Barcodes are read on the phone with CameraX and zxing-cpp.** ML Kit needs Google Play Services.
