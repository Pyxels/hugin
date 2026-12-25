# Design

The look is Calm: light theme only, white cards on a soft green-grey ground, Manrope, one teal accent. Canvas: <https://claude.ai/artifact/2cXep9YqQBMHijpsL9KrWt>.

- `tokens.json`: colours, type, spacing, radii, chart marks. Sizes in dp and sp.
- `screens/<name>.html`: the screen at 390 x 844. `screens/<name>.png`: its render (`nix shell nixpkgs#chromium -c chromium --headless --window-size=390,844 --force-device-scale-factor=2 --screenshot=<name>.png <name>.html`).
- `icon.svg`: the app icon, a white feather on `text`. Its path is the launcher foreground and the in-app mark.

## Navigation

Bottom bar: Today, Food, a centre "+" that logs food or weight, Habits, Health. Settings, weight and later modules open from Today.

Settings is a list of groups: a card each with title, a short state line (`error` when something is wrong) and a chevron, opening a screen of its own. A hint on Today opens its group directly.

| Screen | File |
| --- | --- |
| Today | `screens/today` |
| Food: meals, plate, dishes, Add food, Food and weight | `screens/food/` |
| Habits | `screens/habits` |
| Health: main, week, day, values | `screens/health/` |
| Training: week, season, changes, states | `screens/training/` |

Other screens, such as Settings and All weigh-ins, are derived from these.

## Patterns

- The feather mark sits left of the title on the four main screens, in `text`.
- What is normal for you is a `track` band behind the values, with its ends as numbers. A larger dot is outside it, a cross a night without the watch, a grey ring a value of an earlier day.
- Every number has a mark that reads at a glance: a ring or bar for progress to a target, a sparkline for a trend, a split bar for a mix, seven dots for a habit's last week.
- The accent is for progress, the current tab and actions. It never encodes a category.
- What is on the plate is in the soft tone of its colour. Over a target the bar goes on in grey beyond a tick at the target.
- Macros are always protein, carbs, fat in that order and in their own colours, with the name beside the mark.
- Sleep stages are one blue from dark (deep) to light (REM), awake is grey, always with a legend. A mark across a night's bar is the sleep needed.
- Effort is one purple from light (easy) to dark (hard), always with a legend. A mark across a bar is the target.
- In the plan `accent` is done and `accentSoft` still planned, a dashed outline missed, hatched moved time. A purple cap is hard, always with the word.
- Text is `text` or `muted`, never a chart colour.
- A line breaks where a day has no value. A value from before today says its day.
- A week of training is seven columns, in sizes from one component: Today and Health, Training, before and after, a month, Training and recovery. Their height is time, in the last one load; from a font of 150 %, or when "50 min" does not fit, they are a list of days.
- A question or change has its two answers side by side, the main one at the end.
- A habit dot is filled for done, a ring for missed or still open today, `track` for not due or skipped. The calendar tells more apart: half a ring for partly done, a dashed ring for open, a stroke through skipped, always with a legend.
- A habit to avoid is marked by a square: filled in `muted` on the days it happened, also in its dots and calendar, where free days are `track`. Its words only count, never judge.
- How a day was is a face from 1 to 5, its colour from `ratings`: the ends have a word, the calendar a legend of the faces it shows, the chosen one an accent ring. A signal colour always has its word beside it.
- A movement shows a change, never that a screen opened. It uses `motion` from the tokens, without bounce, and what is new counts from its start.
- Marks follow `chart` in the tokens: thin bars with a rounded end, 2 dp lines, a gap between touching segments.
- The mock-ups use 44 px buttons; the app uses `touchTarget`.
- `ink` is only for what is drawn on the picture of a feedback report.
- A row that can be dragged to another place has a handle of two lines at its end, in `accent` while it is dragged.
- Deleting always asks for confirmation, except taking a food off the plate, which has Undo. Its button is outlined in `error` with a bin icon, left of the main action.
- Leaving a form whose input differs from its start asks before it is discarded.
