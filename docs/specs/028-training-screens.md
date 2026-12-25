---
status: done
---

# Training screens

The plan is seen before it is read: today's training on Today, the week as seven columns, the season as a strip. It replaces the plan screens of 017 to 021 and 024.

## Behaviour

Training card, at the top of Today and on Health
- Today's training with effort, size and note, or rest, done, race or no plan; the week in small columns and as a bar; the signal of the morning. On a bad morning it has Easier, Rest and Keep. On time off it names that first, then what is still planned, with Skip. A dot marks a new answer of the coach (022). A tap opens Training.
- The green result of a morning check-in names today's training too. It is one row, "Green, all values look normal"; amber and red show only the values that stand out, a tap the rest. Once done, only the training card carries the signal on Today; without a plan it is one row of its own.

Training
- The head of the week says its hours, or its km without hours (017), done and planned.
- The season strip opens Season. Arrows or swiping change the week.
- A column chooses its day and says its time, without one its distance, and "Off" on time off. An empty day opens Add with that day. The hours and the status open Week details.
- The day card opens the workout. Its actions stand in a bar at the bottom: to come Easier, Move, Skip, for a race only Skip, and Edit until its week; tired Easier, Rest, Keep; missed "I did it", Move, "Undo move"; waiting "I did it", Skip; without a watch "I did it" as well. On time off Skip is the main one for today. Rest, done and past days have none. A day with several workouts shows rows instead of the bar.
- Moved time is drawn from the missed day to where it went.
- "Coach" opens the coach with the week shown.

Season
- Weeks: the usual week, then every week as a bar with its hours, or all with their km if fewer of the weeks to come have hours; a week in the other number shows it without a bar. They are grouped by phase, with races and time off between them. It opens at this week; a tap shows the week in Training. Below the last week, and in Training after it, stands "Fill the weeks until" the next race (027), else "Add a week", which Season always has.
- Months: sizes, races and time off per day; the chosen day below. The choice of the two is kept.

Add and changes
- "+" offers workout, race, time off and note on one screen. Time off needs no name. A change of several days shows before and after with Save, then Undo.
- The coach's cards use the same picture of before and after, under one sentence, with Decline and Accept directly below; the sums are behind "Details". What the picture cannot show stays a row, without striking through more than a word.

Calories
- Once, when 021 first has something to suggest, Today asks "Should calories follow training?". After a yes they follow within the limits of 021 without asking again; after a no it never asks again. The switch is on the targets screen. Today, Food and the day say "+350 kcal".
- Today shows one question at a time; the bad morning goes first, then a proposal of 011, then this one.

Words
- Usual week, Race, Time off, Note, Easy, Big, Goal, Undo, Missed, Skipped, Hard. Not: target (for training), key date, filled, own change, typical week.

Large font and TalkBack
- From a font of 150 %, or as soon as the columns are too narrow for "50 min", they become a list of days. Each column is one button, such as "Thursday, today, hard run, 50 minutes, planned".

## Acceptance

- [x] Every screen and state in `docs/design/screens/training/` is there, with made-up data.
- [x] Today, Health, Training, Season and Food always agree.
- [x] The real plan with all its weeks is readable, at 360 dp too, and scrolls without stutter.
- [x] The old plan screens, their strings and unused bridge functions are gone.

## Out of scope

- Dragging, a tab of its own, reminders, widgets.

## Design

- `docs/design/screens/training/`. A bar's end is the plan if that is more than the goal, with a line at the goal. A column part under 17 dp has no icon. The purple cap is only for hard. The note of this week takes one line, of a workout two; the sheet shows all. Another week's stands below its status.
