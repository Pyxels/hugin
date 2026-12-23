---
status: done
---

# Weight entry and trend

Log body weight in a few seconds each morning and see the smoothed trend instead of daily noise.

## Behaviour

Entry
- A day has at most one weight, in kg with one decimal, from 20.0 to 300.0. Saving again for the same day replaces it.
- The entry sheet has a date (today by default, never in the future) and a number, prefilled with that day's weight or else the latest one.
- Minus and plus beside the number change it by 0.1 kg, holding repeats, up to the limits.
- The keyboard is open and the number selected, also after a tap on minus or plus, so typing replaces it.
- Changing the date keeps a number that was typed or changed with the buttons.
- The sheet opens from "+" and from the button on the weight screen. "+" will offer food or weight; until food logging exists it opens the weight sheet directly.

Trend
- The trend starts at the first weight. Each following day: `trend = previous + 0.1 * (weight - previous)`.
- A day without an entry between two entries uses the straight line between them. After the last entry the trend stays as it is.
- The trend is calculated from the entries on every read, never stored.
- Weekly change is the trend at the last entry minus the trend 7 days before it. It is hidden until the entries span 7 days.

Today
- The card shows the trend weight, its last 30 days as a sparkline, and the weekly change with an arrow. Without entries it says so.
- Tapping the card opens the weight screen.
- Today holds only this card for now, and the bottom bar only Today and "+". Other cards and tabs come with their features.

Weight screen
- Trend weight and weekly change on top, then a chart with the trend as a line and the entries as dots, over 1 month, 3 months, 1 year or all.
- Below it the entries, newest first. Tapping one opens the sheet, which can also delete it after asking for confirmation.

## Acceptance

- [x] A weight logged from "+" shows on Today and the weight screen at once and after a restart.
- [x] Adding, changing or deleting a past day updates the trend everywhere it shows.
- [x] Rust tests cover the trend (gaps, one entry, none), the weekly change, replacing a day and re-adding a deleted one.

## Out of scope

- Goal weight and calorie target (come with adaptive expenditure), import of old data, reminders, body fat.

## Design

- Card: `screens/today`. Weight screen and entry sheet: derived.
