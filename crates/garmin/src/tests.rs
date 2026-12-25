//! Made-up records only.

use hugin_store::{Migrations, Store, activity as published_activity, metric};
use jiff::ToSpan;
use jiff::civil::{Date, date};
use jiff::tz::offset;
use serde_json::{Value, json};

use crate::client::{Token, jwt};
use crate::paging::{Next, Paging};
use crate::plan::{Kind, Range, is_due, next_import, requests, sync_range};
use crate::record::{Activity, Day, Hrv, Sleep, list, records};
use crate::state::{
    daily_synced, failed, finished, imported, progress, reached, stuck, succeeded, synced,
    unanswered,
};
use crate::tables::{delete, missing, oldest_data, save};
use crate::{
    Failure, Import, KeyHint, KeyState, MIGRATIONS, Status, Trigger, beats, has_fetched_activities,
    has_fetched_sleep, key_hint, last_night, more_numbers, nights, numbers, old_watch_data, status,
    week,
};

const HOUR: i64 = 3_600_000;
const TODAY: Date = date(2026, 12, 20);

fn store() -> Store {
    let store = [
        metric::MIGRATIONS,
        published_activity::MIGRATIONS,
        MIGRATIONS,
    ];
    Store::open_in_memory(&store).unwrap()
}

/// The first sync, of all kinds.
fn first_sync(store: &Store) -> Range {
    let range = sync_range(TODAY, None);
    for kind in Kind::ALL {
        synced(store.conn(), kind, range, None).unwrap();
    }
    range
}

fn range(from: Date, to: Date) -> Range {
    Range { from, to }
}

fn published(store: &Store, key: &str) -> Vec<(Date, f64)> {
    let mut stmt = store
        .conn()
        .prepare("SELECT day, value FROM daily_metric WHERE key = ?1 ORDER BY day")
        .unwrap();
    let rows = stmt.query_map([key], |r| Ok((r.get(0)?, r.get(1)?)));
    rows.unwrap().map(Result::unwrap).collect()
}

#[test]
fn a_record_survives_missing_and_odd_fields() {
    assert_eq!(
        Day::parse(&json!({
            "calendarDate": "2026-12-01",
            "movement": { "steps": { "value": "1234", "goal": null }, "floorsAscended": 3 },
            "heartRate": { "restingValue": 50.6 },
            "stress": { "avgLevel": -1 },
            "bodyBattery": [],
            "calories": { "burnedActive": 0 },
            "intensityMinutes": { "vigorous": 10 },
        })),
        Some(Day {
            day: date(2026, 12, 1),
            steps: Some(1234),
            steps_goal: None,
            floors: None,
            resting_heart_rate: Some(51),
            stress: None,
            body_battery: None,
            body_battery_highest: None,
            active_kcal: Some(0),
            total_kcal: None,
            moderate_minutes: None,
            vigorous_minutes: Some(10),
        })
    );
    assert_eq!(
        Hrv::parse(&json!({ "calendarDate": "2026-12-01" })).unwrap(),
        Hrv {
            day: date(2026, 12, 1),
            last_night: None,
            balanced_low: None,
            balanced_high: None,
        }
    );
    let bare = Activity::parse(&json!({ "activityId": "7" })).unwrap();
    assert_eq!((bare.id, bare.day, bare.seconds), (7, None, None));

    // Only what has no day or id at all cannot be stored.
    assert_eq!(Day::parse(&json!({ "movement": {} })), None);
    assert_eq!(Sleep::parse(&json!("odd")), None);
    assert_eq!(Activity::parse(&json!({ "activityName": "Run" })), None);
}

#[test]
fn times_come_as_milliseconds_or_as_text() {
    let wake = date(2026, 12, 1).at(6, 45, 0, 0);
    for end in [
        json!(1_796_107_500_000_i64),
        json!("1796107500000"),
        json!("2026-12-01T06:45:00.0"),
        json!("2026-12-01 06:45:00"),
        json!("2026-12-01T06:45:00Z"),
    ] {
        let sleep = Sleep::parse(&json!({ "sleepEndTimestampLocal": end })).unwrap();
        assert_eq!(sleep.ended_local, Some(wake), "{end}");
        assert_eq!(sleep.day, wake.date());
    }
    // An activity after midnight belongs to its local day.
    let run = Activity::parse(&json!({
        "activityId": 1,
        "startTimeLocal": "2026-12-02 00:15:00",
        "startTimeGMT": "2026-12-01 23:15:00",
    }));
    assert_eq!(run.unwrap().day, Some(date(2026, 12, 2)));
}

