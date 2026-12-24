---
status: ready
---

# Changing the plan

One race is one thing, one usual week fills the season, and every change is a tap with an Undo. All of it is fixed calculation. It replaces the rules of 017, 018 and 020 that differ.

## Behaviour

Dates
- A race has a name, first and last day, sport, note and an optional distance, climbing and time. It is entered once and counts as the workout of its first day. Without a time the hours of the week are "up to".
- Time off has a name, days and a note, and clears runs and hikes. A note is only shown.
- What exists is joined once, also on import: a race date and the race workout of its first day become one race. A race workout without a date becomes a race named "Race".

Usual week
- The plan has one usual week. It fills all weeks to come that have a goal; a week can use another usual week, or none.
- The usual week used by most weeks becomes it at first.

Own entries
- Nothing asks any more: what was entered, changed, moved or imported by the user always stays, and the rest is fitted around it. On a day with an own run, hike or race nothing else on foot is filled in, and never a second workout of the same type.
- "Replace my changes" in a week fills it anew, after a confirmation.

Changing a week
- "Less time" scales hours, climbing and longest day alike to the chosen hours, in steps of 30 min, and proposes three quarters. "Easy week" proposes 60 % and "Big week" 115 % of the last week that was neither, or of the own goal, and marks the week. With the load too high, "Make this week easier" proposes 80 %.
- What is done already counts. The exact goals, the phase and the note can be edited too.

Changing a workout, today or later
- Easier: a hard one becomes easy with the same size; an easy one gets a third shorter, rounded to 5 min. Not for races.
- Move: to another day left in this week or to next Monday, with one line: "Fits", or what speaks against it, such as a hard day next to it, a long day or time off. It never blocks.
- Skip: it stays visible as skipped and is never caught up. "I did it" marks a missed one, or one without a watch, as done.

Before and after
- A change of more than one day can be tried first: the days before and after, how many change, and the sums.
- Every change is one step with one Undo, however many days it touched, until something it touched is changed again. The Undo of moved time stops catching up until Sunday.

Status
- One per week, the first that applies: pain or a red or amber signal; load above 1.5; waiting for the watch; missed or short of the goal; on track. Each has one sentence, one reason and at most one action.

## Acceptance

- [ ] An imported plan with races twice shows each once, with its size, and exports it.
- [ ] A usual week, a goal and a date change exactly the days shown before, never own entries, past days or today.
- [ ] Easier, move, skip, "I did it", less time, easy and big week each work and are undone in one step, also after a restart.
- [ ] Rust tests cover joining races, own entries, scaling, moving with its warnings, undo, and the order of the statuses.

## Out of scope

- Dragging workouts, several plans, changing past weeks other than by editing.

## Design

- No screens of its own: 028. The coach (023) proposes through the same changes.
