---
status: done
---

# Export and import

Save everything in Hugin to one file, and bring it back on a new or reset phone.

## Behaviour

Settings opens from a button in the Today header and has a "Your data" group with its own screen for export, import and the date of the last export.

Export
- Writes one consistent copy of the whole database to a place chosen in Android's file picker, named `hugin-YYYY-MM-DD`.
- A password is optional, typed twice. With one the file is encrypted in the `age` format, without one it is a plain SQLite file. Both can be opened on a computer with common tools.
- The settings go with it: the check-in reminders, how often Garmin syncs and the Claude model.
- API keys are never in the file. The export says so, and that a forgotten password cannot be recovered.
- An existing file can be chosen and is overwritten. An export that fails before it writes leaves that file as it was; one that fails while writing, or does not read back the same, deletes it and says so.
- The file is read back and checked before the export counts as done.

Import
- Picks a file, asks for the password if it has one, checks it, then shows its date and what it holds (days of weight, habits, food entries, foods on the plate, Garmin data) beside what the app holds now.
- After a confirmation it replaces everything. The settings of the file apply at once; without any, those of the app stay. If reminders are then on without the permission for notifications, it asks for it, also after an undo. A file from an older version is upgraded; one from a newer version is refused with a hint to update Hugin.
- The data from before is kept on the phone for 30 days, and "Undo import" brings it back with its settings.
- An import that fails at any point changes nothing.
- Keys stored in the app stay.

Reminder
- Today shows a hint below its other cards when the last export, or the first entry if there was none, is over 30 days old. It and its "Export" open "Your data", and it can be put off for a week.

## Acceptance

- [x] Export, reinstall, import: everything is as before, with and without a password.
- [x] A wrong password, a damaged file, a foreign file and a full disk each give a clear text and leave the data alone.
- [x] Rust tests cover the round trip, upgrading an older file, refusing a newer or damaged one, undo, and when the reminder shows.

## Out of scope

- Automatic exports, merging, CSV, moving between debug and release builds by other means.

## Design

- Settings and hint: derived.