#[test]
fn an_answer_is_a_list_or_nothing_or_a_failure() {
    let two = Ok(vec![json!(1), json!(2)]);
    assert_eq!(records("[1, 2]", "data"), two);
    assert_eq!(records(r#"{"data": [1, 2], "more": 3}"#, "data"), two);
    for none in ["", " \n", "null", r#"{"data": null}"#, "[]"] {
        assert_eq!(records(none, "data"), Ok(vec![]), "{none}");
        let empty_list = if none == "[]" {
            Ok(vec![])
        } else {
            Err(Failure::NotAnswering)
        };
        assert_eq!(list(none, "data"), empty_list, "{none}");
    }
    // Else the import would take it for two years without data.
    for odd in ["<html>", r#"{"message": "oops"}"#, "[1, 2", "5"] {
        assert_eq!(records(odd, "data"), Err(Failure::NotAnswering), "{odd}");
    }
    assert_eq!(jwt("\"a.b.c\"\n").as_deref(), Some("a.b.c"));
    assert_eq!(jwt("<html>a.b.c d</html>"), None);
}

#[test]
fn failures_are_told_apart() {
    let status = |code, retry| Failure::of_status(code, retry, 0);
    assert_eq!(status(204, None), None);
    assert_eq!(status(401, None), Some(Failure::KeyRejected));
    for other in [302, 400, 403, 500, 503] {
        assert_eq!(status(other, None), Some(Failure::NotAnswering));
    }
    for (retry, hours) in [
        (None, 1),
        (Some("5"), 1),
        (Some("7200"), 2),
        (Some("4000000000"), 24),
        (Some("Mon, 21 Dec 2026 10:00:00 GMT"), 1),
    ] {
        let until = hours * HOUR;
        assert_eq!(status(429, retry), Some(Failure::TooManyRequests { until }));
    }
    use ureq::Error;
    assert_eq!(
        Failure::of_transport(&Error::HostNotFound),
        Failure::Offline
    );
    assert_eq!(
        Failure::of_transport(&Error::Timeout(ureq::Timeout::Global)),
        Failure::NotAnswering
    );
}

#[test]
fn secrets_do_not_show_in_debug_output() {
    let token = Token {
        jwt: "a.b.c".into(),
        expires_at: 1,
    };
    assert_eq!(format!("{token:?}"), "Token");
}

#[test]
fn a_sync_is_due_by_trigger_age_and_failure() {
    let now = 100 * HOUR;
    let due = |synced_at, key_rejected, trigger| {
        let status = Status {
            synced_at,
            daily_synced_at: synced_at,
            unanswered_at: None,
            failure: None,
            partly: false,
            key_rejected,
            import: Import::Done,
        };
        is_due(&status, trigger, now).unwrap()
    };
    assert!(due(None, false, Trigger::AppOpened));
    assert!(!due(Some(now - HOUR), false, Trigger::AppOpened));
    assert!(due(Some(now - HOUR - 1), false, Trigger::AppOpened));
    assert!(due(Some(now + HOUR), false, Trigger::AppOpened));
    let half_hour = HOUR / 2;
    assert!(!due(Some(now - half_hour), false, Trigger::Background));
    assert!(due(Some(now - half_hour - 1), false, Trigger::Background));
    assert!(due(Some(now), false, Trigger::Button));
    assert!(due(Some(now), false, Trigger::BackFromConnect));
    // A rejected key is only tried again by hand.
    assert!(!due(None, true, Trigger::Background));
    assert!(!due(None, true, Trigger::BackFromConnect));
    assert!(due(None, true, Trigger::Button));

    let wait = Failure::TooManyRequests { until: now };
    assert!(wait.holds_back(now - 1));
    assert!(!wait.holds_back(now));
    assert!(!wait.holds_back(now - 48 * HOUR));
}

#[test]
fn a_sync_covers_two_weeks_or_the_break() {
    let two_weeks = range(date(2026, 12, 7), TODAY);
    for synced in [
        None,
        Some(TODAY),
        Some(date(2026, 12, 7)),
        Some(date(2027, 1, 9)),
    ] {
        assert_eq!(sync_range(TODAY, synced), two_weeks);
    }
    // One request per kind, and the token.
    let count: usize = Kind::ALL.map(|k| requests(k, two_weeks).len()).iter().sum();
    assert_eq!(count, 4);

    let long = sync_range(TODAY, Some(date(2026, 11, 20)));
    assert_eq!(long, range(date(2026, 11, 7), TODAY));
    assert_eq!(
        requests(Kind::Sleep, long),
        [
            range(date(2026, 11, 20), TODAY),
            range(date(2026, 11, 7), date(2026, 11, 19)),
        ]
    );
    assert_eq!(requests(Kind::Activities, long), [long]);
}

/// Runs the import against an account with data since `since`; returns the requests.
fn import(store: &Store, since: Date, stop_after: usize) -> Vec<(Kind, Range)> {
    let conn = store.conn();
    let mut done = Vec::new();
    while done.len() < stop_after {
        let next = next_import(
            &reached(&progress(conn).unwrap()),
            oldest_data(conn).unwrap(),
            TODAY,
        );
        let Some((kind, part)) = next else { break };
        if kind == Kind::Daily && part.to >= since {
            let day = part.from.max(since);
            let record =
                json!({ "calendarDate": day.to_string(), "movement": { "steps": { "value": 1 } } });
            save(conn, kind, &[record]).unwrap();
        }
        imported(conn, kind, part).unwrap();
        done.push((kind, part));
    }
    done
}

#[test]
fn the_import_goes_back_until_two_years_without_data() {
    let store = store();
    let conn = store.conn();
    assert_eq!(status(conn, TODAY).unwrap().import, Import::NotBegun);
    assert_eq!(import(&store, TODAY, 1), []);

    let first = first_sync(&store);
    let since = date(2023, 5, 1);
    let mut done = import(&store, since, 7);
    assert!(matches!(
        status(conn, TODAY).unwrap().import,
        Import::Reached(_)
    ));
    // Killed and started again, it goes on where it was.
    done.extend(import(&store, since, usize::MAX));
    assert_eq!(status(conn, TODAY).unwrap().import, Import::Done);

    for kind in Kind::ALL {
        let parts = done.iter().filter(|(k, _)| *k == kind).map(|(_, r)| *r);
        let end = parts.fold(first.from, |newer, part| {
            assert_eq!(part.to, newer.yesterday().unwrap(), "no gap, newest first");
            part.from
        });
        assert!(end <= date(2021, 5, 1), "{kind:?} ends at {end}");
        assert!(end > date(2020, 4, 1), "{kind:?} ends at {end}");
    }
    // Without the token and the pages after the first.
    let year = first.from.saturating_sub(1.year());
    assert!(done.iter().filter(|(_, part)| part.to >= year).count() <= 17);
}

#[test]
fn an_account_without_data_ends_the_import() {
    let store = store();
    first_sync(&store);
    // Estimated calories and empty records are no data.
    let estimate = json!({ "calendarDate": "2020-01-01", "calories": { "burnedTotal": 1500 } });
    save(store.conn(), Kind::Daily, &[estimate]).unwrap();
    let empty = json!({ "calendarDate": "2020-01-01", "sleepTimeSeconds": 0 });
    save(store.conn(), Kind::Sleep, std::slice::from_ref(&empty)).unwrap();
    save(store.conn(), Kind::Hrv, &[empty]).unwrap();
    assert!(import(&store, date(2027, 1, 1), 100).len() < 40);
    assert_eq!(status(store.conn(), TODAY).unwrap().import, Import::Done);
}

#[test]
fn progress_is_not_noted_in_a_database_restored_meanwhile() {
    let store = store();
    let conn = store.conn();
    first_sync(&store);
    let before = progress(conn).unwrap();
    let later = range(date(2026, 12, 8), date(2026, 12, 21));
    synced(conn, Kind::Sleep, later, None).unwrap();
    synced(conn, Kind::Sleep, later, Some(date(2026, 12, 1))).unwrap();
    imported(
        conn,
        Kind::Sleep,
        range(date(2026, 1, 1), date(2026, 1, 31)),
    )
    .unwrap();
    assert_eq!(progress(conn).unwrap(), before);
}

#[test]
fn a_kind_that_fails_is_not_counted_and_does_not_hold_up_the_others() {
    let store = store();
    let conn = store.conn();
    let two_weeks = sync_range(TODAY, None);
    synced(conn, Kind::Daily, two_weeks, None).unwrap();
    synced(conn, Kind::Hrv, two_weeks, None).unwrap();
    stuck(conn, Kind::Hrv).unwrap();
    stuck(conn, Kind::Sleep).unwrap();
    let state = |p: &crate::state::Progress| (p.kind, p.stuck);
    let states: Vec<_> = progress(conn).unwrap().iter().map(state).collect();
    assert_eq!(states, [(Kind::Daily, false), (Kind::Hrv, true)]);

    // Neither is the import done while a kind never synced.
    for kind in [Kind::Daily, Kind::Hrv] {
        let all = range(date(2020, 1, 1), date(2026, 12, 6));
        imported(conn, kind, all).unwrap();
    }
    let import = status(conn, TODAY).unwrap().import;
    assert!(matches!(import, Import::Reached(_)));

    // The next sync that works releases it.
    synced(conn, Kind::Hrv, two_weeks, Some(TODAY)).unwrap();
    assert!(progress(conn).unwrap().iter().all(|p| !p.stuck));
}

#[test]
fn records_are_stored_whole_and_published() {
    let store = store();
    let conn = store.conn();
    let day = json!({
        "calendarDate": "2026-12-01",
        "movement": { "steps": { "value": 8000 } },
        "intensityMinutes": { "moderate": 5, "vigorous": 10 },
        "unknown": { "kept": 47.123456789012345 },
    });
    let sleep =
        json!({ "calendarDate": "2026-12-01", "sleepTimeSeconds": 27059, "napTimeSeconds": 900 });
    // Twice changes nothing.
    for _ in 0..2 {
        save(conn, Kind::Daily, std::slice::from_ref(&day)).unwrap();
        save(conn, Kind::Sleep, std::slice::from_ref(&sleep)).unwrap();
    }
    let raw: String = conn
        .query_row("SELECT raw FROM garmin_day", (), |r| r.get(0))
        .unwrap();
    assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), day);
    let first = date(2026, 12, 1);
    assert_eq!(published(&store, metric::STEPS), [(first, 8000.0)]);
    assert_eq!(
        published(&store, metric::INTENSITY_MINUTES),
        [(first, 25.0)]
    );
    assert_eq!(published(&store, metric::SLEEP_MINUTES), [(first, 450.0)]);

    // Garmin corrects the day, and a value is gone.
    save(
        conn,
        Kind::Daily,
        &[json!({ "calendarDate": "2026-12-01" })],
    )
    .unwrap();
    assert_eq!(published(&store, metric::STEPS), []);
}

