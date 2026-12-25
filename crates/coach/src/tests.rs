//! Whole questions, with made-up answers in place of Claude's.

use std::collections::VecDeque;

use hugin_store::{Store, metric, setting};
use jiff::civil::{Date, DateTime, Weekday, date};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::ask::INSTRUCTIONS;
use crate::*;

/// A Monday.
const NOW: DateTime = date(2026, 12, 21).at(9, 0, 0, 0);

fn store() -> Store {
    let modules = [metric::MIGRATIONS, setting::MIGRATIONS, MIGRATIONS];
    Store::open_in_memory(&modules).unwrap()
}

fn progress(target: u32, done: u32, planned: u32) -> Progress {
    Progress {
        target: Some(target),
        done: Some(done),
        planned,
        off: None,
        lacks_planned: false,
        lacks_done: false,
    }
}

fn run(day: Date, minutes: u32, distance: u32, climb: Option<u32>) -> Activity {
    Activity {
        day,
        sport: Some("trail_running".to_owned()),
        kind: Kind::Run,
        load: None,
        sizes: Sizes {
            minutes: Some(minutes),
            distance: Some(distance),
            climb,
        },
    }
}

fn week(monday: Date) -> WeekFacts {
    WeekFacts {
        monday,
        phase: None,
        note: None,
        is_key: false,
        is_lighter: false,
        typical_week: None,
        totals: None,
        done: None,
        easy_share: None,
        hints: Vec::new(),
        workouts: Vec::new(),
        extra: Vec::new(),
    }
}

fn day(day: Date) -> Day {
    Day {
        day,
        morning: None,
        evening: None,
        signal: None,
        kcal: None,
        kcal_target: None,
        is_log_incomplete: false,
        is_fasted: false,
        habits: Vec::new(),
        marks: Vec::new(),
    }
}

fn bare(now: DateTime) -> Facts {
    Facts {
        now,
        past: Past {
            weeks: vec![week(date(2026, 12, 14)), week(date(2026, 12, 21))],
            days: vec![day(date(2026, 12, 20)), day(date(2026, 12, 21))],
            weight: None,
        },
        dates: Vec::new(),
        typical_weeks: Vec::new(),
        adapting: None,
        load: None,
        goal: None,
        training_calories: None,
        to_avoid: Vec::new(),
    }
}

fn ask_about(store: &Store, conversation: Option<&str>, text: &str) -> String {
    let new = New {
        conversation,
        text,
        is_review: true,
        now: NOW,
    };
    start(store, Uuid::now_v7, 1, new).unwrap()
}

fn prepared(store: &Store, conversation: &str, facts: &Facts) -> Asked {
    let attempt = begin(store, Uuid::now_v7(), 2, conversation).unwrap();
    prepare(store, &attempt.unwrap(), facts, &[])
        .unwrap()
        .unwrap()
}

/// Asks with `replies` as what Claude sends, and returns the requests too.
fn exchange(asked: &Asked, replies: Vec<Value>) -> (Result<Answer, Failure<&str>>, Vec<Value>) {
    let mut replies = VecDeque::from(replies);
    let mut requests = Vec::new();
    let answer = ask(
        asked,
        |request| {
            requests.push(request);
            replies.pop_front().ok_or("offline")
        },
        |period| Ok(format!("{} to {}", period.from, period.to)),
        // Only weeks can change.
        |changes| {
            let is_week = changes.iter().all(|change| change.item == "week");
            let checked = Checked {
                shown: "shown".to_owned(),
                basis: "basis".to_owned(),
            };
            Ok(is_week.then_some(checked).ok_or("no week".to_owned()))
        },
        || Ok(true),
    );
    (answer, requests)
}

fn says(text: &str) -> Value {
    proposes(text, json!([]))
}

fn proposes(text: &str, lines: Value) -> Value {
    let answer = json!({"answer": text, "page_lines": lines});
    json!({"stop_reason": "end_turn", "content": [
        {"type": "thinking", "thinking": "", "signature": text},
        {"type": "text", "text": answer.to_string()},
    ]})
}

fn calls(name: &str, inputs: &[Value]) -> Value {
    let calls = inputs.iter().enumerate();
    let calls = calls.map(|(i, input)| {
        json!({"type": "tool_use", "id": format!("call{i}"), "name": name, "input": input})
    });
    json!({"stop_reason": "tool_use", "content": calls.collect::<Vec<_>>()})
}

fn answered(store: &Store, asked: &Asked, reply: Value) {
    let (answer, _) = exchange(asked, vec![reply]);
    finish(store, Uuid::now_v7, 3, asked, &answer.unwrap()).unwrap();
}

