# Garmin Connect Personal API

What the import relies on, as of December 2026. Official: [FAQ](https://developer.garmin.com/gc-developer-program/personal/personal-faq/), [Swagger](https://developer.garmin.com/gc-developer-program/personal/swagger-docs/), [Python client](https://github.com/garmin/connect-personal-api-python). Points marked * come from other users, not from Garmin.

**Development and tests use made-up records, never the API.** Rate limits are unpublished. Never commit or log a real response, the key or the token (it holds account ids).

## Access

- Host `https://personal.connectapi.garmin.com`.
- `POST /personalapitoken-service/personal-api/personal-api-key/token` with `Authorization: ApiKey <key>` and `Accept: */*`* returns the bare JWT, valid 24 h or until the key expires. No refresh token.
- Data calls: `GET` with `Authorization: Bearer <jwt>`.
- 401: key or token invalid. 400: bad range or parameter. Empty 500 from the token endpoint: VPN or datacenter address*. 429: undocumented.
- The key's expiry date cannot be queried.

## Data

| Data | Path | Range |
| --- | --- | --- |
| Daily | `/usersummary-service/v2/dailysummaries?startDate=&endDate=` | 1 year |
| Sleep | `/sleep-service/sleep/dailySleepSummariesByDate?startDate=&endDate=` | 31 days |
| HRV | `/hrv-service/hrv/daily/{from}/{to}` | 1 year* |
| Activities | `/activitylist-service/activities/search/activities?startDate=&endDate=&start=&limit=` | paged |

- Ranges include both ends. Days without data are left out; HRV answers 204 without a body.
- Activities: advance `start` by the number received, stop at an empty page.
- Daily (`data[]`): `calendarDate`, `movement.steps.value` and `.goal`, `movement.floorsAscended.value`, `heartRate.restingValue` (falls back to the day's minimum), `stress.avgLevel` (negative: not measurable*), `bodyBattery.latestValue`, `.minValue`, `.maxValue`, `calories.burnedActive` and `.burnedTotal`, `intensityMinutes.moderate`, `.vigorous` and `.goal`.
- Sleep: `calendarDate` (the day of waking up*), `sleepTimeSeconds` (without naps), `napTimeSeconds`, `deepSleepSeconds`, `lightSleepSeconds`, `remSleepSeconds`, `awakeSleepSeconds`, `sleepStartTimestampGMT` and `Local`, `sleepEndTimestampGMT` and `Local`, `sleepScores.overall.value`, `sleepNeed.actual` (unit to be confirmed). Times are epoch milliseconds*, the local ones wall-clock time written as UTC; the specification says date strings, so accept both.
- HRV (`hrvSummaries[]`): `calendarDate`, `lastNightAvg`, `weeklyAvg`, `status`.
- Activities: `activityId`, `activityName`, `activityType.typeKey`, `startTimeLocal`, `startTimeGMT`, `duration` (s), `distance` (m), `averageHR`, `maxHR`, `calories` (may include resting calories, so never add them to the daily active ones).
- There is no updated-since filter, and past days change: fetch recent days again. A deleted activity shows only by its absence.
