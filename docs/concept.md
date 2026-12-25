# Hugin concept

Personal dashboard for one person on one Android phone. English, metric, 24 h clock. A day ends at 4:00: until then everything counts for the day before. All data stays on the phone.

## MVP

### Garmin

- Imports from the Garmin Connect Personal API (pull only, with an API key from the Garmin Connect settings).
- Sleep: duration, time per stage, score, start and end, sleep need, naps shown apart.
- Daily metrics: steps, resting heart rate, HRV, stress, Body Battery, active and total calories, intensity minutes, floors.
- Activity summaries: type, duration, distance, heart rate, calories. Each Garmin record is kept complete for later features. No FIT files, maps or per-second charts.
- Sync runs in the background and on demand.

### Nutrition

- A food log per day with energy and macros. Food offers the last different meals to eat again. Foods are collected on a plate for one meal and logged together. A dish is cooked on the plate: put its foods there, say how much of it you eat, and the rest is offered again.
- Foods come from a barcode scan or name search in Open Food Facts (kept on the phone), the bundled BLS 4.0 generic foods (German names), own foods and recipes, and AI logging: a photo or text sent to the Claude API with the user's own key.
- Body weight is entered by hand. Hugin shows a smoothed trend weight and its pace over four weeks.
- Adaptive expenditure: estimated from logged intake and the weight trend; the calorie target follows it weekly.
- Food and weight shows on one page the pace against the goal, each week's eating against its targets, and how the calorie target comes about.
- After one yes, calories follow the training: more in a week clearly harder than usual, fewer in a lighter one.
- The app credits the Max Rubner-Institut for the BLS data (CC BY 4.0) and Open Food Facts (ODbL).

### Habits

- Yes/no, counted and timed habits.
- Habits to avoid, with free days or a limit each week.
- Schedules: daily, chosen weekdays, n times per week, every n days.
- A habit can complete itself from imported Garmin data (steps, sleep, a workout).
- Streaks and a history calendar.
- One order for all lists, set by dragging.

### Health

- This morning's sleep, HRV, resting heart rate and Body Battery against what is normal for you: what is outside shows since when and its last two weeks, with the sleep still needed and how fast training grows.
- A page for each value over weeks and a year, for a night, an activity, a week of training and recovery, and a day as one story.

### Check-ins

- A short check-in in the morning (how you feel, whether something hurts, then a signal from last night's sleep, HRV and resting heart rate) and in the evening (how the day was, tags and a note, what is still open). The first answer is one tap on Today.
- Past ones in a month calendar, with the mood over time and what goes with it, such as sleep, workouts, habits and tags. Reminders are optional.

### Training plan

- One plan: weeks with goals for hours, climbing and the longest day, the workouts of each day, races with their size, time off and notes.
- One usual week fills the season, 12 weeks at first and then up to the next race, and is fitted to the goals, by fixed calculation. What the user entered always stays.
- Every change can be seen before and after, and is one step with one Undo.
- Garmin activities complete the workouts. Each week shows what is done against its goals, how much was easy, and whether the load grows too fast.
- Today's training is the first card on Today and Health, with the signal of the morning. Training shows a week as columns, the season as bars, as a list of weeks or by month.
- Missed easy workouts are spread over the rest of the week, and a bad morning offers an easier day.
- A JSON file (`docs/plan-format.md`) replaces it.

### Coach

- A chat with Claude about the training, with the user's own key. It knows the plan, what was done, recovery, weight, calories, habits and a page the user writes about themselves.
- Nothing is sent before a question. Ready questions fit the moment, and at the end of a week Health offers to review it.
- It proposes changes to the plan and the calorie goal as cards with a picture of the week before and after. Nothing changes until one is accepted, and it can be taken back.

### Data

- Export of the whole database with the settings to one file, with an optional password, and import of it, which replaces everything and can be undone for 30 days.
- A reminder when the last export is over 30 days old.

### Feedback

- A switch in the settings puts a button in every header. It takes a picture of the screen, to mark and to write down a bug or an idea with it.
- The reports stay on the phone, apart from the data and its export, until they are saved as one file or deleted.

## Later, not now

Finances, insights across modules, a server with sync and a web client.
