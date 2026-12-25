---
status: in-progress
---

# The day ends at 4:00

Until 4:00 the whole app still shows and fills the day before, so a late evening counts for the day it belongs to.

## Behaviour

- "Today" is the day before until 4:00, the same on every screen, card, sheet, reminder and in the coach. One rule in `store` decides it; nothing derives a day from the clock by itself.
- Whatever is added without choosing a day goes to it: habits, food, weight, check-ins, training. A day chosen by hand stays, and none later than today can be chosen.
- Weeks and seasons follow: Monday begins at 4:00.
- A screen that is open at 4:00 moves on to the new day. An open sheet keeps the day it was opened for, and for food the meal, also where it does not show them.
- The Yesterday and Today switch for food goes. Between midnight and 4:00 food is offered for dinner.
- What Claude costs counts for the month of that day.
- Garmin's values, nights and activities keep the day Garmin gives them, with its midnight.
- Times shown and stored stay the real ones, and so do things that last or wait: a running timer, a pause of the sync, the time of a reminder.
- The key for Garmin expires by the calendar.
- Days that are stored already do not change.

## Acceptance

- [ ] At 23:59, 0:00, 3:59 and 4:00 all tabs, sheets and the coach name the same day.
- [ ] A habit, food, a weight and a missed workout done at 1:00 count for the day before, also from Sunday to Monday and at the end of a year.
- [ ] Rust tests cover the limits, both changes of the clock and the first day of a week.

## Out of scope

- Another hour than 4:00, a setting for it.

## Design

- No new screens. 002, 008, 015 and 034 are updated with it.
