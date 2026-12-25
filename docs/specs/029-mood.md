---
status: done
---

# Mood

See how the mood from the check-ins moves over time, and what goes with good and bad days.

## Behaviour

Line
- Below the month of Past check-ins and its chosen day stands "Mood", over 4 weeks, 3 months or a year. It shows morning and evening as two lines with a legend, told apart by more than colour, and the average of each.
- 4 weeks show each day, the longer ones the average of a week. A gap stays a gap. A week is Monday to Sunday, and the averages are of all answers. The scale is always 1 to 5, with the faces at its ends.
- A tap on a point names the day or week and its values; from a day it leads to that check-in, up in the month.

What goes with it
- Below stand comparisons over the last 90 days as two averages with their number of days: "After 7 h of sleep or more 4.1 (32 days), after less 3.2 (15)".
- Each compares the first answer that follows: sleep of 7 h or more and an amber or red signal with that morning; a workout, and a habit done or an avoided one that happened, with that evening; a tag with the next morning.
- One is shown only with 7 days or more on each side and a difference of 0.4 or more, the largest first, 6 at most. A day without the data for one is left out of it, not counted as "without": a workout needs the watch's upload of that day, a tag a finished evening, and one of the user's own only counts from its first evening on. Workouts are those of the watch.
- A habit counts only on days on which it was due, one due n times a week until it had them. Hidden and deleted tags, and archived habits, are left out.
- One sentence says that this shows what goes together, not what causes it. Without a comparison yet it says that a few weeks of check-ins are needed.

Effect
- All of it is fixed calculation. The mood changes no signal, no training and no target.

## Acceptance

- [x] The line and its averages agree with the month, for all three spans, with gaps and with a single answer.
- [x] No check-ins, only mornings, and no Garmin data each show something sensible.
- [x] Rust tests cover which answer a comparison uses, missing data, both limits, the order and the end of a year.

## Out of scope

- Advice, tests of significance, the coach (it gets the ratings already, 022), a card on Today.

## Design

- Derived from the charts of weight and of the habits, and Past check-ins (015).
