---
status: done
---

# Habits core

Create habits, see which are due, and tick them off on Today or the Habits screen.

## Behaviour

Habit
- Has a name, an icon from a fixed set, a type and a schedule.
- Types: yes/no; counted (whole target and a unit, "10 pages"); timed (target in minutes).
- A changed type, target or schedule applies from today. Past days keep the rule they had.
- Archive hides a habit from today on, keeps its history and can be undone. Delete removes both after a confirmation.

Due
- Before the day it was created a habit is never due, but can be ticked under its first rule.
- Daily and chosen weekdays: due on those days.
- n times per week (Monday to Sunday): due each day until n days of that week are done. A past day without it is not due.
- Every n days: due n days after it was last done, or on the day it is created if never done. It stays due until done.

Ticking
- The circle completes the day: yes/no is done, counted and timed get the full target. Tapping it again brings back the amount or skip from before, also after a restart, unless the amount was changed since. Without one it clears the day, as for any other done circle.
- Counted habits have a plus in their row on Today and the Habits screen, where timed ones have play. It adds one, also above the target, but not on a future day or when Garmin fills the habit.
- Tapping the row opens the habit's sheet for that day: the circle, the amount (counted and timed), saved with every change, and an edit button. The keyboard opens only when the number is tapped. Below the target is partial, above it is allowed.
- The sheet keeps its day when a new one begins, at 4:00 (030).
- Any past day can be changed, never a future one.

Habits screen
- The strip shows a week, Monday to Sunday. Each day's ring is the share of its due or done habits that are done. Swiping shows earlier weeks, tapping a day shows its habits. The strip names the month, and the list its day unless that is today in the week shown.
- Due and done habits come first, then the others under "Not due". These can be ticked too. Within each they stand in your order.
- "Order" on the Habits tab lists all habits together, to be dragged by a handle, or moved up and down with TalkBack. Each move is saved at once. The order is the same everywhere: the Habits tab, Today, check-ins. A new habit comes last, a restored one where it was.
- A row shows the amount or schedule, or that the day is skipped, and a progress bar for counted, timed and weekly habits.
- "New habit" and edit open the same form. It is a full page with name and icon, then what fills the habit with type and target, then the schedule, and returns to the list. Archived habits are listed at the end of the screen; tapping one opens its form.

Today
- The habits card lists the habits due or done today, with circles and "2 of 4". Without habits it offers to create one.
- The bottom bar gets the Habits tab.

## Acceptance

- [x] Each type can be created with each schedule, ticked, partly done, cleared, edited, archived and deleted.
- [x] Today and the Habits screen always agree, also when a new day begins and after a restart.
- [x] Rust tests cover what is due for each schedule, late and backfilled "every n days", the week boundary, days before creation, and rule changes keeping past days.

## Out of scope

- Streaks, the seven dots and the calendar; the timer; completion from Garmin data (own specs). Reminders.

## Design

- `screens/habits` and the card in `screens/today`. Form, habit sheet (as the weight sheet), archived list and Order: derived.