#[test]
fn only_activities_missing_from_the_range_are_deleted() {
    let store = store();
    let conn = store.conn();
    let run = |id: i64, day: &str| json!({ "activityId": id, "startTimeLocal": format!("{day} 08:00:00") });
    let all = [
        run(1, "2026-12-06"),
        run(2, "2026-12-07"),
        run(3, "2026-12-08"),
        run(4, "2026-12-20"),
        json!({ "activityId": 5 }),
    ];
    save(conn, Kind::Activities, &all).unwrap();
    let two_weeks = sync_range(TODAY, None);

    let gone = |fetched: &[Value]| missing(conn, two_weeks, fetched).unwrap();
    assert!(gone(&all).is_empty());
    assert!(gone(&[all[3].clone(), json!({ "odd": 1 })]).is_empty());
    assert_eq!(gone(&all[3..4]), [3]);
    assert_eq!(gone(&[]), [3, 4]);
}

fn activity(id: i64, day: &str, kind: &str, seconds: f64) -> Value {
    let start = format!("{day} 08:00:00");
    json!({
        "activityId": id, "startTimeLocal": start, "activityType": { "typeKey": kind },
        "duration": seconds,
    })
}

#[test]
fn workouts_are_published_as_the_longest_of_each_type() {
    let store = store();
    let conn = store.conn();
    let (first, second) = (date(2026, 12, 1), date(2026, 12, 2));
    let running = metric::workout("running");
    let all = [
        activity(1, "2026-12-01", "running", 1799.0),
        activity(2, "2026-12-01", "running", 1799.6),
        activity(3, "2026-12-01", "yoga", 3600.0),
        json!({ "activityId": 4, "startTimeLocal": "2026-12-02 08:00:00" }),
        json!({ "activityId": 5 }),
    ];
    for _ in 0..2 {
        save(conn, Kind::Activities, &all).unwrap();
    }
    assert_eq!(published(&store, &running), [(first, 30.0)]);
    let any = |store: &Store| published(store, metric::WORKOUT);
    assert_eq!(any(&store), [(first, 60.0), (second, 0.0)]);
    assert_eq!(
        metric::workout_types(conn).unwrap(),
        ["running", "yoga"].map(str::to_owned)
    );

    // Garmin corrects the type of one and the day of another, and a third is deleted.
    let corrected = [
        activity(2, "2026-12-01", "walking", 1799.6),
        activity(3, "2026-12-02", "yoga", 3600.0),
    ];
    save(conn, Kind::Activities, &corrected).unwrap();
    assert_eq!(published(&store, &running), [(first, 29.0)]);
    assert_eq!(any(&store), [(first, 30.0), (second, 60.0)]);
    delete(conn, &[1, 2]).unwrap();
    assert_eq!(published(&store, &running), []);
    assert_eq!(any(&store), [(second, 60.0)]);
}

