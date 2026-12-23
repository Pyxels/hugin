---
status: in-progress
---

# Habit streaks and history

See how consistent a habit is: its streak, its last seven days and a calendar to look back and correct.

## Behaviour

Skip
- Any day up to today can be skipped in the habit's sheet. It then counts as not due. Skipping clears the day's amount, ticking clears the skip.
- A skip covers only that day: "every n days" is due again the next day.

Streak
- A miss is a past day on which the habit was due and not done. Partly done is a miss. Today is never a miss.
- Daily, weekdays and every n days: the streak is the number of done days since the last miss. For every n days each overdue day is a miss.
- Before the day a habit was created, an unticked day its first schedule asks for ends the streak, but is not shown as a miss.
- n times per week: the streak is the number of weeks in a row with n done days. A week counts once it reaches n, also when n is raised later. A week that falls short does not break the streak if it is the current one, has a skipped day or is the week the habit was created in.
- Changing the target or schedule keeps the streak. Changing to or from "n times per week" starts it again.
- Archived time breaks no streak.
- Streaks are calculated from the history on every read, never stored, so correcting a past day corrects them.

Rows (Habits screen and Today)
- Seven dots, today last: filled for done, ring for missed or still open today, `track` for not due or skipped.
- Next to them the streak ("12 days", "4 weeks"). A partly done amount shows its share instead ("78 %"), a weekly habit its week ("2 of 3") until it reaches n.
- Dots and streak stay those of today when an earlier day is viewed.

Habit sheet
- It opens with the day's amount and Skip. Dragged up it shows the current streak, best streak and a month calendar, Monday first, swiped to earlier months.
- The calendar marks done, partly done, missed, skipped and not due by shape, not only colour, with a legend. Tapping a day selects it for the amount and Skip above.

## Acceptance

- [ ] Skipping, ticking or clearing any past day updates the streaks, dots and calendar at once.
- [ ] Rust tests cover the current and best streak for each schedule, skips, late "every n days", short weeks, days before creation and rule changes.

## Out of scope

- Statistics beyond the streaks, pausing for a period, reminders.

## Design

- Dots and streak: `screens/habits`, `screens/today`. Calendar: derived.
