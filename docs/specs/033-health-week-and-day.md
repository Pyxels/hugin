---
status: in-progress
---

# Health: the week and one day

See whether you recover as fast as you train, and read a past day as one story.

## Behaviour

Training and recovery
- A week: training, signal and recovery of each day in one column, and the last four weeks up to today as rows, whichever week is shown. Arrows or swiping change the week, a row opens its week, a column its day.
- The signal is Good, Easy or Tired, with its colour. A day without a check-in has none, one without the watch a cross.
- It ends with the coach, hidden without a Claude key.
- Load on Health and the link at its end open it.

A day
- One page tells it in order: night, morning check-in with signal and values, workout, evening check-in, the morning after. Night and workout open their pages (032). Arrows or swiping change the day; today shows what there is so far. Missed workouts stay in Training.
- It is reached from a column of the week, a day in Past check-ins and a time outside.
- Without a morning check-in it shows the values and no signal.
- The pencil opens the steps of the check-in with the answers marked, "Delete" beside "Next" on the first, with its confirmation. Without a check-in it says "Add".
- Past check-ins keeps the month and Mood (029). The cards below the month go.

## Acceptance

- [x] Screens 20 to 24 and 51 are there with made-up data, also at 360 dp and a font of 200 %.
- [x] Every past check-in can still be added, changed and deleted.
- [x] A day shows the signal and the ranges it had then, also after later data.
- [x] Rust tests cover past signals and ranges, and a week with gaps.

## Out of scope

- Changing the plan from here, which stays in Training.

## Design

- `screens/health/` 20 to 24, 51.
