# Rust core

- A module crate (all but `store`, `bridge` and `bindgen`) depends on no workspace crate but `hugin-store`, never on another module; `just check` fails otherwise. Only `bridge` knows every module.
- A module owns its tables, if it has any: its SQL lives in its crate and schema changes are new entries in its `MIGRATIONS`. A step that is on `master` is never edited. Steps of other modules write to the store's shared tables, so those only gain nullable or defaulted columns. `tools/seed-year.sql` names its columns, so a new one does not break it. Code that may run inside another change uses `store.transaction()`, not `unchecked_transaction()`.
- Calculations are pure functions: the clock, random ids and I/O are parameters, never read inside.
- Network clients live in the module crates and are blocking. No async runtime, so the Claude API is called over `ureq`, not its SDK.
- A new fact for the coach also goes into `claude_sends_*` in `strings.xml`, the list the user agrees to.
- `bridge` holds no logic: it maps module results to records shaped for one screen or action. Take the store lock once per statement: guards in a struct literal live to its end, and a second one hangs.
- `jiff` has no time zone database here: zones in tests are `TimeZone::posix`.
- Errors are `thiserror` enums. No `unwrap` outside tests. Tests live in `src`; in a `tests/` folder clippy rejects `unwrap` in helpers.
- Rows the user authors carry a UUIDv7 `id`, `updated_at` and `deleted_at` (soft delete). Passing state (a running timer) needs neither. Days are `YYYY-MM-DD` local dates, instants are UTC milliseconds.
- `cargo clippy --workspace --all-targets -- -D warnings` shows while working what would fail in `just check`, also in tests.
