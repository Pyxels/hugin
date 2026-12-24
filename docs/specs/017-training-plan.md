---
status: in-progress
---

# Training plan

Keep the whole training plan in Hugin: weeks with targets, the workouts of each day, and the dates everything leads to.

## Behaviour

Plan
- One plan, made of weeks from Monday to Sunday. Weeks can be added at the end and removed, with their workouts; one removed in between can be put back.
- A week has hours on foot, climbing in metres, its longest day in km, a phase name and a note; each may be missing. It can be marked as a key week and as a lighter week.
- A workout has a day, a type (run, hike, touring, bike, strength, race, rest, other), easy or hard, and optionally a time, distance, climbing and a note. A day can have several.
- A key date has a name, a first and last day, a note and one of three kinds: race, no running, or only a note.
- Runs, hikes and races on foot count towards the hours. Climbing also counts touring. The type race is one on foot; another has its sport as type and a key date.
- Past days can be edited too.

Health
- A card above the activities shows today's workouts, or the next one after a rest day, and the days to the next race. It opens the plan. Without a plan it offers to create or import one.

Plan screen
- Opens on this week: the targets, each with the sum of the workouts, then the seven days with their workouts and key dates. Swiping changes the week.
- A second page lists all weeks with a bar for the hours, marks for key and lighter weeks, and the key dates between them. It opens at this week; tapping a week shows it.
- Tapping a workout, a target or a date opens a sheet to change it. A workout moves to another day there.

Import
- Settings, "Your data", imports a plan from a JSON file. It says how many weeks, workouts and dates the file has and asks before it replaces the plan. A faulty file changes nothing and names what is wrong.
- The format is described in `docs/plan-format.md`. The plan is part of the normal export.

## Acceptance

- [ ] The real plan is imported and shows all its weeks, targets, notes and dates.
- [ ] Weeks, workouts and dates can be added, changed, moved and deleted, also across a year change.
- [ ] No plan, a week without workouts, and the time before and after the plan show something sensible.
- [ ] Rust tests cover the sums of a week, reading the file with its errors, and which workout and race the card shows.

## Out of scope

- Filling weeks (018). Comparing with what was done, readiness, the calorie suggestion and the coach: later specs. Several plans, sending workouts to the watch, reminders.

## Design

- Derived: card and lists as in `screens/health`, the week as in `screens/habits`, sheets as the weight sheet.