/// The texts of the last message of a request.
fn last_texts(request: &Value) -> Vec<&str> {
    let last = request["messages"].as_array().unwrap().last().unwrap();
    let blocks = last["content"].as_array().unwrap().iter();
    blocks
        .map(|block| block["text"].as_str().unwrap())
        .collect()
}

fn state(store: &Store, id: &str) -> State {
    let conversation = conversation(store, id).unwrap().unwrap();
    conversation.exchanges.last().unwrap().state.clone()
}

#[test]
fn a_question_comes_with_the_data_and_its_sums() {
    let store = store();
    let mut facts = bare(NOW);
    let mut first = week(date(2026, 12, 7));
    let other = |sport: &str, kind, climb| Activity {
        sport: Some(sport.to_owned()),
        kind,
        load: Some(95.4),
        ..run(date(2026, 12, 10), 300, 40_000, Some(climb))
    };
    first.extra = vec![
        run(date(2026, 12, 9), 60, 10_040, Some(200)),
        other("resort_skiing", Kind::Other, 4000),
        other("cycling", Kind::Bike, 500),
    ];
    first.done = Some(Done {
        minutes: Some(60),
        distance: Some(10_040),
        climb: None,
        load: None,
    });
    let mut second = week(date(2026, 12, 14));
    second.totals = Some(Totals {
        is_known: true,
        minutes: Progress {
            off: Some(5),
            ..progress(200, 100, 105)
        },
        climb: Progress {
            off: Some(-100),
            lacks_planned: true,
            ..progress(400, 300, 0)
        },
        longest: progress(20_000, 15_000, 18_000),
        distance: Progress {
            target: None,
            ..progress(0, 15_000, 14_000)
        },
    });
    second.done = Some(Done {
        minutes: Some(100),
        distance: Some(15_000),
        climb: Some(300),
        load: Some(80.4),
    });
    second.workouts = vec![
        Workout {
            day: date(2026, 12, 15),
            kind: Kind::Run,
            is_hard: true,
            sizes: Sizes {
                minutes: Some(105),
                ..Sizes::default()
            },
            planned: None,
            is_by_hand: true,
            note: Some("6 x \"4\" min\nuphill".to_owned()),
            outcome: Some(Outcome::Done {
                activity: Some(run(date(2026, 12, 15), 100, 15_000, Some(300))),
                is_shorter: false,
                is_faster: false,
            }),
        },
        Workout {
            day: date(2026, 12, 18),
            kind: Kind::Strength,
            is_hard: false,
            sizes: Sizes::default(),
            planned: Some((
                true,
                Sizes {
                    minutes: Some(30),
                    ..Sizes::default()
                },
            )),
            is_by_hand: false,
            note: None,
            outcome: Some(Outcome::NotDone),
        },
    ];
    second.typical_week = Some("Build".to_owned());
    let mut third = week(date(2026, 12, 21));
    third.typical_week = second.typical_week.clone();
    third.workouts = vec![Workout {
        day: date(2026, 12, 24),
        outcome: Some(Outcome::Ahead),
        ..second.workouts[0].clone()
    }];
    facts.typical_weeks = vec![TypicalWeek {
        name: "Build".to_owned(),
        is_usual: true,
        workouts: vec![TypicalWorkout {
            weekday: Weekday::Sunday,
            kind: Kind::Run,
            is_hard: false,
            is_long: true,
            sizes: Sizes {
                minutes: Some(90),
                ..Sizes::default()
            },
            note: None,
        }],
    }];
    let unknown = week(date(2026, 11, 30));
    let totals = second.totals;
    facts.past.weeks = vec![unknown, first, second, third];
    for (day, minutes) in [(19, 480.0), (20, 420.0)] {
        let day = date(2026, 12, day);
        metric::publish(store.conn(), day, metric::SLEEP_MINUTES, Some(minutes)).unwrap();
    }
    let kcal = |of, kcal, is_log_incomplete| Day {
        kcal: Some(kcal),
        is_log_incomplete,
        ..day(of)
    };
    let habit = |id: &str, is_done, times_a_week| Habit {
        id: id.to_owned(),
        name: "Read".to_owned(),
        is_done,
        times_a_week,
    };
    let mark = |id: &str, times| Mark {
        id: id.to_owned(),
        name: "Snacks".to_owned(),
        times,
    };
    facts.to_avoid = vec![ToAvoid {
        name: "Snacks".to_owned(),
        goal: AvoidGoal::FreeDays(5),
        this_week: AvoidWeek::Used { used: 1, limit: 2 },
        streak: 3,
        days_since: Some(2),
    }];
    facts.past.days = vec![
        Day {
            habits: vec![habit("a", true, None), habit("b", true, Some(3))],
            marks: vec![mark("c", 2), mark("d", 0)],
            ..kcal(date(2026, 12, 18), 2000.0, false)
        },
        Day {
            habits: vec![habit("a", false, None)],
            marks: vec![mark("c", 0), mark("d", 1)],
            ..kcal(date(2026, 12, 19), 3000.0, false)
        },
        kcal(date(2026, 12, 20), 100.0, true),
        kcal(date(2026, 12, 21), 300.0, false),
    ];
    facts.adapting = Some(Adapting {
        missed: vec![(
            date(2026, 12, 20),
            Amount {
                minutes: 40,
                climb: 50,
            },
        )],
        held_back: vec![HoldBack::Signal, HoldBack::Pain],
        signal: Some((Level::Red, date(2026, 12, 21))),
        ..Adapting::default()
    });
    // One week has only km, one has a run with its time as well and one without its km, and in one a
    // run is marked as done that has no time.
    let lacks = |lacks_planned, lacks_done, progress| Progress {
        lacks_planned,
        lacks_done,
        ..progress
    };
    for (day, minutes, off, distance) in [
        (0_i32, lacks(true, false, progress(300, 60, 0)), -240, false),
        (7, lacks(true, false, progress(300, 60, 60)), -180, true),
        (14, lacks(false, true, progress(300, 60, 250)), 10, false),
    ] {
        let mut ahead = week(date(2026, 12, 28).saturating_add(jiff::ToSpan::days(day)));
        ahead.totals = totals.map(|totals| Totals {
            minutes: Progress {
                off: Some(off),
                ..minutes
            },
            distance: lacks(distance, false, totals.distance),
            ..totals
        });
        facts.past.weeks.push(ahead);
    }
    let id = ask_about(&store, None, " How was it? ");
    let asked = prepared(&store, &id, &facts);
    let (_, requests) = exchange(&asked, vec![says("Fine.")]);
    let text = last_texts(&requests[0]).join("\n");
    for part in [
        "On foot: 1 h done, target 5 h (20 % done), the runs and hikes still planned have no time\n\
         Distance on foot: 15 km done, 14 km still planned, no target\nClimbing",
        "On foot: 1 h done, 1 h still planned, target 5 h (20 % done), some of the runs and hikes \
         still planned have no time\nDistance on foot: 15 km done, 14 km still planned, no target, \
         some of the runs and hikes still planned have no distance\n",
        "On foot: at least 1 h done, 4 h 10 still planned, target 5 h, in all at least 10 min more \
         than the target, some of what was done has no time\nDistance on foot: 15 km",
        "On foot: 1 h 40 done, 1 h 45 still planned, target 3 h 20 (50 % done), in all 5 min \
         more than the target",
        "Climbing: 300 m done, target 400 m (75 % done), in all up to 100 m less than the target",
        "Longest day: 15 km done, 18 km still planned on one day, with what is done on it, target \
         20 km (75 % done)",
        "Also: distance done on foot 15 km; Garmin training load 80",
        "- Tue 15 Dec hard run, 1 h 45, \"6 x '4' min uphill\": done, 1 h 40, 15 km, 300 m of climbing",
        "- Fri 18 Dec strength, changed, first planned: hard, 30 min: NOT DONE",
        "- Wed 9 Dec not planned: trail running, 1 h, 10 km, 200 m of climbing",
        "- Thu 10 Dec not planned: resort skiing, 5 h, 40 km, training load 95\n",
        "cycling, 5 h, 40 km, 500 m of climbing, which does not count as climbing done, training \
         load 95",
        // 160 minutes and 25.04 km, and the climbing of only one week.
        "The 3 past weeks together, each value of the weeks in which it is known: on foot 2 h 40, \
         on average 1 h 20 a week (2 weeks); distance on foot 25 km, on average 12.5 km a week (2 \
         weeks).",
        "# Typical weeks\n## \"Build\", the usual week\n- Sunday: easy run, the long one, 1 h 30",
        "## Week from Mon 21 Dec 2026, this week, not over yet, not in the plan, filled from the \
         typical week \"Build\"",
        "- Thu 24 Dec hard run, 1 h 45, \"6 x '4' min uphill\", set by hand",
        "Missing of easy workouts: 40 min, 50 m of climbing on Sun 20 Dec.",
        "Nothing more is added for now, because of the last morning signal and noticeable pain in \
         the last morning check-in.\nLast morning signal: red, of Mon 21 Dec.",
        "- Sun 20 Dec: slept 7 h; ate 100 kcal, log incomplete",
        "ate 300 kcal so far",
        "- All of these days: slept 7 h 30 (2 nights); ate 2500 kcal (2 days); habits done: \"Read\" 1 of 2 days, \"Read\" 1 of 1 days \
         (any 3 a week wanted); habits to avoid happened: \"Snacks\" on 1 of 2 days, 2 times in all, \"Snacks\" on 1 of 2 days",
        "- Fri 18 Dec: ate 2000 kcal; habits to avoid that happened: \"Snacks\" 2 times",
        "# Habits to avoid\n- \"Snacks\": goal at least 5 days a week without it; this week 1 days with it up to \
         today, the goal allows 2; weeks in a row that reached the goal: 3; last happened 2 days ago",
        "# Now\nMonday 21 December 2026, 09:00\n# Question\nHow was it?",
    ] {
        assert!(text.contains(part), "{part}\n\nis not in\n\n{text}");
    }
}

