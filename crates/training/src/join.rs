//! A race used to be a date and a workout of its first day, as it still is in a file. Both become one.

/// Makes one race of each date of a race without a sport and the likeliest workout of its first day,
/// and a race of each workout of the type `race` on a day without one. Afterwards no workout has
/// that type. It is part of a migration, so it never changes.
macro_rules! join_races {
    () => {
        "
    CREATE TEMP TABLE race_pair AS
        WITH race AS (
            SELECT id, first_day,
                row_number() OVER (PARTITION BY first_day ORDER BY id) AS place
            FROM plan_date WHERE kind = 'race' AND sport IS NULL AND deleted_at IS NULL
        ), workout AS (
            SELECT id, day, row_number() OVER (
                PARTITION BY day ORDER BY kind = 'race' DESC, is_hard DESC, minutes DESC, id
            ) AS place
            FROM plan_workout
            WHERE state = 'own' AND kind NOT IN ('rest', 'strength') AND deleted_at IS NULL
        )
        SELECT race.id AS race, workout.id AS workout FROM race
        JOIN workout ON workout.day = race.first_day AND workout.place = race.place;
    UPDATE plan_date SET (sport, minutes, distance, climb, note) = (
        SELECT w.kind, w.minutes, w.distance, w.climb, CASE
            WHEN plan_date.note IS NULL OR instr(w.note, plan_date.note) > 0 THEN w.note
            WHEN w.note IS NULL OR instr(plan_date.note, w.note) > 0 THEN plan_date.note
            ELSE plan_date.note || char(10) || w.note END
        FROM race_pair p JOIN plan_workout w ON w.id = p.workout WHERE p.race = plan_date.id)
    WHERE id IN (SELECT race FROM race_pair);
    UPDATE plan_date SET sport = 'run' WHERE sport = 'race';

    INSERT INTO plan_date
        (id, name, first_day, last_day, kind, note, updated_at, sport, minutes, distance, climb)
        SELECT min(id), 'Race', day, day, 'race', note, updated_at, 'run', minutes, distance, climb
        FROM plan_workout w WHERE kind = 'race' AND deleted_at IS NULL AND NOT EXISTS (
            SELECT 1 FROM plan_date WHERE kind = 'race' AND deleted_at IS NULL
                AND w.day BETWEEN first_day AND last_day)
        GROUP BY day;
    INSERT INTO race_pair SELECT w.id, w.id FROM plan_workout w JOIN plan_date d ON d.id = w.id
        WHERE w.kind = 'race' AND w.deleted_at IS NULL;

    UPDATE plan_actual SET workout = p.race FROM race_pair p WHERE p.workout = plan_actual.workout;
    UPDATE plan_refused SET workout = p.race FROM race_pair p WHERE p.workout = plan_refused.workout;
    UPDATE plan_eased SET deleted_at = updated_at
        WHERE workout IN (SELECT workout FROM race_pair) AND deleted_at IS NULL;
    DELETE FROM plan_adapted WHERE workout IN (SELECT workout FROM race_pair);
    UPDATE plan_workout SET deleted_at = updated_at,
            state = iif(filled_day IS NULL, state, 'removed')
        WHERE id IN (SELECT workout FROM race_pair);
    DROP TABLE race_pair;
    UPDATE plan_workout SET kind = 'run', is_hard = 1 WHERE kind = 'race';
    UPDATE plan_date SET sport = 'run' WHERE kind = 'race' AND sport IS NULL"
    };
}

pub(crate) use join_races;

#[cfg(test)]
mod tests {
    use hugin_store::{Store, activity, metric};
    use jiff::civil::date;

    use crate::fixture::{edit, minutes, workouts};
    use crate::plan::Plan;
    use crate::{Kind, MIGRATIONS, read, replace};

    /// What each race is: its day, sport, metres, minutes and note.
    type Shown = (i8, Kind, Option<u32>, Option<u32>, Option<String>);

    fn races(store: &Store) -> Vec<Shown> {
        let workouts = Plan::load(store.conn()).unwrap().workouts.into_iter();
        let races = workouts.filter(|w| w.race.is_some()).map(|w| w.draft);
        races
            .map(|w| (w.day.day(), w.kind, w.distance, w.minutes, w.note))
            .collect()
    }

    fn note(text: &str) -> Option<String> {
        Some(text.to_owned())
    }

