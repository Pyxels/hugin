# Architecture

## Layout

- `crates/store`: the SQLite connection, the migration runner, the rule for which day it is (`day::of`) and the tables modules publish to.
- `crates/garmin`, `crates/nutrition`, `crates/habits`, `crates/checkins`, `crates/training`: one crate per module with its tables, logic and, where needed, network client.
- `crates/coach`: the conversations with the coach, what goes with a question, its instructions (`instructions.txt`), the page about the user and the cards with proposed changes.
- `crates/health`: what Health says about values, nights and days, as pure functions without tables or a clock.
- `crates/backup`: export, import, undo and the reminder, for the whole database whatever modules it has.
- `crates/bridge`: the UniFFI bridge (`Hugin` object), the only crate Kotlin sees.
- `crates/bindgen`: generates the Kotlin bindings. Not part of the app.
- `android/`: the Compose app (`de.hugin.app`). Gradle runs `build-rust.sh`, which generates the bindings and cross-compiles the core.
- `nix/`: dev shell, Android toolchain versions, hooks, the crate boundary check.

## A call

Screen → `Core.read/write` (off the main thread) → generated bindings → `bridge` → module crate → SQLite. A write makes `Core.changes` emit and screens query again, and is noted in `Steps` for a feedback report, by the subject of the core that `Core.about` returned.

## Which day it is

A day begins at 4:00. `hugin_store::day::of` alone says so: the bridge asks it for calls that take the time, Kotlin through `dayAt` and `currentDay()`. Only Garmin's sync and the days of its key go by the calendar, so at night `daily_metric` and `activity` already hold the day after today.

## Files

`hugin.db`, beside it `transfer/` while an export or import runs, and `replaced/` with the data the last import replaced. An import overwrites the content of the open database in one SQLite transaction; the file itself is never swapped.

`feedback/` holds the feedback reports, a folder each with `report.json` and its picture. Kotlin reads and writes them: they are no data of the core, so no export or import touches them. A marked picture is only drawn for the zip.

## Across modules

Modules never call each other. `garmin` publishes its daily numbers (steps, sleep minutes, kcal) to a shared `daily_metric(day, key, value)` table in `store`; `habits`, `checkins`, `nutrition` and `coach` read from it. `training` publishes what this week's plan and a usual week burn. `hugin_store::metric` holds its keys and units, and its `MIGRATIONS` need an entry in `MODULES` too. `metric_complete` says for which days a key has all its values: only there does a missing one mean that there is none. A day the watch stopped uploading on can still be partial.

Health joins three modules: `health_history.rs` in `bridge` turns the signals and ranges of `checkins`, the nights of `garmin` and the load of `training` into the plain values of `health`. The ranges come with each value, so `health` knows no limit of its own.

`garmin` publishes its activities too, one row each in `activity` (`hugin_store::activity`, also in `MODULES`); `training` reads them. Here `metric_complete` has only days the watch uploaded to their end. What the user says about an activity stays in `training`, by Garmin's id, so a sync never touches it.

## Adapting the plan

`plan_workout` keeps the planned sizes, `plan_adapted` those that make up for missed workouts. Everything that uses the sizes, also outside the plan screens, takes the store from `Hugin::adapted`, which first works out this week anew, with what the check-ins said as plain values. Its `today` is always the real one. It changes the size only of workouts of days to come, so one keeps the size last shown once its day begins. No event has to start it, and what a read writes is never announced.

## Changing the plan

Every change, by hand (`training::Change`) or by the coach, goes through `training::preview::compared`: it compares the plan before and after with what filling and adapting then do, and notes the rows it touched. Tried in a transaction that is undone it is the preview. `plan_change` keeps those rows for the last 20 changes by hand, `coach_card` for the coach's; both are put back by `training::undo`, only while nothing of it was changed since, done or over.

A race is a row of `plan_date` alone; `plan::WORKOUTS` adds the workout of its first day, with the same id.

## Calories for training

`Hugin::adapted` also has `training` publish the planned burn of this week and `nutrition` work out what it changes, so everything that shows a target takes the store from it too. The body weight a burn needs is that of the target, passed as a plain value. `training_day` keeps the change of each day: today and later days are worked out anew, past ones stay. Whether they follow at all is a setting of `nutrition`.