/// A daily record up to the last upload of the watch.
fn uploaded(day: Date, end: &str) -> Value {
    json!({
        "calendarDate": day.to_string(), "wellnessChronology": { "endTimestampLocal": end },
    })
}

#[test]
fn a_day_is_complete_once_the_watch_uploaded_all_of_it_or_a_day_later() {
    let store = store();
    let conn = store.conn();
    let complete = |key| metric::complete(conn, key).unwrap();
    assert_eq!(complete(metric::STEPS), None);
    let yesterday = date(2026, 12, 19);
    let first = sync_range(TODAY, None);
    let sync = |before| synced(conn, Kind::Daily, first, before).unwrap();
    sync(None);
    assert_eq!(complete(metric::STEPS), Some(first.from..yesterday));
    assert_eq!(complete(metric::WORKOUT), None);
    for (day, end, until) in [
        (yesterday, "2026-12-19T22:10:00.0", yesterday),
        (yesterday, "2026-12-20T00:00:00.0", TODAY),
        (yesterday, "2026-12-19T22:10:00.0", yesterday),
        (TODAY, "2026-12-20T08:39:00.0", TODAY),
    ] {
        save(conn, Kind::Daily, &[uploaded(day, end)]).unwrap();
        sync(Some(TODAY));
        assert_eq!(complete(metric::STEPS), Some(first.from..until), "{end}");
    }

    // The import only adds older days.
    let older = range(date(2026, 6, 1), date(2026, 12, 6));
    imported(conn, Kind::Daily, older).unwrap();
    let all = Some(older.from..TODAY);
    assert_eq!(complete(metric::INTENSITY_MINUTES), all);
}

#[test]
fn watch_data_is_old_3_hours_before_the_last_sync() {
    let store = store();
    let conn = store.conn();
    let old = |hours| old_watch_data(conn, offset(hours)).unwrap();
    assert_eq!(old(1), None);
    save(
        conn,
        Kind::Daily,
        &[uploaded(TODAY, "2026-12-20T08:39:00.0")],
    )
    .unwrap();
    assert_eq!(old(1), None);

    // 11:39 in UTC+1.
    let at = date(2026, 12, 20).at(10, 39, 0, 0);
    let synced_at = offset(0).to_timestamp(at).unwrap().as_millisecond();
    daily_synced(conn, synced_at).unwrap();
    assert_eq!(old(1), None);
    assert_eq!(old(2), Some(date(2026, 12, 20).at(8, 39, 0, 0)));
    daily_synced(conn, synced_at + 60_000).unwrap();
    assert_eq!(old(1), Some(date(2026, 12, 20).at(8, 39, 0, 0)));

    // Only the latest day counts.
    let day = TODAY.tomorrow().unwrap();
    save(
        conn,
        Kind::Daily,
        &[json!({ "calendarDate": day.to_string() })],
    )
    .unwrap();
    assert_eq!(old(1), None);
}

#[test]
fn watch_data_is_not_old_when_garmin_kept_back_the_daily_summaries() {
    let store = store();
    let conn = store.conn();
    save(
        conn,
        Kind::Daily,
        &[uploaded(TODAY, "2026-12-20T08:39:00.0")],
    )
    .unwrap();
    let at = |hour| {
        let time = date(2026, 12, 20).at(hour, 0, 0, 0);
        offset(0).to_timestamp(time).unwrap().as_millisecond()
    };
    daily_synced(conn, at(9)).unwrap();
    finished(conn, true, at(9)).unwrap();
    stuck(conn, Kind::Daily).unwrap();
    finished(conn, false, at(13)).unwrap();
    assert_eq!(status(conn, TODAY).unwrap().synced_at, Some(at(13)));
    assert_eq!(old_watch_data(conn, offset(0)).unwrap(), None);

    daily_synced(conn, at(13)).unwrap();
    assert!(old_watch_data(conn, offset(0)).unwrap().is_some());
}

#[test]
fn an_older_database_publishes_what_it_has() {
    for end in ["2026-12-19T22:10:00.0", "2026-12-20T00:00:00.0"] {
        upgrade(uploaded(date(2026, 12, 19), end));
    }
}

/// A database that has only the first steps.
fn before(steps: usize) -> Store {
    let garmin = Migrations {
        module: "garmin",
        steps: &MIGRATIONS.steps[..steps],
    };
    let store = [metric::MIGRATIONS, published_activity::MIGRATIONS, garmin];
    Store::open_in_memory(&store).unwrap()
}