    #[test]
    fn a_race_of_a_file_is_joined_with_its_workout() {
        let store = crate::fixture::store();
        let file = r#"{"weeks": [{"monday": "2026-12-07"}],
            "workouts": [
                {"day": "2026-12-07", "type": "strength", "minutes": 30},
                {"day": "2026-12-07", "type": "race", "km": 10, "note": "Start at 9"},
                {"day": "2026-12-08", "type": "bike", "km": 80, "minutes": 200, "note": "Hills"},
                {"day": "2026-12-09", "type": "race", "minutes": 50},
                {"day": "2026-12-09", "type": "race", "minutes": 20},
                {"day": "2026-12-12", "type": "race", "minutes": 70}],
            "dates": [
                {"name": "Town Run", "first_day": "2026-12-07", "kind": "race", "note": "Flat"},
                {"name": "Lake Ride", "first_day": "2026-12-08", "kind": "race",
                    "note": "Hills and wind"},
                {"name": "Hut Trail", "first_day": "2026-12-11", "last_day": "2026-12-13",
                    "kind": "race"}]}"#;
        for _again in 0..2 {
            let file = read(file.as_bytes()).unwrap();
            replace(&store, &edit(date(2026, 12, 1)), &file).unwrap();
            let expected = [
                (7, Kind::Run, Some(10_000), None, note("Flat\nStart at 9")),
                (
                    8,
                    Kind::Bike,
                    Some(80_000),
                    Some(200),
                    note("Hills and wind"),
                ),
                (9, Kind::Run, None, Some(50), None),
                (11, Kind::Run, None, None, None),
            ];
            assert_eq!(races(&store), expected);
            // A second one of its day and one in the middle of another race are runs.
            let day = date(2026, 12, 7);
            let all = [(1, 0), (1, 30), (2, 200), (3, 50), (3, 20), (5, 0), (6, 70)];
            assert_eq!(minutes(&store, day), all);
            assert!(workouts(&store, day)[4].draft.is_hard);
            let names = Plan::load(store.conn()).unwrap().dates.into_iter();
            let names: Vec<_> = names.map(|date| date.draft.name).collect();
            assert_eq!(names, ["Town Run", "Lake Ride", "Race", "Hut Trail"]);
        }
    }

    #[test]
    fn a_plan_from_before_is_joined_once() {
        let old = hugin_store::Migrations {
            module: MIGRATIONS.module,
            steps: &MIGRATIONS.steps[..4],
        };
        let path = std::env::temp_dir().join(format!("hugin-join-{}", uuid::Uuid::now_v7()));
        let modules = |training| [metric::MIGRATIONS, activity::MIGRATIONS, training];
        let store = Store::open(&path, &modules(old)).unwrap();
        store
            .conn()
            .execute_batch(
                "INSERT INTO typical_week (id, name, updated_at) VALUES ('a', 'A', 0), ('b', 'B', 0);
                 INSERT INTO plan_week (id, monday, minutes, is_key, is_lighter, created_at,
                     updated_at, typical_week)
                 VALUES ('1', '2026-12-07', 300, 0, 0, 0, 0, 'b'),
                     ('2', '2026-12-14', NULL, 0, 0, 0, 0, 'b'),
                     ('3', '2026-12-21', 300, 0, 0, 0, 0, 'a'), ('4', '2026-12-28', 300, 0, 0, 0, 0, NULL);
                 INSERT INTO plan_date (id, name, first_day, last_day, kind, updated_at)
                 VALUES ('d', 'Town Run', '2026-12-08', '2026-12-08', 'race', 0);
                 INSERT INTO plan_workout (id, day, kind, is_hard, distance, updated_at, state,
                     typical_workout, filled_day)
                 VALUES ('w', '2026-12-08', 'race', 1, 21100, 0, 'own', 'x', '2026-12-10');
                 INSERT INTO plan_actual (id, workout, how, updated_at) VALUES ('1', 'w', 'done', 0);",
            )
            .unwrap();
        drop(store);
        let store = Store::open(&path, &modules(MIGRATIONS)).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(races(&store), [(8, Kind::Run, Some(21_100), None, None)]);
        let marked: String = store
            .conn()
            .query_row("SELECT workout FROM plan_actual", (), |row| row.get(0))
            .unwrap();
        assert_eq!(marked, "d");
        // Most weeks have B. The one without a goal still says so itself.
        use crate::Source::{Other, Usual};
        let weeks = Plan::load(store.conn()).unwrap().weeks.into_iter();
        let sources: Vec<_> = weeks.map(|(_, week)| week.source).collect();
        let named = |id: &str| Other(id.to_owned());
        assert_eq!(sources, [Usual, named("b"), named("a"), Usual]);
    }
}