#[test]
fn what_is_missing_is_said() {
    let store = store();
    let id = ask_about(&store, None, "How was it?");
    let asked = prepared(&store, &id, &bare(NOW));
    let (_, requests) = exchange(&asked, Vec::new());
    let text = last_texts(&requests[0]).join("\n");
    for part in [
        "# Page about the person\nIt is empty.",
        "# Key dates\nNone.",
        "Nothing is recorded of what was done.",
        "There is no plan with weeks.",
        "There is no sleep, HRV or heart rate for any of these days.",
        "There is no check-in for any of these days.",
        "Nothing was logged as eaten on any of these days.",
        "No weight was ever entered.",
        "There is no goal for weight or calories.",
    ] {
        assert!(text.contains(part), "{part}\n\nis not in\n\n{text}");
    }
}

#[test]
fn claude_knows_the_calories_for_training() {
    let store = store();
    let id = ask_about(&store, None, "How much can I eat?");
    let days = vec![(date(2026, 12, 24), 820), (date(2026, 12, 26), -90)];
    for (follows, told) in [
        (
            true,
            "On top of it for training this week, as the person wants: ",
        ),
        (
            false,
            "the person has not said yet whether calories should follow training: ",
        ),
    ] {
        let facts = Facts {
            training_calories: Some(TrainingCalories {
                follows,
                days: days.clone(),
            }),
            ..bare(NOW)
        };
        let (_, requests) = exchange(&prepared(&store, &id, &facts), Vec::new());
        let told = format!("{told}Thu 24 Dec +820 kcal, Sat 26 Dec -90 kcal.");
        assert!(last_texts(&requests[0]).join("\n").contains(&told));
    }
}