#[test]
fn an_older_database_publishes_the_values_of_the_signal() {
    let (new, old) = (store(), before(2));
    let odd = [json!(null), json!(-1), json!("88"), json!(61.6), json!([])];
    let mut records: Vec<_> = (1..).zip(odd).collect();
    records.push((6, json!(74)));
    for store in [&new, &old] {
        for (n, value) in &records {
            let day = format!("2026-12-{n:02}");
            let save = |kind, record| save(store.conn(), kind, &[record]).unwrap();
            save(
                Kind::Daily,
                json!({ "calendarDate": day, "bodyBattery": { "latestValue": 5, "maxValue": value } }),
            );
            save(
                Kind::Sleep,
                json!({ "calendarDate": day, "sleepScores": { "overall": { "value": value } } }),
            );
            save(
                Kind::Hrv,
                json!({
                    "calendarDate": day, "lastNightAvg": 50,
                    "baseline": { "balancedLow": value, "balancedUpper": 90 },
                }),
            );
        }
        save(
            store.conn(),
            Kind::Hrv,
            &[json!({ "calendarDate": "2026-12-07" })],
        )
        .unwrap();
        first_sync(store);
    }
    let keys = [
        metric::SLEEP_SCORE,
        metric::BODY_BATTERY_HIGHEST,
        metric::HRV_LOW,
        metric::HRV_HIGH,
    ];
    for key in keys {
        for table in ["daily_metric", "metric_complete"] {
            let sql = format!("DELETE FROM {table} WHERE key = ?1");
            old.conn().execute(&sql, [key]).unwrap();
        }
    }
    old.conn().execute_batch(MIGRATIONS.steps[2]).unwrap();
    for key in keys {
        assert_eq!(published(&old, key), published(&new, key), "{key}");
        let complete = |store: &Store| metric::complete(store.conn(), key).unwrap();
        assert!(complete(&old).is_some());
        assert_eq!(complete(&old), complete(&new), "{key}");
    }
    let day = |n| date(2026, 12, n);
    let low = [(day(3), 88.0), (day(4), 62.0), (day(6), 74.0)];
    assert_eq!(published(&old, metric::HRV_LOW), low);
}

#[test]
fn activities_are_published_with_what_others_need() {
    let store = store();
    let conn = store.conn();
    let run = json!({
        "activityId": 1, "startTimeLocal": "2026-12-01 18:00:00",
        "activityType": { "typeKey": "trail_running" },
        "duration": 3700.5, "movingDuration": 3600.0, "distance": 9000.0, "elevationGain": 250.0,
        "calories": 700, "activityTrainingLoad": 120.4, "averageHR": 150,
        "hrTimeInZone_1": 600.5, "hrTimeInZone_2": 1800, "hrTimeInZone_3": 0,
    });
    // Without a day it counts nowhere.
    save(conn, Kind::Activities, &[run, json!({ "activityId": 2 })]).unwrap();
    let all = || published_activity::all(conn).unwrap();
    let published = published_activity::Activity {
        id: 1,
        day: date(2026, 12, 1),
        started: Some(date(2026, 12, 1).at(18, 0, 0, 0)),
        kind: Some("trail_running".to_owned()),
        seconds: Some(3700.5),
        moving_seconds: Some(3600.0),
        metres: Some(9000.0),
        climb: Some(250.0),
        kcal: Some(700.0),
        load: Some(120.4),
        zones: [Some(600.5), Some(1800.0), Some(0.0), None, None],
    };
    assert_eq!(all(), [published]);

    // Garmin corrects it, and then it is deleted there.
    let corrected = activity(1, "2026-12-02", "running", 1800.0);
    save(conn, Kind::Activities, &[corrected]).unwrap();
    let corrected = all().remove(0);
    assert_eq!(corrected.day, date(2026, 12, 2));
    assert_eq!((corrected.climb, corrected.load), (None, None));
    delete(conn, &[1]).unwrap();
    assert_eq!(all(), []);
}

#[test]
fn activities_are_complete_only_where_the_watch_uploaded() {
    let store = store();
    let conn = store.conn();
    let complete = || metric::complete(conn, published_activity::COMPLETE).unwrap();
    let first = first_sync(&store);
    assert_eq!(complete(), None);
    let sync = |kind| synced(conn, kind, first, Some(TODAY)).unwrap();
    let old = uploaded(date(2026, 12, 16), "2026-12-16T21:00:00.0");
    save(conn, Kind::Daily, &[old]).unwrap();
    sync(Kind::Activities);
    // Three days later the 16th may still get some.
    assert_eq!(complete(), Some(first.from..date(2026, 12, 16)));
    save(
        conn,
        Kind::Daily,
        &[uploaded(TODAY, "2026-12-20T08:39:00.0")],
    )
    .unwrap();
    // They have to be fetched after the upload.
    sync(Kind::Daily);
    assert_eq!(complete(), Some(first.from..date(2026, 12, 16)));
    sync(Kind::Activities);
    assert_eq!(complete(), Some(first.from..TODAY));
    // The next sync stops before the activities, and then the import goes on.
    let next = TODAY.saturating_add(3.days());
    let save_day = |day, end| save(conn, Kind::Daily, &[uploaded(day, end)]).unwrap();
    let sync_on =
        |kind, day| synced(conn, kind, sync_range(day, Some(TODAY)), Some(TODAY)).unwrap();
    save_day(TODAY, "2026-12-19T23:00:00.0");
    sync(Kind::Activities);
    assert_eq!(complete(), Some(first.from..date(2026, 12, 19)));
    save_day(next, "2026-12-23T08:39:00.0");
    sync_on(Kind::Daily, next);
    let older = range(date(2026, 6, 1), date(2026, 12, 6));
    imported(conn, Kind::Activities, older).unwrap();
    assert_eq!(complete(), Some(older.from..date(2026, 12, 19)));
    sync_on(Kind::Activities, next);
    assert_eq!(complete(), Some(older.from..next));
}

