# Garmin Connect Personal API

What the import relies on, as of December 2026. Official: [FAQ](https://developer.garmin.com/gc-developer-program/personal/personal-faq/), [Swagger](https://developer.garmin.com/gc-developer-program/personal/swagger-docs/), [Python client](https://github.com/garmin/connect-personal-api-python). Points marked * come from other users, not from Garmin.

**Development and tests use made-up records (`tools/fake-garmin.py`), never the API.** Rate limits are unpublished. Never commit or log a real response, the key or the token (it holds account ids).

## Access

- Host `https://personal.connectapi.garmin.com`.
- `POST /personalapitoken-service/personal-api/personal-api-key/token` with `Authorization: ApiKey <key>` and `Accept: */*`* returns the bare JWT, valid 24 h or until the key expires. No refresh token.
- Data calls: `GET` with `Authorization: Bearer <jwt>`.
- 401: key or token invalid. 400: bad range or parameter. Empty 500 from the token endpoint: VPN or datacenter address*. 429: undocumented.
- The key's expiry date cannot be queried.

## Data

| Data | Path | Range |
| --- | --- | --- |
| Daily | `/usersummary-service/v2/dailysummaries?startDate=&endDate=` | 1 year, but an answer above about 1 MiB fails with an empty 500 |
| Sleep | `/sleep-service/sleep/dailySleepSummariesByDate?startDate=&endDate=` | 31 days |
| HRV | `/hrv-service/hrv/daily/{from}/{to}` | 1 year* |
| Activities | `/activitylist-service/activities/search/activities?startDate=&endDate=&start=&limit=` | paged |

- Ranges include both ends. Days without data are left out; HRV answers 204 without a body.
- Activities: each page starts with the last activity of the page before; if it does not, the list has shifted and is fetched from the start again. A page with fewer than 20 is taken for the last (`limit` is 100, the real cap is unknown). Before something is deleted, one more page has to bring nothing new.
- Daily (`data[]`): `calendarDate`, `movement.steps.value` and `.goal` (changes daily), `movement.floorsAscended.value`, `heartRate.restingValue` (falls back to the day's minimum), `stress.avgLevel` (negative: not measurable*), `bodyBattery.latestValue`, `.minValue`, `.maxValue`, `calories.burnedActive` and `.burnedTotal`, `intensityMinutes.moderate`, `.vigorous` and `.goal` (looks weekly). Oldest day first; a day ends at the last watch sync (`wellnessChronology.endTimestampLocal`, such as `2026-12-23T08:39:00.0`), a full one at 00:00 of the next.
- Sleep: `calendarDate` (the day of waking up), `sleepTimeSeconds` (without naps), `napTimeSeconds`, `deepSleepSeconds`, `lightSleepSeconds`, `remSleepSeconds`, `awakeSleepSeconds`, `sleepStartTimestampGMT` and `Local`, `sleepEndTimestampGMT` and `Local`, `sleepScores.overall.value`, `sleepNeed.actual` (minutes). Times are epoch milliseconds, the local ones wall-clock time written as UTC; the specification says date strings.
- HRV (`hrvSummaries[]`): `calendarDate`, `lastNightAvg`, `weeklyAvg`, `status`, `baseline.balancedLow` and `.balancedUpper`*.
- Activities: `activityId`, `activityName`, `activityType.typeKey`, `startTimeLocal`, `startTimeGMT`, `duration` (s), `distance` (m), `movingDuration` (s), `elevationGain` (m), `activityTrainingLoad`, `hrTimeInZone_1` to `hrTimeInZone_5` (s), `averageHR`, `maxHR`, `calories` (seems to include the resting part in `bmrCalories`, so never add it to the daily active ones).
- Whether every one of these comes with a treadmill, a manual or an old activity is not known. Each may be missing.
- There is no updated-since filter, and past days change: fetch recent days again. A deleted activity shows only by its absence.