#[test]
fn a_conversation_only_grows() {
    let store = store();
    let id = ask_about(&store, None, "First?");
    let asked = prepared(&store, &id, &bare(NOW));
    let (_, first) = exchange(&asked, vec![says("One.")]);
    answered(&store, &asked, says("One."));

    set_about(&store, "Likes trails").unwrap();
    // As after an update of the app.
    store
        .conn()
        .execute("UPDATE coach_conversation SET instructions = 'Old'", ())
        .unwrap();
    assert_eq!(ask_about(&store, Some(&id), "Second?"), id);
    let asked = prepared(&store, &id, &bare(NOW));
    let (_, second) = exchange(&asked, vec![says("Two.")]);
    let (first, second) = (&first[0], &second[0]);

    assert_eq!(first["system"], INSTRUCTIONS);
    assert_eq!(second["system"], "Old");
    assert_eq!(first["tools"], second["tools"]);
    assert_eq!(first["output_config"], second["output_config"]);
    assert_eq!(first["model"], Value::Null);
    let mut sent = first["messages"][0].clone();
    for block in sent["content"].as_array_mut().unwrap() {
        block.as_object_mut().unwrap().remove("cache_control");
    }
    assert_eq!(second["messages"][0], sent);
    assert_eq!(second["messages"][1]["content"], says("One.")["content"]);
    // Only what changed comes again.
    assert_eq!(
        last_texts(second),
        [
            "# Page about the person\nLikes trails",
            "# Now\nMonday 21 December 2026, 09:00",
            "# Question\nSecond?",
        ]
    );
}

