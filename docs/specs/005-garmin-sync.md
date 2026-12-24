---
status: done
---

# Garmin sync

Enter a Garmin API key once, and Hugin keeps all sleep, daily, HRV and activity data on the phone up to date.

## Behaviour

Key
- Settings opens from a button in the Today header and has a Garmin group with its own screen: key, until when it is valid, last sync, remove key. Without a key three steps lead to one, with a link to the page of the keys on the Garmin website. The date has to be chosen on entry, or set by 30, 90, 180 days or 1 year from today, and can be changed later.
- Saving a key checks it against Garmin at once. It is stored encrypted and never shown again.
- From 7 days before expiry, and when Garmin rejects the key, Today and Health show a hint that opens the Garmin settings.
- Removing the key keeps the imported data.

Import
- Daily summaries, sleep, HRV and activities. Each Garmin record is stored complete, one per day or activity, next to the values Hugin uses. Every field may be missing.
- The first import goes back through everything, newest first, continues where it stopped, and ends after two years in a row without data. Its progress shows in the Garmin settings until it is done.
- Sleep belongs to the day Garmin gives it, the day of waking up.
- Published to `daily_metric`: steps, sleep, resting heart rate, HRV, stress, Body Battery, active and total calories, intensity minutes, floors, workouts.

Sync
- In the background with any network, every 3 hours; Settings offers 1, 3, 6 and 12 hours and off. Also on opening the app when the last sync is over an hour old, on return from Garmin Connect opened in Hugin (006), and by button, whatever the setting. Only one runs at a time.
- Each sync fetches the last 14 days again, after a longer break everything since the last sync, and overwrites them. An activity missing from a completely fetched window was deleted in Garmin and is deleted in Hugin.
- Hugin goes easy on Garmin: one request at a time with a pause between them, the largest range each call allows, one token reused until it expires, and no automatic retry before the next sync.
- Failures keep the old data. The texts differ for: offline, key rejected, Garmin not answering (this includes its empty 500 behind a VPN, which never counts as a bad key), and too many requests, after which syncing waits. A rejected key is only tried again by button. When Garmin does not answer for one kind of data, the others are still synced and imported.

## Acceptance

- [x] With a real key, the last weeks appear first and the older years follow, also after closing the app midway.
- [x] A normal sync takes at most five requests, a year of history about twenty.
- [x] Syncing twice changes nothing; the key, the token and health data appear in no log.
- [x] Rust tests cover parsing with missing fields, resuming the import, deletion by absence, incomplete pages and the error cases, with made-up records only.

## Out of scope

- The Health screen (006), habits from Garmin data, FIT files, maps.

## Design

- Settings and hints: derived. API details: `docs/garmin-api.md`.
