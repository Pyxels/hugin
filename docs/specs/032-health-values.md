---
status: in-progress
---

# Health: values, nights and activities

Open a value to see how it moved over weeks and a year, a night to see its stages, an activity to see what it did.

## Behaviour

Value
- Sleep, score, HRV, resting heart rate, Body Battery and load have a page over 4 weeks, 3 months or a year. The band follows the range of each day. Over a year the line and the band are averages per week, beside the average of the year before if there is one.
- Below stand the times outside, with the tags, load and short nights of those days, the tags from the evening before on. A tap opens its first day (033).
- "The morning after" is the average of the next morning by the hardest workout of the day before: rest, easy, hard, long. A kind needs 7 mornings in the last 3 months, and the number stands beside it.

Night
- Stages, bedtime and wake time against the middle 80 % of the last 28 nights, from 14 on. They are never a flag.
- Sleep in the line of Health opens the last night, sleep needed the page of sleep.

Activity
- Its size, effort and zones, and whether it counted in the plan. "Done, as planned" opens the workout in Training, where the match can be changed.
- Activities lists all, as before.

## Acceptance

- [ ] Screens 30 to 41 and 52 are there with made-up data, also at 360 dp and a font of 200 %.
- [ ] A value, its band and its times outside agree with Health (031) for the same day.
- [ ] A gap stays a gap, and few data, no heart rate and no plan each show something sensible.
- [x] Rust tests cover averages per week and of the year before, times outside, the morning after and the middle 80 %.

## Out of scope

- Maps, laps, comparing single activities.

## Design

- `screens/health/` 30 to 41, 52.