#[test]
fn older_days_are_looked_up() {
    let store = store();
    let id = ask_about(&store, None, "And in May?");
    let asked = prepared(&store, &id, &bare(NOW));
    let may = json!({"from": "2026-05-01", "to": "2026-05-31"});
    let wrong = json!({"from": "May", "to": "2026-05-31"});
    let look = calls("look_up_period", &[may.clone(), wrong]);
    let (answer, requests) = exchange(&asked, vec![look.clone(), says("More.")]);
    let messages = requests[1]["messages"].as_array().unwrap();
    assert_eq!(messages[1]["content"], look["content"]);
    let results = &messages[2]["content"];
    assert_eq!(
        results[0],
        json!({
            "type": "tool_result", "tool_use_id": "call0", "is_error": false,
            "content": "2026-05-01 to 2026-05-31",
        })
    );
    assert_eq!(results[1]["is_error"], true);
    finish(&store, Uuid::now_v7, 3, &asked, &answer.unwrap()).unwrap();
    let looked_up = vec![Period {
        from: date(2026, 5, 1),
        to: date(2026, 5, 31),
    }];
    assert_eq!(
        state(&store, &id),
        State::Answered {
            text: "More.".to_owned(),
            looked_up,
            proposals: Vec::new(),
            cards: Vec::new(),
        }
    );

    // At most four periods. Then it has to answer, and gives up in the end.
    ask_about(&store, Some(&id), "And before?");
    let asked = prepared(&store, &id, &bare(NOW));
    let many = calls("look_up_period", &vec![may; 5]);
    let (answer, requests) = exchange(&asked, vec![many; 9]);
    assert_eq!(answer.unwrap_err(), Failure::Unusable);
    assert_eq!(requests.len(), 7);
    let results = &requests[1]["messages"].as_array().unwrap().last().unwrap()["content"];
    let results = results.as_array().unwrap().iter();
    let results: Vec<_> = results
        .map(|r| {
            let is_last = r["content"].as_str().unwrap().contains("the last look-up");
            (r["is_error"] == true, is_last)
        })
        .collect();
    let looked_up = (false, false);
    assert_eq!(
        results,
        [looked_up, looked_up, looked_up, (false, true), (true, true)]
    );
}

#[test]
fn a_malformed_answer_is_asked_for_once_more() {
    let store = store();
    let id = ask_about(&store, None, "How was it?");
    let asked = prepared(&store, &id, &bare(NOW));
    let malformed = json!({"stop_reason": "schema_enforcement_failed", "content": []});
    let (answer, requests) = exchange(&asked, vec![malformed.clone(), says("Fine.")]);
    assert_eq!(requests[0], requests[1]);
    let answer = answer.unwrap();
    assert_eq!((&*answer.text, answer.messages.len()), ("Fine.", 2));
    let (answer, requests) = exchange(&asked, vec![malformed.clone(), says(" "), says("Fine.")]);
    assert_eq!(answer.unwrap_err(), Failure::Unusable);
    assert_eq!(requests.len(), 2);
}

#[test]
fn a_wrong_line_is_corrected_once() {
    let store = store();
    set_about(&store, "Knee hurts").unwrap();
    let id = ask_about(&store, None, "My knee is fine again.");
    let asked = prepared(&store, &id, &bare(NOW));
    let wrong = json!({"line": "Knee is fine", "replaces": "Knee"});
    let right = json!({"line": "Knee is fine", "replaces": "Knee hurts"});
    let early = json!({"line": "Runs early", "replaces": null});
    let first = proposes("Good.", json!([wrong, early]));
    let lines = |answer: &Answer| {
        let lines = answer.lines.iter().map(|line| line.line.clone());
        (answer.text.clone(), lines.collect::<Vec<_>>())
    };
    let expected = |text: &str, all: &[&str]| {
        let all = all.iter().map(|line| (*line).to_owned());
        (text.to_owned(), all.collect::<Vec<_>>())
    };

    let second = proposes("Great.", json!([right]));
    let (answer, requests) = exchange(&asked, vec![first.clone(), second]);
    let answer = answer.unwrap();
    assert_eq!(lines(&answer), expected("Great.", &["Knee is fine"]));
    assert_eq!(answer.messages.len(), 4);
    assert!(last_texts(&requests[1])[0].contains("- \"Knee is fine\": the page has no line"));

    // Still wrong, or nothing at all: what is right of it holds.
    let (answer, requests) = exchange(&asked, vec![first.clone(), first.clone()]);
    assert_eq!(lines(&answer.unwrap()), expected("Good.", &["Runs early"]));
    assert_eq!(requests.len(), 2);
    let (answer, _) = exchange(&asked, vec![first]);
    let answer = answer.unwrap();
    assert_eq!(lines(&answer), expected("Good.", &["Runs early"]));
    assert_eq!(answer.messages.len(), 2);
}

#[test]
fn a_conversation_that_has_grown_is_long() {
    let store = store();
    let id = ask_about(&store, None, "First?");
    let is_long = || conversation(&store, &id).unwrap().unwrap().is_long;
    assert!(!is_long());
    let asked = prepared(&store, &id, &bare(NOW));
    let sent = exchange(&asked, Vec::new()).1[0]["messages"][0]
        .to_string()
        .len();
    answered(&store, &asked, says(&"x".repeat(sent / 2)));
    assert!(!is_long());
    ask_about(&store, Some(&id), "Second?");
    let asked = prepared(&store, &id, &bare(NOW));
    answered(&store, &asked, says(&"x".repeat(sent / 2)));
    assert!(is_long());
}