## Settings

What an export carries, the reminders, the sync interval, the Claude models, the page about the user and how the plan shows all its weeks, is in the `setting` table of `store`; a module owns its keys. What belongs to this phone is in Android preferences. `Garmin` and `CheckInReminders` read the settings again after every write, so an import sets the job and the alarms anew.

## Garmin

Kotlin keeps the key and the token, encrypted by the Android Keystore, and passes both to each call; the core stores neither, because an export holds the whole database. The store is not locked during a request.

`Garmin` in the app runs a sync step by step through `Core.writeOverNetwork`, which holds up no other write. `GarminJob`, a persisted job of Android's `JobScheduler`, starts it in the background. After an import or undo the bridge puts back what Garmin last said about this phone's key.

## Habit timer

The core stores instants, so nothing runs while a timer does. `HabitTimer` in the app gives it a notification that counts by itself and an exact alarm at the target, again after every write, when the app opens, when the clock is set, after a restart and after an update. The alarm and the notification's buttons reach the core through `TimerReceiver`, also when the app is closed.

## Check-in reminders

`CheckInReminders` in the app keeps what the core knows of the phone's alarm clock, and sets one exact alarm for each reminder. The core names the next ones. It is asked again after every write, when the app opens, and by `ReminderReceiver` when the alarm clock, the time or the time zone changes, after a restart and after an update.

## Open Food Facts

A request carries the app name and version and either a barcode or the search text, nothing else.
The store is not locked meanwhile, and a found product is kept in `product`, the user's correction beside it.

`ProductFinder` in the app asks, once for each code the camera reads and only when a search is tapped. The camera's pictures are read on the phone and never kept.

## Claude

Kotlin keeps the key, encrypted, and passes it to each call. It also scales the photo and strips its metadata; the core takes the JPEG and stores neither.
A request carries the photo or text and Hugin's question, or what the coach sends, nothing else. The answer is untrusted: Rust checks and calculates every value. The store is not locked meanwhile.

`Claude` in the app keeps the key, and every request goes through its `ask`. Each says what the user agreed to send, and the core refuses any other. `ClaudeJob`, an expedited job of `JobScheduler`, runs beside each one and sends nothing: without it Android ends the connection seconds after the app is left. `LabelReader` sends the photo of the open form, `MealReader` the photo and text of the meal being described and puts the list on the plate. Both hold the photo in memory only.

The client is in `nutrition`. `coach` depends on no other module: `bridge` turns what they return into its facts (`coach_facts.rs`) and passes it functions that send a request and look up a period.

A conversation is stored exactly as it was sent and answered, and only grows, with the instructions, tools and schema it began with: Claude rejects its own thinking after any other history. New instructions are for new conversations. A question is stored first, then `answer_coach_question` puts the data together, asks without locking the store and stores the whole answer. All that the user sees of it comes in one structured message; a proposal that does not fit is sent back once. Cancelling holds from the start, also while the data is put together: then nothing is sent. A request that is already running ends by itself and is paid, only its answer is dropped. `Coach` in the app knows only which questions are under way, for the chat to be left meanwhile.

A card holds Claude's changes as it worded them. `training::propose` and `nutrition::aim` read, check and make them with the functions that the user's own changes go through; `coach_cards.rs` in `bridge` picks the module. They are tried in a transaction that is undone, for the answer and each time the card is shown, so it always says what would change now. `basis` is what it changes as it was: once that differs, the card is outdated. Accepting makes the changes only if they still are what the user saw, and stores the rows before and after as `undo`; taking back needs them unchanged since. `Store::transaction` nests, so functions that have one of their own can be tried and combined.

## A new module

A new crate with its `MIGRATIONS`, added to `MODULES` in `bridge`, and its line in `holdings` there, which an import shows in `BackupSheets.kt`. That line and each new `BridgeError` need their text in the app, `BackupSheets.kt` and `Errors.kt`. Nothing else changes.

## Release

A push to `master` updates release-please's release PR. Merging it tags the version (`version.txt`) and the workflow attaches the signed arm64 APK to the GitHub release.