#[test]
fn an_older_database_publishes_its_activities() {
    let store = store();
    let conn = store.conn();
    first_sync(&store);
    let odd = [
        json!(null),
        json!(-1),
        json!("88.5"),
        json!(61.6),
        json!([]),
        json!(0),
    ];
    let activities = (1..).zip(odd).map(|(id, value)| {
        json!({
            "activityId": id, "startTimeLocal": "2026-12-19 08:00:00", "duration": 60,
            "movingDuration": value, "elevationGain": value, "activityTrainingLoad": value,
            "hrTimeInZone_1": value, "hrTimeInZone_5": value,
        })
    });
    let activities: Vec<_> = activities.chain([json!({ "activityId": 9 })]).collect();
    save(conn, Kind::Activities, &activities).unwrap();
    save(
        conn,
        Kind::Daily,
        &[uploaded(TODAY, "2026-12-20T08:39:00.0")],
    )
    .unwrap();
    synced(conn, Kind::Activities, sync_range(TODAY, None), Some(TODAY)).unwrap();
    let published = || {
        (
            published_activity::all(conn).unwrap(),
            metric::complete(conn, published_activity::COMPLETE).unwrap(),
        )
    };
    let new = published();
    assert_eq!(new.0.len(), 6);
    assert!(new.1.is_some());

    conn.execute_batch("DELETE FROM activity; DELETE FROM metric_complete")
        .unwrap();
    let mut steps = MIGRATIONS.steps.iter();
    let step = steps.find(|step| step.contains("INTO activity"));
    conn.execute_batch(step.unwrap()).unwrap();
    assert_eq!(published(), new);
}

/// Compares the same records in a database of before and in a new one.
fn upgrade(day: Value) {
    let (new, old) = (store(), before(1));
    let all = [
        activity(1, "2026-12-01", "running", 1799.6),
        activity(2, "2026-12-01", "yoga", 3600.0),
        activity(3, "2026-12-02", "running", 59.0),
        json!({ "activityId": 4, "startTimeLocal": "2026-12-01 08:00:00" }),
        json!({ "activityId": 5 }),
    ];
    for store in [&new, &old] {
        save(store.conn(), Kind::Activities, &all).unwrap();
        save(store.conn(), Kind::Daily, std::slice::from_ref(&day)).unwrap();
        first_sync(store);
    }
    old.conn()
        .execute_batch("DELETE FROM daily_metric; DELETE FROM metric_complete")
        .unwrap();
    for step in &MIGRATIONS.steps[1..] {
        old.conn().execute_batch(step).unwrap();
    }
    for key in ["workout", "workout:running", "workout:yoga"] {
        assert_eq!(published(&old, key), published(&new, key));
    }
    for key in Kind::ALL.iter().flat_map(|kind| kind.metrics()) {
        let complete = |store: &Store| metric::complete(store.conn(), key).unwrap();
        assert!(complete(&old).is_some());
        assert_eq!(complete(&old), complete(&new), "{key}");
    }
}

/// Collects all pages of a list that is `lists[n]` at request n and the last one from then on.
fn collect(lists: &[Vec<i64>], cap: usize) -> Result<(Vec<i64>, usize), Failure> {
    collect_from(Paging::default(), lists, cap)
}

fn collect_from(
    mut paging: Paging,
    lists: &[Vec<i64>],
    cap: usize,
) -> Result<(Vec<i64>, usize), Failure> {
    for request in 0.. {
        let list = &lists[request.min(lists.len() - 1)];
        let page = list.iter().skip(paging.start()).take(cap);
        match paging.add(page.map(|id| json!({ "activityId": id })).collect())? {
            Next::Page(next) => paging = next,
            Next::Whole(all) => {
                let ids = all.iter().map(|a| a["activityId"].as_i64().unwrap());
                return Ok((ids.collect(), request + 1));
            }
        }
    }
    unreachable!()
}

#[test]
fn pages_are_collected_whole() {
    let list = |ids: std::ops::Range<i64>| ids.collect::<Vec<_>>();
    assert_eq!(collect(&[vec![]], 100), Ok((vec![], 1)));
    assert_eq!(collect(&[list(0..19)], 100), Ok((list(0..19), 1)));
    assert_eq!(collect(&[list(0..250)], 100), Ok((list(0..250), 4)));
    // Garmin gives less than asked for, and the list ends with a full page.
    assert_eq!(collect(&[list(0..58)], 20), Ok((list(0..58), 4)));

    // One deleted or added between two pages: nothing is skipped or doubled.
    assert_eq!(
        collect(&[list(0..150), list(1..150)], 100).unwrap().0,
        list(1..150)
    );
    assert_eq!(
        collect(&[list(1..150), list(0..150)], 100).unwrap().0,
        list(0..150)
    );
    // Never settles: no endless requests.
    let moving: Vec<_> = (0..50).map(|n| list(n..n + 150)).collect();
    assert_eq!(collect(&moving, 100), Err(Failure::NotAnswering));
}

#[test]
fn a_short_page_is_confirmed_before_anything_is_deleted() {
    let list = |ids: std::ops::Range<i64>| ids.collect::<Vec<_>>();
    let confirm = |seen: Vec<i64>, now: &[i64], cap| {
        let seen = seen.iter().map(|id| json!({ "activityId": id }));
        collect_from(Paging::confirm(seen.collect()), &[now.to_vec()], cap)
    };
    assert_eq!(confirm(list(0..5), &list(0..5), 100), Ok((list(0..5), 1)));
    assert_eq!(confirm(vec![], &[], 100), Ok((vec![], 1)));
    // The first page was cut short.
    assert_eq!(confirm(list(0..5), &list(0..12), 5).unwrap().0, list(0..12));
    assert_eq!(confirm(vec![], &list(0..3), 100).unwrap().0, list(0..3));
}

#[test]
fn a_failure_keeps_what_was_synced() {
    let store = store();
    let conn = store.conn();
    finished(conn, true, 5).unwrap();
    let wait = Failure::TooManyRequests { until: 9 };
    for failure in [Failure::Offline, Failure::NotAnswering, wait] {
        failed(conn, failure).unwrap();
        let status = status(conn, TODAY).unwrap();
        assert_eq!((status.synced_at, status.failure), (Some(5), Some(failure)));
    }
    succeeded(conn).unwrap();
    assert_eq!(status(conn, TODAY).unwrap().failure, None);

    // One kind failed: what works after it does not hide that, only a whole sync does.
    let not_answering = Some(Failure::NotAnswering);
    failed(conn, Failure::NotAnswering).unwrap();
    stuck(conn, Kind::Hrv).unwrap();
    succeeded(conn).unwrap();
    finished(conn, false, 6).unwrap();
    let partly = status(conn, TODAY).unwrap();
    assert_eq!((partly.failure, partly.partly), (not_answering, true));
    failed(conn, Failure::NotAnswering).unwrap();
    assert!(!status(conn, TODAY).unwrap().partly);
    stuck(conn, Kind::Hrv).unwrap();
    unanswered(conn, 6).unwrap();
    assert!(!status(conn, TODAY).unwrap().partly);
    finished(conn, true, 7).unwrap();
    assert_eq!(status(conn, TODAY).unwrap().failure, None);
}