#[test]
fn without_an_answer_the_question_stays() {
    let store = store();
    let id = ask_about(&store, None, "How was it?");
    let stopped = |reason: &str| json!({"stop_reason": reason, "content": says("Half")["content"]});
    for (replies, failure) in [
        (vec![stopped("refusal")], Failure::Refused),
        (vec![stopped("max_tokens")], Failure::CutOff),
        (vec![json!({})], Failure::Unusable),
        (Vec::new(), Failure::Other("offline")),
    ] {
        let asked = prepared(&store, &id, &bare(NOW));
        assert_eq!(state(&store, &id), State::Open { is_asked: true });
        assert_eq!(exchange(&asked, replies).0.unwrap_err(), failure);
        give_up(&store, &asked.attempt).unwrap();
        assert_eq!(state(&store, &id), State::Open { is_asked: false });
    }
    assert!(is_review_due(&store, NOW).unwrap());
    let asked = prepared(&store, &id, &bare(NOW));
    answered(&store, &asked, says("Fine."));
    assert!(matches!(state(&store, &id), State::Answered { .. }));
    assert!(!is_review_due(&store, NOW).unwrap());
    assert!(begin(&store, Uuid::now_v7(), 4, &id).unwrap().is_none());
}

#[test]
fn an_answer_nobody_waits_for_is_dropped() {
    let store = store();
    let id = ask_about(&store, None, "First?");
    // While its facts are gathered.
    let attempt = begin(&store, Uuid::now_v7(), 2, &id).unwrap().unwrap();
    cancel(&store, &id).unwrap();
    assert!(
        prepare(&store, &attempt, &bare(NOW), &[])
            .unwrap()
            .is_none()
    );

    let cancelled = prepared(&store, &id, &bare(NOW));
    cancel(&store, &id).unwrap();
    assert!(!cancelled.attempt.is_wanted(&store).unwrap());
    let answer: Result<Answer, Failure<&str>> = ask(
        &cancelled,
        |_| panic!("nothing is sent"),
        |_| Err(""),
        |_| Err(""),
        || Ok(false),
    );
    assert_eq!(answer.unwrap_err(), Failure::Cancelled);
    answered(&store, &cancelled, says("Late."));
    assert_eq!(state(&store, &id), State::Open { is_asked: false });

    // Another question takes its place, and giving up the old one does not touch it.
    ask_about(&store, Some(&id), "Second?");
    let asked = prepared(&store, &id, &bare(NOW));
    give_up(&store, &cancelled.attempt).unwrap();
    assert!(asked.attempt.is_wanted(&store).unwrap());
    let exchanges = conversation(&store, &id).unwrap().unwrap().exchanges;
    assert_eq!(exchanges.len(), 1);
    assert_eq!(exchanges[0].question, "Second?");

    // What it costs still counts.
    delete(&store, 5, &id).unwrap();
    add_cost(&store, &id, 0.1).unwrap();
    answered(&store, &asked, says("Late."));
    assert_eq!(conversation(&store, &id).unwrap(), None);
    assert!(conversations(&store).unwrap().is_empty());
    let left = "SELECT count(*) FROM coach_question";
    let left: u32 = store.conn().query_row(left, (), |row| row.get(0)).unwrap();
    assert_eq!(left, 0);
}

#[test]
fn the_chat_opens_where_it_was_left() {
    let store = store();
    const HOUR: i64 = 60 * 60 * 1000;
    let to_open = |now, review| to_open(&store, now, review).unwrap();
    assert_eq!(to_open(1, None), None);
    let id = Some(ask_about(&store, None, "How was it?"));
    // An open question waits however long it takes, also when the review is tapped again.
    assert_eq!(to_open(HOUR * 24, None), id);
    assert_eq!(to_open(1, Some(NOW)), id);
    let next_week = date(2026, 12, 28).at(9, 0, 0, 0);
    assert_eq!(to_open(1, Some(next_week)), None);
    let asked = prepared(&store, id.as_deref().unwrap(), &bare(NOW));
    answered(&store, &asked, says("Fine."));
    assert_eq!(to_open(HOUR * 24, None), id);
    see(&store, id.as_deref().unwrap()).unwrap();
    // It was answered at 3.
    assert_eq!(to_open(HOUR + 2, None), id);
    assert_eq!(to_open(HOUR + 3, None), None);
    assert_eq!(to_open(4, Some(NOW)), None);
}

#[test]
fn an_answer_or_failure_is_new_until_it_is_seen() {
    let store = store();
    let new = || {
        let rows = conversations(&store).unwrap().into_iter();
        let new: Vec<_> = rows.filter(|row| row.is_new).map(|row| row.id).collect();
        assert_eq!(has_new(&store).unwrap(), !new.is_empty());
        new
    };
    let answers = ask_about(&store, None, "How was it?");
    let fails = ask_about(&store, None, "And next week?");
    let cancelled = ask_about(&store, None, "What else?");
    let [one, other, last] =
        [&answers, &fails, &cancelled].map(|id| prepared(&store, id, &bare(NOW)));
    assert!(new().is_empty());
    cancel(&store, &cancelled).unwrap();
    give_up(&store, &last.attempt).unwrap();
    assert!(new().is_empty());
    give_up(&store, &other.attempt).unwrap();
    answered(&store, &one, says("Fine."));
    assert_eq!(new().len(), 2);
    see(&store, &answers).unwrap();
    assert_eq!(new(), std::slice::from_ref(&fails));
    delete(&store, 5, &fails).unwrap();
    assert!(new().is_empty());
}

