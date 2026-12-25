---
status: done
---

# Changing the plan

One race is one thing, one usual week fills the season, and every change is a tap with an Undo. All of it is fixed calculation. It replaces the rules of 017, 018 and 020 that differ.

## Behaviour

Dates
- A race has a name, first and last day, sport, note and an optional distance, climbing and time. It is entered once and counts as the workout of its first day. Without a time the hours of the week are "at least".
- Time off has a name, days and a note, and clears everything filled in on them that is not done, today's too. A note is only shown.
- What exists is joined once, also on import: a race date and the race workout of its first day become one race. A race workout without a date becomes a race named "Race".

Usual week
- The plan has one usual week. It fills all weeks to come that have a goal; a week can use another usual week, or none.
- The usual week used by most weeks becomes it at first.
- The first one begins the plan with this week and 11 more. While a race lies after the last week, "Fill the weeks until June Trail" adds all up to it, after a look at before and after. New weeks are filled from the usual week and have its hours as their goal, all alike. If it has none, or a run without a time, they have no goal, and nothing speaks of hours they do not have. They follow changes of that usual week, but not when another becomes the usual one.

Own entries
- Nothing asks any more: what was entered, changed, moved or imported by the user always stays, and the rest is fitted around it. On a day with an own run, hike or race nothing else on foot is filled in, and never a second workout of the same type. One that was filled in and only moved there leaves the others.
- "Fill this week anew" replaces the own entries of the days to come, after a confirmation. "Use my usual week" fills an empty week around them.

Changing a week
- "Less time" scales hours, climbing and longest day alike to the chosen hours, in steps of 30 min, and proposes three quarters. "Easy week" proposes 60 % and "Big week" 115 % of the last week that was neither, or of the own goal, and marks the week. Except for "Big week" nothing gets longer, unless the chosen hours are above the present goal: then what was shortened comes back. If what is planned fits into the hours, the days stay as they are and the page says so. A workout with only a distance counts with the time that usually takes, is shortened in km, and comes back as far as the hours have room, up to its distance in the usual week, the long one up to the longest day. A week without a goal for the hours has none of these. With the load too high, "Make this week easier" proposes 80 % and marks it as easy, and is then not offered again.
- What is done already counts, and from then on a smaller week catches nothing up and holds its hours, until its goal is raised again to what it was. If what is done or stays needs more, the preview says what is the least and why, such as "the hard run stays"; for km without a time it only says why. The exact goals, the phase and the note can be edited too.

Changing a workout, today or later
- Easier: a hard one becomes easy with the same size; an easy one gets a third shorter, rounded to 5 min. Not for races.
- Move: to another day left in this week or to next Monday, with one line: "Fits", or what speaks against it, such as a hard day next to it, a long day, one next to a hard workout, or time off. The first day that fits is proposed. It never blocks.
- Skip: it stays visible as skipped and is never caught up. It can be undone after a run was recorded that day too, which then counts for it. "I did it" marks a missed one, or one without a watch, as done.

Before and after
- A change of more than one day can be tried first: the days before and after, how many change, and the sums.
- Every change is one step with one Undo, however many days it touched, until something it touched is changed again, done or over. The last 20 are kept, and the last one is offered by its name, such as "Undo: Spring Run added". The Undo of moved time stops catching up until Sunday, also after an import.

Status
- At most one per week, the first that applies, or that the goal can't be compared while runs have no time: time off; pain or a red or amber signal, until "Keep"; load above 1.5; waiting for the watch, for today from 18:00 on; no workouts, or no goal, which a week that was filled without one does not need; more than a tenth short of the goal, because of what was missed or without that; on track. What fell on time off or before the week was filled is not short; if nothing else is on foot, the week says that. A past week says whether it was within that tenth. Each has one sentence, one reason and at most one action.

## Acceptance

- [x] An imported plan with races twice shows each once, with its size, and exports it.
- [x] A usual week, a goal and a date change exactly the days shown before, never own entries or past days, and today only for time off.
- [x] Easier, move, skip, "I did it", less time, easy and big week each work and are undone in one step, also after a restart.
- [x] Rust tests cover joining races, own entries, scaling, moving with its warnings, undo, and the order of the statuses.

## Out of scope

- Dragging workouts, several plans, changing past weeks other than by editing.

## Design

- No screens of its own: 028. The coach (023) proposes through the same changes.