#[test]
fn opening_the_app_does_not_ask_again_when_nothing_was_answered() {
    let store = store();
    let conn = store.conn();
    failed(conn, Failure::NotAnswering).unwrap();
    unanswered(conn, HOUR).unwrap();
    let status = status(conn, TODAY).unwrap();
    let due = |trigger, now| is_due(&status, trigger, now);
    let not_answering = Err(Failure::NotAnswering);
    assert_eq!(due(Trigger::AppOpened, 2 * HOUR), not_answering);
    assert_eq!(due(Trigger::AppOpened, 2 * HOUR + 1), Ok(true));
    assert_eq!(due(Trigger::BackFromConnect, 2 * HOUR), not_answering);
    assert_eq!(due(Trigger::BackFromConnect, 2 * HOUR + 1), Ok(true));
    assert_eq!(due(Trigger::Background, HOUR + 1), Ok(true));
    assert_eq!(due(Trigger::Button, HOUR + 1), Ok(true));
    succeeded(conn).unwrap();
    assert_eq!(super::status(conn, TODAY).unwrap().unanswered_at, None);
}

#[test]
fn a_rejected_key_stays_rejected_through_other_failures() {
    let store = store();
    let conn = store.conn();
    failed(conn, Failure::KeyRejected).unwrap();
    let wait = Failure::TooManyRequests { until: 9 };
    for failure in [Failure::Offline, Failure::NotAnswering, wait] {
        failed(conn, failure).unwrap();
        let status = status(conn, TODAY).unwrap();
        assert_eq!((status.failure, status.key_rejected), (Some(failure), true));
        assert_eq!(is_due(&status, Trigger::Background, 10), Ok(false));
        assert_eq!(is_due(&status, Trigger::AppOpened, 10), Ok(false));
    }
    succeeded(conn).unwrap();
    assert!(!status(conn, TODAY).unwrap().key_rejected);
}

#[test]
fn an_import_keeps_what_garmin_said_about_the_key() {
    let mut phone = store();
    let wait = Failure::TooManyRequests { until: 9 };
    failed(phone.conn(), Failure::KeyRejected).unwrap();
    failed(phone.conn(), wait).unwrap();
    let file = store();
    failed(file.conn(), Failure::Offline).unwrap();
    finished(file.conn(), false, 5).unwrap();

    let key = KeyState::read(&phone).unwrap();
    phone.replace_with(&file).unwrap();
    key.restore(&phone).unwrap();
    let status = status(phone.conn(), TODAY).unwrap();
    assert_eq!((status.failure, status.key_rejected), (Some(wait), true));
    assert_eq!(status.synced_at, Some(5));
}

#[test]
fn the_key_hint_starts_a_week_before_the_end() {
    let hint = |day| key_hint(day, false, TODAY);
    assert_eq!(hint(date(2026, 12, 28)), None);
    assert_eq!(hint(date(2026, 12, 27)), Some(KeyHint::Expires(7)));
    assert_eq!(hint(TODAY), Some(KeyHint::Expires(0)));
    assert_eq!(hint(date(2026, 12, 19)), Some(KeyHint::Expired));
    let rejected = key_hint(date(2027, 6, 1), true, TODAY);
    assert_eq!(rejected, Some(KeyHint::Rejected));
}

fn save_sleep(store: &Store, day: &str, record: Value) {
    let mut record = record;
    record["calendarDate"] = json!(day);
    save(store.conn(), Kind::Sleep, &[record]).unwrap();
}

#[test]
fn the_latest_night_of_seven_days_is_shown() {
    let store = store();
    assert_eq!(last_night(&store, TODAY).unwrap(), None);
    let night = |minutes: i64| json!({ "sleepTimeSeconds": minutes * 60 + 59 });
    save_sleep(&store, "2026-12-13", night(500));
    assert_eq!(last_night(&store, TODAY).unwrap(), None);
    save_sleep(&store, "2026-12-14", night(400));
    save_sleep(&store, "2026-12-18", night(420));
    // Neither a record without sleep nor a day to come is a night.
    save_sleep(&store, "2026-12-19", json!({ "sleepTimeSeconds": 0 }));
    save_sleep(&store, "2026-12-20", json!({ "napTimeSeconds": 1500 }));
    save_sleep(&store, "2026-12-21", night(450));

    let shown = last_night(&store, TODAY).unwrap().unwrap();
    assert_eq!((shown.day, shown.minutes), (date(2026, 12, 18), 420));
    assert_eq!((shown.nap_minutes, shown.deep_minutes), (None, None));
    assert_eq!((shown.times, shown.score), (None, None));
}

#[test]
fn nights_come_in_a_row_with_their_need() {
    let store = store();
    let night =
        |need: Value| json!({ "sleepTimeSeconds": 25_200, "sleepNeed": { "actual": need } });
    for (day, need) in [
        ("2026-12-12", json!(480)),
        ("2026-12-20", json!(470)),
        ("2026-12-13", json!(0)),
        ("2026-12-21", json!(480)),
    ] {
        save_sleep(&store, day, night(need));
    }
    save_sleep(&store, "2026-12-19", json!({ "napTimeSeconds": 1500 }));
    let nights = nights(&store, date(2026, 12, 13), TODAY).unwrap();
    let nights: Vec<_> = nights.iter().map(|n| (n.day, n.needed_minutes)).collect();
    let expected = [(date(2026, 12, 13), None), (TODAY, Some(470))];
    assert_eq!(nights, expected);
}