#[test]
fn a_line_for_the_page_waits_for_the_user() {
    let store = store();
    set_about(&store, "Likes trails\nKnee hurts").unwrap();
    let id = ask_about(&store, None, "My knee is fine again, and I run early.");
    let asked = prepared(&store, &id, &bare(NOW));
    let lines = json!([
        {"line": "Knee is fine", "replaces": "Knee hurts"},
        {"line": "Likes trails", "replaces": null},
        {"line": "Knee is fine", "replaces": null},
        {"line": "Runs early", "replaces": null},
        {"line": "One too many", "replaces": null},
    ]);
    answered(&store, &asked, proposes("Good.", lines));
    let proposals = || match state(&store, &id) {
        State::Answered { proposals, .. } => proposals,
        State::Open { .. } => panic!("it is answered"),
    };
    let decisions = || proposals().iter().map(|p| p.decision).collect::<Vec<_>>();
    assert_eq!(decisions(), [Decision::Open, Decision::Open]);
    assert_eq!(about(&store).unwrap(), "Likes trails\nKnee hurts");

    let ids: Vec<_> = proposals().into_iter().map(|p| p.id).collect();
    set_about(&store, "Likes trails\nRuns early").unwrap();
    assert_eq!(decisions(), [Decision::Outdated, Decision::Outdated]);
    let gone = accept(&store, 4, &ids[0]);
    assert!(matches!(gone, Err(CoachError::ProposalOutdated)));
    set_about(&store, "Knee hurts\nLikes trails").unwrap();
    accept(&store, 4, &ids[0]).unwrap();
    decline(&store, 4, &ids[1]).unwrap();
    // What is decided stays so.
    accept(&store, 5, &ids[1]).unwrap();
    assert_eq!(about(&store).unwrap(), "Knee is fine\nLikes trails");
    assert_eq!(decisions(), [Decision::Accepted, Decision::Declined]);

    ask_about(&store, Some(&id), "Thanks. And now?");
    let asked = prepared(&store, &id, &bare(NOW));
    let (_, requests) = exchange(&asked, Vec::new());
    let told = "- \"Knee is fine\": accepted\n- \"Runs early\": declined, do not propose it again";
    assert!(last_texts(&requests[0]).join("\n").contains(told));

    let fits = "x".repeat(MOST_ABOUT as usize);
    set_about(&store, &fits).unwrap();
    let too_long = set_about(&store, &(fits + "x"));
    assert!(matches!(too_long, Err(CoachError::AboutTooLong { .. })));
}

fn offers(text: &str, cards: &[Value]) -> Value {
    let answer = json!({"answer": text, "cards": cards, "page_lines": []});
    json!({"stop_reason": "end_turn", "content": [{"type": "text", "text": answer.to_string()}]})
}

fn a_card(reason: &str, item: &str) -> Value {
    json!({"reason": reason, "changes": [{
        "item": item, "action": "change", "day": "2026-12-28", "name": "", "number": 1,
        "values": [{"field": "minutes", "value": "360"}],
    }]})
}

fn cards(store: &Store, id: &str) -> Vec<Card> {
    match state(store, id) {
        State::Answered { cards, .. } => cards,
        State::Open { .. } => panic!("it is answered"),
    }
}

#[test]
fn a_wrong_card_is_corrected_once() {
    let store = store();
    let id = ask_about(&store, None, "Less time.");
    let asked = prepared(&store, &id, &bare(NOW));
    let reasons = |answer: Answer| -> Vec<_> {
        let cards = answer.cards.into_iter();
        cards.map(|card| card.draft.reason).collect()
    };
    let many: Vec<_> = ["A", "B", "C", "D"].map(|r| a_card(r, "week")).into();
    let first = offers("So.", &[a_card("Good", "week"), a_card("Bad", "habit")]);
    let (answer, requests) = exchange(&asked, vec![first.clone(), offers("Now.", &many)]);
    let sent_back = last_texts(&requests[1])[0];
    assert!(sent_back.contains("These cards are wrong:\n- \"Bad\": no week\n"));
    assert!(!sent_back.contains("page_lines"));
    // Too many are wrong too, but it is not sent back again.
    assert_eq!(reasons(answer.unwrap()), ["A", "B", "C"]);
    let (answer, _) = exchange(&asked, vec![first]);
    assert_eq!(reasons(answer.unwrap()), ["Good"]);

    let nothing = json!({"reason": "Nothing", "changes": []});
    let mut mixed = a_card("Both", "week");
    let goal = a_card("", "calorie_goal")["changes"][0].clone();
    mixed["changes"].as_array_mut().unwrap().push(goal);
    for wrong in [
        mixed,
        nothing,
        a_card(" ", "week"),
        a_card("Two\nlines", "week"),
    ] {
        let (answer, requests) = exchange(&asked, vec![offers("So.", &[wrong])]);
        assert_eq!((reasons(answer.unwrap()).len(), requests.len()), (0, 2));
    }
}

