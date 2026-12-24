---
status: in-progress
---

# Plan calendar

See races, vacations and workouts of a month at a glance, and enter them by tapping the day.

## Behaviour

Calendar
- "All weeks" has a switch between List and Calendar and remembers the last choice.
- One month per page, weeks from Monday, opened at the current month. Swiping changes the month; months before and after the plan can be opened too. Away from the current month a button leads back.
- A day shows a small mark per workout, hard ones told apart by more than colour, and done and not done ones as on the week page. A race shows a trophy. "No running" is a bar across its days, also over a week or month change; a note is a mark of its own.
- Key weeks and lighter weeks are marked beside their row. A legend explains the marks.

A day
- Tapping a day selects it; turning the month selects today or the first. Below the calendar are its key dates and workouts, as on the week page; tapping one opens its sheet.
- "Add" offers a key date or a workout on that day, and "Open week" leads to the week page. Outside the plan's weeks only key dates can be added.

A key date over several days
- In its sheet the first and last day are picked in one calendar: tap the first, then the last. A tap before the first starts anew. One tap alone is a single day.

## Acceptance

- [x] The real plan shows all its races, vacations and camps on the right days, also across a month and year change and with two on one day.
- [x] A race and a vacation can be entered, changed and deleted from the calendar.
- [ ] Usable with TalkBack, which reads what is on a day, and at the largest font.
- [x] No plan, and a month without anything, show something sensible.

## Out of scope

- Dragging workouts to another day, the calendar of the phone, repeating dates.

## Design

- Derived from the month calendar of habits and check-ins (`MonthCalendar`) and the week page (017).
