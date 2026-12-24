# Plan file

A JSON file with the whole training plan. Importing it replaces the plan, past weeks included. Typical weeks stay, and the usual one fills the days to come of the weeks with a target, around what the file has. A workout linked, unlinked or marked as done stays so if the file has one of its type at the same place on its day.

```json
{
  "weeks": [
    {"monday": "2026-12-28", "hours": 5.5, "climb_m": 400, "longest_km": 16, "phase": "Base", "note": "Keep it easy", "key": false, "lighter": false}
  ],
  "workouts": [
    {"day": "2027-01-02", "type": "run", "effort": "hard", "minutes": 50, "km": 8.5, "climb_m": 120, "note": "6 x 4 min uphill"}
  ],
  "dates": [
    {"name": "Lake Trail", "kind": "race", "first_day": "2027-05-08", "last_day": "2027-05-08", "note": "Start at 9:00"}
  ]
}
```

- Only `monday`, `day`, `type`, `name`, `kind` and `first_day` are required, and at least one week. Leave out what is not planned, or use `null`; 0 is a target of nothing.
- Days are `YYYY-MM-DD`. A `monday` is a Monday and appears once. A workout lies in one of the weeks, a key date may lie anywhere. `last_day` is `first_day` if left out.
- `hours` (up to 100) are on foot, `longest_km` (500) is the distance on foot of the longest day. `minutes` go up to 2880, `km` to 500, `climb_m` to 50000.
- `type`: `run`, `hike`, `touring`, `bike`, `strength`, `race`, `rest`, `other`. A `race` is a run and gives the race of its day in `dates` its size and note; without one there it becomes a race named "Race". For another sport give the workout that type: on the first day of a race it is joined with it all the same.
- A `rest` has only a `note`: with an effort, time, distance or climbing it is a fault.
- `effort`: `easy` (if left out) or `hard`.
- `kind`: `race`, `no_running`, `note`.
- A field or list with another name, or one given twice, is a fault.
- A fault is named by its list, its number in it from 1, and the field: "workouts 4, day".