#[test]
fn only_what_the_user_saw_is_accepted() {
    let store = store();
    let id = ask_about(&store, None, "Less time.");
    let asked = prepared(&store, &id, &bare(NOW));
    answered(&store, &asked, offers("So.", &[a_card("Shorter", "week")]));
    let card = cards(&store, &id).remove(0);
    let now = |shown: &str, basis: &str| Checked {
        shown: shown.to_owned(),
        basis: basis.to_owned(),
    };
    let basis = card.checked.basis.clone();
    assert_eq!(card.fit(Some(&now("6 h", &basis)), "6 h"), Fit::Yes);
    // What follows from it is different by now.
    assert_eq!(card.fit(Some(&now("5 h", &basis)), "6 h"), Fit::Changed);
    // What it changes is, though it would do the same.
    assert_eq!(card.fit(Some(&now("6 h", "other")), "6 h"), Fit::Outdated);
    assert_eq!(card.fit(None, "6 h"), Fit::Outdated);
}

#[test]
fn claude_learns_what_became_of_its_cards() {
    let store = store();
    let id = ask_about(&store, None, "Less time.");
    let asked = prepared(&store, &id, &bare(NOW));
    let three = ["Shorter", "Easier", "Earlier"].map(|reason| a_card(reason, "week"));
    answered(&store, &asked, offers("So.", &three));
    let all = cards(&store, &id);
    assert_eq!(all[0].changes[0].values[0].1, "360");
    assert_eq!(
        (&*all[0].reason, &all[0].verdict),
        ("Shorter", &Verdict::Open)
    );

    let told = |outdated: &[String]| {
        ask_about(&store, Some(&id), "And now?");
        let attempt = begin(&store, Uuid::now_v7(), 4, &id).unwrap().unwrap();
        let asked = prepare(&store, &attempt, &bare(NOW), outdated);
        let (_, requests) = exchange(&asked.unwrap().unwrap(), Vec::new());
        assert_eq!(
            requests[0]["messages"][1]["content"],
            offers("So.", &three)["content"]
        );
        last_texts(&requests[0]).join("\n")
    };
    take_back_card(&store, 4, &all[0].id).unwrap();
    accept_card(&store, 4, &all[0].id, "now", "undo").unwrap();
    decline_card(&store, 4, &all[1].id).unwrap();
    // What is decided stays so.
    decline_card(&store, 5, &all[0].id).unwrap();
    accept_card(&store, 5, &all[1].id, "later", "undo").unwrap();
    let accepted = card(&store, &all[0].id).unwrap().unwrap();
    assert_eq!(accepted.checked.shown, "now");
    let undo = "undo".to_owned();
    assert_eq!(accepted.verdict, Verdict::Accepted { undo });
    let text = told(&[all[2].id.clone()]);
    for part in [
        "- \"Shorter\": accepted, the",
        "- \"Easier\": declined",
        "- \"Earlier\": not decided, and no longer possible",
    ] {
        assert!(text.contains(part), "{part}\n\nis not in\n\n{text}");
    }
    take_back_card(&store, 6, &all[0].id).unwrap();
    accept_card(&store, 7, &all[0].id, "again", "undo").unwrap();
    let text = told(&[]);
    assert!(
        text.contains("- \"Shorter\": accepted and then taken back"),
        "{text}"
    );
    assert!(
        text.contains("- \"Earlier\": not decided, the person can"),
        "{text}"
    );

    delete(&store, 8, &id).unwrap();
    assert_eq!(card(&store, &all[0].id).unwrap(), None);
}

#[test]
fn claude_is_told_which_day_it_is_after_midnight() {
    let night = date(2027, 1, 1);
    for (hour, expected) in [
        (
            3,
            "Friday 1 January 2027, 03:00. The day before goes on until 4:00, so today is still \
             Thursday 31 December 2026.",
        ),
        (4, "Friday 1 January 2027, 04:00"),
    ] {
        assert_eq!(crate::text::time(night.at(hour, 0, 0, 0)), expected);
    }
}