#[test]
fn an_activity_has_its_heart_rate_only_where_garmin_says_so() {
    let store = store();
    let activity = |id, average: Value, highest: Value| {
        let start = "2026-12-01 18:00:00";
        json!({ "activityId": id, "startTimeLocal": start, "averageHR": average, "maxHR": highest })
    };
    let records = [
        activity(1, json!(157.6), json!("181")),
        activity(2, json!(0), json!(null)),
    ];
    save(store.conn(), Kind::Activities, &records).unwrap();
    let beats = |id| {
        let beats = beats(&store, id).unwrap();
        (beats.average, beats.highest)
    };
    assert_eq!(beats(1), (Some(158), Some(181)));
    assert_eq!((beats(2), beats(3)), ((None, None), (None, None)));
}

#[test]
fn the_week_has_every_day_and_one_scale() {
    let store = store();
    save_sleep(&store, "2026-12-13", json!({ "sleepTimeSeconds": 60_000 }));
    let night = json!({ "sleepTimeSeconds": 21_600, "sleepNeed": { "actual": 480 } });
    save_sleep(&store, "2026-12-14", night);
    save_sleep(&store, "2026-12-20", json!({ "sleepTimeSeconds": 14_400 }));

    let week = week(&store, TODAY).unwrap();
    let days: Vec<_> = week.iter().map(|night| night.day.day()).collect();
    assert_eq!(days, [14, 15, 16, 17, 18, 19, 20]);
    let share = |length: Option<crate::Length>| length.map(|l| l.share);
    assert_eq!(share(week[0].asleep), Some(0.75));
    assert_eq!(share(week[0].needed), Some(1.0));
    assert_eq!((week[1].asleep, week[1].needed), (None, None));
    assert_eq!(share(week[6].asleep), Some(0.5));
    assert_eq!(week[6].needed, None);
}

#[test]
fn a_number_missing_today_is_the_latest_with_its_day() {
    let store = store();
    let conn = store.conn();
    let day = |day: &str, steps: Value, goal: Value, pulse: Value| {
        json!({
            "calendarDate": day,
            "movement": { "steps": { "value": steps, "goal": goal } },
            "heartRate": { "restingValue": pulse },
        })
    };
    let records = [
        day("2026-12-13", json!(1), json!(1), json!(40)),
        day("2026-12-16", json!(3000), json!(6000), json!(52)),
        day("2026-12-18", json!(9000), json!(8000), json!(50)),
        day("2026-12-20", json!(null), json!(9000), json!(0)),
    ];
    save(conn, Kind::Daily, &records).unwrap();

    let shown = numbers(&store, TODAY).unwrap();
    let steps = shown.steps.unwrap();
    assert_eq!((steps.day, steps.value), (date(2026, 12, 18), 9000));
    assert_eq!(
        steps.share,
        Some(1.0),
        "of its own day's goal, at most all of it"
    );
    let pulse = shown.resting_heart_rate;
    assert_eq!(pulse.latest.unwrap().day, date(2026, 12, 18));
    let values = [None, None, Some(52), None, Some(50), None, None];
    assert_eq!(pulse.values, values);
    assert_eq!((pulse.low, pulse.high), (48.0, 54.0));
    assert_eq!(shown.body_battery, None);

    // Two days earlier it was another day's goal.
    let steps = numbers(&store, date(2026, 12, 17)).unwrap().steps.unwrap();
    assert_eq!((steps.value, steps.share), (3000, Some(0.5)));
    // A goal Garmin left out is not made up.
    save(
        conn,
        Kind::Daily,
        &[day("2026-12-20", json!(0), json!(null), json!(null))],
    )
    .unwrap();
    let steps = numbers(&store, TODAY).unwrap().steps.unwrap();
    assert_eq!((steps.value, steps.share), (0, None));
}

#[test]
fn active_calories_compare_with_the_thirty_days_before() {
    let store = store();
    let save_kcal = |day: Date, kcal: i64| {
        let record =
            json!({ "calendarDate": day.to_string(), "calories": { "burnedActive": kcal } });
        save(store.conn(), Kind::Daily, &[record]).unwrap();
    };
    let shown = || more_numbers(&store, TODAY).unwrap().active_kcal.unwrap();
    save_kcal(TODAY, 150);
    assert_eq!(shown().share, None, "nothing to compare with");
    save_kcal(date(2026, 11, 19), 9000);
    assert_eq!(shown().share, None, "too long ago");
    save_kcal(date(2026, 11, 20), 400);
    save_kcal(date(2026, 12, 19), 200);
    // Neither do days without a value or without the watch count, nor does the day itself.
    save_kcal(date(2026, 12, 18), 0);
    assert_eq!((shown().whole, shown().share), (Some(300), Some(0.5)));
}

#[test]
fn nothing_is_only_said_to_be_missing_once_its_kind_was_fetched() {
    let store = store();
    let conn = store.conn();
    let fetched = |today| {
        (
            has_fetched_sleep(&store, today).unwrap(),
            has_fetched_activities(&store, today).unwrap(),
        )
    };
    let two_weeks = sync_range(TODAY, None);
    synced(conn, Kind::Daily, two_weeks, None).unwrap();
    synced(conn, Kind::Activities, two_weeks, None).unwrap();
    // Sleep failed, and older activities are still to come.
    assert_eq!(fetched(TODAY), (false, false));

    synced(conn, Kind::Sleep, two_weeks, None).unwrap();
    assert_eq!(fetched(TODAY), (true, false));
    import(&store, TODAY, usize::MAX);
    assert_eq!(fetched(TODAY), (true, true));
    // The next night is not there yet.
    assert!(!fetched(date(2026, 12, 21)).0);
}
