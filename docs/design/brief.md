# Design brief

For the design session on the Claude design canvas. Product scope: `docs/concept.md`.

## Context

- One person, one Android phone, used every day. Native Compose app: Material 3 components are available, an own look is welcome.
- English, metric, 24 h clock.
- Most frequent actions: log food (several times a day), enter weight (mornings), tick habits, glance at last night's sleep and today's numbers.

## To design

1. Navigation and the home dashboard.
2. Nutrition: the day's log, adding food (search, barcode, AI, own food, recipe), weight entry and trend, expenditure and calorie target.
3. Habits: today, creating and editing (type, schedule, Garmin rule), history and streaks.
4. Garmin: sleep, daily metrics, activity list, sync state.
5. Settings: Garmin key, Claude API key, export and import.
6. The app icon.

## Constraints

- One-handed use: primary actions within thumb reach, touch targets at least 48 dp.
- Light and dark, or dark only: decide in the session.
- Status never by colour alone.
- Empty, loading, offline and error states for every screen that syncs, scans or calls the AI.
- Room in the navigation for later modules (finances, journal, training plan, insights).

## Output into the repo (`/design-import`)

- `docs/design/tokens.json`: colours, type scale, spacing, radii.
- `docs/design/screens/`: one file per screen and state.
- `docs/design/README.md`: navigation map, shared patterns, link to the canvas.
