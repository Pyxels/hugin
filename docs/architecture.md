# Architecture

## Layout

- `crates/store`: the SQLite connection and the migration runner every module shares.
- `crates/garmin`, `crates/nutrition`, `crates/habits`: one crate per module with its tables, logic and network client.
- `crates/bridge`: the UniFFI bridge (`Hugin` object), the only crate Kotlin sees.
- `crates/bindgen`: generates the Kotlin bindings. Not part of the app.
- `android/`: the Compose app (`de.hugin.app`). Gradle runs `build-rust.sh`, which generates the bindings and cross-compiles the core.
- `nix/`: dev shell, Android toolchain versions, hooks, the crate boundary check.

## A call

Screen → `Core.read/write` (off the main thread) → generated bindings → `bridge` → module crate → SQLite. A write makes `Core.changes` emit and screens query again.

## Across modules

Modules never call each other. A module publishes its daily numbers (steps, sleep hours, kcal, weight) to a shared `daily_metric(day, key, value)` table in `store`; habits and later insights read from it. The table is built with the first feature that needs it.

## A new module

A new crate with its `MIGRATIONS`, added to `MODULES` in `bridge`. Nothing else changes.

## Release

A push to `master` updates release-please's release PR. Merging it tags the version (`version.txt`) and the workflow attaches the signed arm64 APK to the GitHub release.
