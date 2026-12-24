---
status: in-progress
---

# Motion

Short movements that show what just changed, so that nothing jumps.

## Behaviour

Rules
- A movement shows a change of the user or of new data. Nothing moves just because a screen opens.
- At most 300 ms. A tap is never held up, and the end state counts from the start: numbers and texts change at once.
- One set of durations and curves in the theme, used everywhere.
- With animations turned off in Android everything changes at once.

What moves
- Progress bars, split bars and the calorie ring go to their new value.
- Ticking a habit fills its circle with a short vibration; clearing it only empties it. The week ring and a progress bar follow.
- Cards that come or go on Today and Food fade and open or close, and the ones around them slide. The same for rows in lists that are added, removed or sorted anew.
- Details unfold and fold: fibre, sugar and salt, the seven days, extra settings.
- Check-ins: an answer is marked for a moment, then the next question slides in, Back the other way.
- Screens: one quick transition forward and its reverse for Back, also with the Back gesture. Tabs fade.
- The bars of the higher days follow the buttons.

## Acceptance

- [ ] Each movement in the list is seen in a recording, and nothing in the app still jumps where it applies.
- [x] Fast tapping through a check-in, ticking several habits quickly and a double tap on "Accept" work as before.
- [x] With animations off, no movement and no delay.
- [ ] Release build: no visible stutter on Today, Food and Habits with a year of data.

## Out of scope

- Charts that draw themselves, numbers that count up, celebrations, movement while loading beyond what is there.

## Design

- Calm: no bounce, no overshoot. Durations and curves become tokens.
