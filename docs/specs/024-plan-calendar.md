---
status: in-progress
---

# Plan calendar

See races, vacations and workouts of a month at a glance, and enter them by tapping the day.

## Behaviour

Calendar
- Season (028) has a switch between Weeks and Months and remembers the last choice.
- One month per page, weeks from Monday, opened at the current month. Swiping changes the month; months before and after the plan can be opened too. Away from the current month a button leads back.
- A day shows its workouts as a small column, a race as a flag on black, time off as a ground with its name across its days.
- Tapping a day shows it below; tapping what is on it opens that. "+" adds on the chosen day.

A date over several days
- In its form the first and last day are picked in one calendar: tap the first, then the last. A tap before the first starts anew. One tap alone is a single day.

## Acceptance

- [x] The real plan shows all its races, vacations and camps on the right days, also across a month and year change and with two on one day.
- [x] A race and a vacation can be entered, changed and deleted from the calendar.
- [ ] Usable with TalkBack, which reads what is on a day, and at the largest font.
- [x] No plan, and a month without anything, show something sensible.

## Out of scope

- Dragging workouts to another day, the calendar of the phone, repeating dates.

## Design

- `screens/training/season-months`.
