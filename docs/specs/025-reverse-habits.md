---
status: done
---

# Reverse habits

Habits to avoid: mark them when they happened, and keep enough days free or stay under a limit each week.

## Behaviour

Habit
- "Avoid" is a type of its own in the habit form. It has one of two weekly goals: at least 1 to 7 free days, or at most N times (0 or more). It has no schedule, and Garmin does not fill it.
- A changed goal applies from this week on. Past weeks keep the goal they had. Changing between avoid and another type is not possible; archive and delete are as for all habits.

Marking
- With free days, a tap marks the day and another takes it back. With times, each tap adds one, and the sheet corrects the number.
- Any day up to today can be marked, also in the calendar. A day before the habit was created lists it only when marked. A day without a mark is free. Days before the habit was created and skipped days count neither way.

Week
- Monday to Sunday. The row says what is left: "3 free days, 1 more can go" or "2 of at most 3". Once the goal can no longer be reached it says so plainly: "2 of 5 free days possible". No red, no warnings.
- The week in which the habit was created or that has skipped days never counts as missed.

Streak
- The number of weeks in a row that reached the goal. The current one counts once it is over. The row also shows the days since it last happened.

Where
- Today and the Habits screen list them in a group "Avoid · mark it when it happens" below the others, in the user's order. They never count in "2 of 4", in the ring of a day or as open, nor under "Due today".
- Seven dots and the calendar mark the days on which it happened with a mark of its own, not told by colour alone; free days stay calm. The legend explains it.
- Evening check-in: one step "Did any of these happen today?" lists them with what is marked already; taps mark, "None" or "Next" goes on. Skipping the step leaves the day free. Without such habits the step is left out.

## Acceptance

- [x] Both goals can be created, marked, corrected on a past day, skipped, archived and deleted, and are in the export.
- [x] Today, the Habits screen, the calendar and the evening check-in always agree.
- [x] Rust tests cover both goals at their limit, what is left in the week, the first week, skipped days, a changed goal, the streak and the days since.

## Out of scope

- Limits per day or month, amounts such as drinks or grams, linking with the check-in tags, reminders.

## Design

- Derived from the habit rows, sheet and calendar (002, 003) and the steps of the check-in (015).
