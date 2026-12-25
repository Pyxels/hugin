---
status: done
---

# Check-ins

Start and close the day with a few taps: how you feel, what your body says, and what is still open.

## Behaviour

Cards on Today
- Morning card until 12:00, evening card from 19:00. After midnight the evening card stays until 4:00 and counts for the day before; the morning card comes after that.
- A card goes away once its check-in is finished or dismissed for the day, except while the morning signal is missing. Dismissing shows a short message with Undo. A missed one is never chased or counted.

One question at a time
- The first question stands on the card itself: the five faces, and in the morning "Something hurts" below them. A tap on a face saves it and opens a sheet at the next step.
- The sheet has one question per step, large answers in reach of the thumb, and dots for the progress. Their number stays the same on the way, unless pain is told or taken back. A reminder opens the sheet with the faces.
- Tapping an answer saves it and goes to the next step at once, without a Next button. Only steps with several answers or typing have one, and a step that is answered already.
- Every step but the first can be skipped. Back returns to the step before, in the end to the faces, with its answer marked. No keyboard opens by itself, except for the weight.
- Leaving in between keeps the answers, and the card continues at the next open step. A quick second tap never answers the next question.

Morning
- Steps: how you feel, 1 to 5; weight, only while the day has none; then the result.
- "Something hurts" asks how much, a little or noticeable, and where. It can come before the faces, on the card too, or after them with Back. Not tapped means that nothing hurts, and is saved with the first face. A morning from before this that did not say stays so. The button is filled once pain is told and leads to changing it or taking it back.
- The result shows the signal, never before: green without a flag, amber with one, red with two or more, each flag as a reason beside its value and normal range. The other values open with a tap. With a plan it names today's training, and afterwards the training card (028) carries the signal on Today.
- Flags: slept under 6 h or a sleep score under 60; HRV last night below Garmin's balanced range; resting heart rate at least 5 above the median of the last 28 days; highest Body Battery of the day under 50.
- A missing value raises no flag and is named. The median needs 14 days.
- The check-in never waits for Garmin: the watch has often not synced yet. Everything can be answered and finished without it, and yesterday's values never stand in for last night's.
- Without last night's sleep and HRV there is no signal. After finishing, the card shrinks to a line, "Last night is not here yet", with a sync button and one that opens Garmin Connect as on Health (006). Once the data arrives it shows the signal, until 12:00. After that it is in the history. Without a Garmin key none of this shows.
- Noticeable pain shows a line to take it easy, whatever the signal says.
- An amber or red signal has "Ask the coach": a new chat (022) with a question about what stands out in the field, pain first. Only with a Claude key.
- Below it the habits due today.

Evening
- Steps: how the day was, 1 to 5; what happened of the habits to avoid (025); tags and an optional note on one screen, which ends with "Done"; and only if something is still open, that: habits, a waiting plate (026) and meals without an entry. Then the button before it says "Next".
- What is open can be done there: due habits, and breakfast, lunch and dinner without an entry, which open Add food. With a calorie goal, "Not everything is logged" from spec 011 is offered too. A day marked as fasted has neither open meals nor that switch.
- Due means as of the check-in's own day, also after midnight until 4:00: a habit due n times a week stays open. In one added later it means as of today, as on the Habits screen: there such a habit is listed only if it was done that day.
- Tags start as alcohol, late meal, stress, sick, travel, social. Own ones can be added, and any can be hidden. A tap on the name of an own one in Settings renames or deletes it, not of the others. Past days follow a new name, and keep a hidden or deleted tag. Adding a deleted one again brings it back.

History
- A page with a month, each day with the face of how it was, opened from the cards and from Settings.
- Tapping a day shows both check-ins, the signal and the note. Every past day can be added, changed or, after a confirmation, deleted.

Reminders
- Settings has one for the morning and one for the evening, both off by default.
- Morning: 30 minutes after the phone's alarm clock (or 15 or 60), if it rings between 4:00 and 12:00. Snoozing or a second alarm moves it along. Without such an alarm it comes at a set time, 9:30 until changed. Alarms on the watch cannot be seen, and Settings says so.
- Evening: at a set time, 21:30 until changed.
- Tapping one opens its sheet. A finished or dismissed check-in is not reminded of. One missed while the phone was off comes late, as long as its card is shown.

Data
- Answers, tags and notes stay on the phone and are part of the export.

## Acceptance

- [x] Both check-ins can be done, dismissed, added later, changed and deleted; the cards come and go at their times, also over midnight and a time change.
- [x] Reminders come on time after a restart, and stay silent when done. The morning one follows an alarm that is set, moved, snoozed or removed.
- [x] A morning without pain and with the weight logged takes one tap to the result.
- [x] Before the watch has synced, the morning check-in can be finished; the signal follows by itself after a sync.
- [x] No Garmin key, no goal, no habits and a night without the watch each show something sensible.
- [x] Rust tests cover each flag at its limit, missing values, the median, which day a check-in belongs to, and hidden, renamed and deleted tags.

## Out of scope

- The training plan and its session, the Claude coach, finding patterns, more than two check-ins a day.

## Design

- Cards as in `screens/today`, sheets as the weight sheet, month as the habit calendar: derived.
