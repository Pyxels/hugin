//! Saving a check-in, one answer at a time. Changing a day later is the same.

use hugin_store::Store;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, ToSql};
use uuid::Uuid;

use crate::signal::has_night;
use crate::tag::{Tag, chosen};
use crate::{CheckInError, Part, Step};

/// The places offered before any was entered.
const PLACES: [&str; 8] = [
    "Foot", "Ankle", "Shin", "Calf", "Knee", "Thigh", "Hip", "Back",
];

/// How many places are offered.
const OFFERED_PLACES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pain {
    None,
    Minor,
    Noticeable,
}

impl Pain {
    const ALL: [Self; 3] = [Self::None, Self::Minor, Self::Noticeable];

    /// How it is stored.
    fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Minor => "minor",
            Self::Noticeable => "noticeable",
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct CheckIn {
    /// How you feel in the morning, how the day was in the evening: 1 to 5.
    /// None while only the pain was told.
    pub rating: Option<u8>,
    /// None only on a morning from before it was told with the first answer.
    pub pain: Option<Pain>,
    pub place: Option<String>,
    /// Hidden ones too.
    pub tags: Vec<Tag>,
    pub note: Option<String>,
    pub finished: bool,
    pub(crate) passed: Vec<Step>,
    /// Whether last night was missing when it was finished.
    pub(crate) awaits_night: bool,
}

impl CheckIn {
    pub(crate) fn hurts(&self) -> bool {
        matches!(self.pain, Some(Pain::Minor | Pain::Noticeable))
    }
}

/// None before the first question is answered.
pub fn check_in(store: &Store, day: Date, part: Part) -> Result<Option<CheckIn>, CheckInError> {
    let conn = store.conn();
    let found = conn
        .query_row(
            "SELECT id, rating, pain, place, note, finished, passed, awaits_night
             FROM checkin WHERE day = ?1 AND part = ?2 AND deleted_at IS NULL",
            (day, part.name()),
            |row| {
                let pain: Option<String> = row.get(2)?;
                let check_in = CheckIn {
                    rating: Some(row.get(1)?).filter(|rating| *rating > 0),
                    pain: pain.and_then(|name| Pain::ALL.into_iter().find(|p| p.name() == name)),
                    place: row.get(3)?,
                    tags: Vec::new(),
                    note: row.get(4)?,
                    finished: row.get(5)?,
                    passed: Step::read(&row.get::<_, String>(6)?),
                    awaits_night: row.get(7)?,
                };
                Ok((row.get::<_, String>(0)?, check_in))
            },
        )
        .optional()?;
    let Some((id, mut check_in)) = found else {
        return Ok(None);
    };
    check_in.tags = chosen(conn, &id)?;
    Ok(Some(check_in))
}

/// Answers how it is. The first answer of a morning says that nothing hurts, unless [`set_pain`]
/// came before. `id` is used if the day has no row yet.
pub fn set_rating(
    store: &Store,
    id: Uuid,
    now: i64,
    today: Date,
    day: Date,
    part: Part,
    rating: u8,
) -> Result<(), CheckInError> {
    if !(1..=5).contains(&rating) {
        return Err(CheckInError::RatingOutOfRange);
    }
    let tx = store.conn().unchecked_transaction()?;
    let is_new = begin(&tx, id, now, today, day, part)?;
    if is_new && part == Part::Morning {
        set(&tx, now, day, part, "pain", Pain::None.name())?;
    }
    set(&tx, now, day, part, "rating", rating)?;
    Ok(tx.commit()?)
}

/// Begins a check-in that has no answer yet, with the rating still open. False if there is one.
fn begin(
    conn: &Connection,
    id: Uuid,
    now: i64,
    today: Date,
    day: Date,
    part: Part,
) -> Result<bool, CheckInError> {
    if day > today {
        return Err(CheckInError::FutureDay);
    }
    // Of a deleted one nothing comes back.
    let changed = conn.execute(
        "INSERT INTO checkin (id, day, part, rating, updated_at) VALUES (?1, ?2, ?3, 0, ?4)
         ON CONFLICT (day, part) DO UPDATE SET
            rating = 0, pain = NULL, place = NULL, note = NULL, passed = '',
            finished = 0, awaits_night = 0, updated_at = excluded.updated_at,
            deleted_at = NULL
         WHERE deleted_at IS NOT NULL",
        (id.to_string(), day, part.name(), now),
    )?;
    Ok(changed > 0)
}

/// Can come before the rating. Without pain there is no place. `id` is used if the day has no row
/// yet.
pub fn set_pain(
    store: &Store,
    id: Uuid,
    now: i64,
    today: Date,
    day: Date,
    pain: Pain,
) -> Result<(), CheckInError> {
    let tx = store.conn().unchecked_transaction()?;
    begin(&tx, id, now, today, day, Part::Morning)?;
    set(&tx, now, day, Part::Morning, "pain", pain.name())?;
    if pain == Pain::None {
        set(&tx, now, day, Part::Morning, "place", None::<String>)?;
        let mut passed = passed(&tx, day, Part::Morning)?;
        passed.retain(|step| *step != Step::Place);
        let passed = Step::write(&passed);
        set(&tx, now, day, Part::Morning, "passed", passed)?;
    }
    Ok(tx.commit()?)
}

/// Does nothing without pain.
pub fn set_place(store: &Store, now: i64, day: Date, place: &str) -> Result<(), CheckInError> {
    let morning = check_in(store, day, Part::Morning)?.ok_or(CheckInError::NotBegun)?;
    if !morning.hurts() {
        return Ok(());
    }
    let place = filled(place);
    set(store.conn(), now, day, Part::Morning, "place", place)
}

/// The places to choose from: those entered before, the latest first, then usual ones.
pub fn places(store: &Store) -> Result<Vec<String>, CheckInError> {
    let mut stmt = store.conn().prepare(
        "SELECT place FROM checkin WHERE place IS NOT NULL AND deleted_at IS NULL
         GROUP BY place ORDER BY max(day) DESC",
    )?;
    let entered = stmt.query_map((), |row| row.get(0))?;
    let entered = entered.collect::<rusqlite::Result<Vec<String>>>()?;
    let mut places: Vec<String> = Vec::new();
    for place in entered.into_iter().chain(PLACES.map(str::to_owned)) {
        let same = |other: &String| other.to_lowercase() == place.to_lowercase();
        if !places.iter().any(same) {
            places.push(place);
        }
    }
    places.truncate(OFFERED_PLACES);
    Ok(places)
}

/// Chooses or drops a tag of an evening. The step stays open until it is passed.
pub fn set_tag(
    store: &Store,
    id: Uuid,
    now: i64,
    day: Date,
    tag_id: &str,
    chosen: bool,
) -> Result<(), CheckInError> {
    let check_in: String = store
        .conn()
        .query_row(
            "SELECT id FROM checkin WHERE day = ?1 AND part = ?2 AND deleted_at IS NULL",
            (day, Part::Evening.name()),
            |row| row.get(0),
        )
        .optional()?
        .ok_or(CheckInError::NotBegun)?;
    if chosen {
        store.conn().execute(
            "INSERT INTO checkin_chosen_tag (id, checkin_id, tag_id, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (checkin_id, tag_id) DO UPDATE SET
                updated_at = excluded.updated_at, deleted_at = NULL",
            (id.to_string(), check_in, tag_id, now),
        )?;
    } else {
        store.conn().execute(
            "UPDATE checkin_chosen_tag SET updated_at = ?1, deleted_at = ?1
             WHERE checkin_id = ?2 AND tag_id = ?3 AND deleted_at IS NULL",
            (now, check_in, tag_id),
        )?;
    }
    Ok(())
}

/// Saves the note of an evening; an empty one removes it. The step stays open until it is passed.
pub fn set_note(store: &Store, now: i64, day: Date, note: &str) -> Result<(), CheckInError> {
    let note = filled(note);
    set(store.conn(), now, day, Part::Evening, "note", note)
}

/// Leaves a step with Next or Skip. Its answer stays as it is.
pub fn pass(
    store: &Store,
    now: i64,
    day: Date,
    part: Part,
    step: Step,
) -> Result<(), CheckInError> {
    let mut passed = passed(store.conn(), day, part)?;
    if !passed.contains(&step) {
        passed.push(step);
    }
    let passed = Step::write(&passed);
    set(store.conn(), now, day, part, "passed", passed)
}

/// Notes that the last step is done. Doing it again changes nothing, except that a morning no
/// longer waits for a night that has arrived.
pub fn finish(store: &Store, now: i64, day: Date, part: Part) -> Result<(), CheckInError> {
    let awaits = part == Part::Morning && !has_night(store, day)?;
    let tx = store.conn().unchecked_transaction()?;
    set(&tx, now, day, part, "finished", true)?;
    set(&tx, now, day, part, "awaits_night", awaits)?;
    Ok(tx.commit()?)
}

/// Takes the card, and what is left of it after finishing, away for the day. Keeps the answers.
pub fn dismiss(store: &Store, day: Date, part: Part) -> Result<(), CheckInError> {
    store.conn().execute(
        "INSERT OR IGNORE INTO checkin_dismissed (day, part) VALUES (?1, ?2)",
        (day, part.name()),
    )?;
    Ok(())
}

/// Takes back [`dismiss`].
pub fn bring_back(store: &Store, day: Date, part: Part) -> Result<(), CheckInError> {
    store.conn().execute(
        "DELETE FROM checkin_dismissed WHERE day = ?1 AND part = ?2",
        (day, part.name()),
    )?;
    Ok(())
}

/// Deletes the given check-ins of a day with their tags.
pub fn delete(store: &Store, now: i64, day: Date, parts: &[Part]) -> Result<(), CheckInError> {
    let tx = store.conn().unchecked_transaction()?;
    for part in parts {
        tx.execute(
            "UPDATE checkin_chosen_tag SET updated_at = ?1, deleted_at = ?1
             WHERE deleted_at IS NULL
                AND checkin_id = (SELECT id FROM checkin WHERE day = ?2 AND part = ?3)",
            (now, day, part.name()),
        )?;
        tx.execute(
            "UPDATE checkin SET updated_at = ?1, deleted_at = ?1
             WHERE day = ?2 AND part = ?3 AND deleted_at IS NULL",
            (now, day, part.name()),
        )?;
    }
    Ok(tx.commit()?)
}

fn filled(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|text| !text.is_empty())
}

fn passed(conn: &Connection, day: Date, part: Part) -> Result<Vec<Step>, CheckInError> {
    let names: Option<String> = conn
        .query_row(
            "SELECT passed FROM checkin WHERE day = ?1 AND part = ?2 AND deleted_at IS NULL",
            (day, part.name()),
            |row| row.get(0),
        )
        .optional()?;
    Ok(Step::read(&names.ok_or(CheckInError::NotBegun)?))
}

/// Changes one column of a check-in that has begun.
fn set(
    conn: &Connection,
    now: i64,
    day: Date,
    part: Part,
    column: &str,
    value: impl ToSql,
) -> Result<(), CheckInError> {
    let changed = conn.execute(
        &format!(
            "UPDATE checkin SET {column} = ?1, updated_at = ?2
             WHERE day = ?3 AND part = ?4 AND deleted_at IS NULL"
        ),
        (value, now, day, part.name()),
    )?;
    if changed == 0 {
        return Err(CheckInError::NotBegun);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ALCOHOL, TODAY, hurting, rated, store};
    use crate::{MIGRATIONS, holding};
    use hugin_store::metric;

    #[test]
    fn answers_are_kept_one_by_one_and_can_be_changed() {
        let store = store();
        let set = |day, rating| {
            let id = Uuid::now_v7();
            set_rating(&store, id, 1, TODAY, day, Part::Evening, rating)
        };
        assert!(matches!(set(TODAY, 0), Err(CheckInError::RatingOutOfRange)));
        assert!(matches!(set(TODAY, 6), Err(CheckInError::RatingOutOfRange)));
        let tomorrow = TODAY.tomorrow().unwrap();
        assert!(matches!(set(tomorrow, 3), Err(CheckInError::FutureDay)));
        let early = set_note(&store, 1, TODAY, "Early");
        assert!(matches!(early, Err(CheckInError::NotBegun)));

        set(TODAY, 3).unwrap();
        set_note(&store, 1, TODAY, " Long walk ").unwrap();
        set_tag(&store, Uuid::now_v7(), 1, TODAY, ALCOHOL, true).unwrap();
        finish(&store, 1, TODAY, Part::Evening).unwrap();
        set(TODAY, 5).unwrap();
        let read = || check_in(&store, TODAY, Part::Evening).unwrap();
        let evening = read().unwrap();
        assert_eq!((evening.rating, evening.finished), (Some(5), true));
        assert_eq!(evening.note.as_deref(), Some("Long walk"));
        assert_eq!(evening.tags.len(), 1);
        set_tag(&store, Uuid::now_v7(), 1, TODAY, ALCOHOL, false).unwrap();
        assert_eq!(read().unwrap().tags, []);
    }

    #[test]
    fn a_deleted_check_in_comes_back_empty() {
        let store = store();
        rated(&store, TODAY, Part::Morning, 4);
        rated(&store, TODAY, Part::Evening, 2);
        set_note(&store, 1, TODAY, "Tired").unwrap();
        set_tag(&store, Uuid::now_v7(), 1, TODAY, ALCOHOL, true).unwrap();
        pass(&store, 1, TODAY, Part::Evening, Step::Notes).unwrap();
        finish(&store, 1, TODAY, Part::Evening).unwrap();
        delete(&store, 2, TODAY, &[Part::Evening]).unwrap();
        assert_eq!(check_in(&store, TODAY, Part::Evening).unwrap(), None);
        assert_eq!(holding(&store).unwrap().count, 1);

        rated(&store, TODAY, Part::Evening, 5);
        let evening = check_in(&store, TODAY, Part::Evening).unwrap().unwrap();
        assert_eq!((evening.note, evening.finished), (None, false));
        assert_eq!((evening.tags, evening.passed), (vec![], vec![]));
        delete(&store, 3, TODAY, &[Part::Morning, Part::Evening]).unwrap();
        assert_eq!(holding(&store).unwrap().since, None);
    }

    #[test]
    fn a_first_answer_says_that_nothing_hurts_unless_it_was_told() {
        let store = store();
        let read = || check_in(&store, TODAY, Part::Morning).unwrap().unwrap();
        rated(&store, TODAY, Part::Morning, 4);
        assert_eq!(read().pain, Some(Pain::None));
        hurting(&store, TODAY, Pain::Noticeable);
        rated(&store, TODAY, Part::Morning, 2);
        assert_eq!(read().pain, Some(Pain::Noticeable));

        delete(&store, 2, TODAY, &[Part::Morning]).unwrap();
        hurting(&store, TODAY, Pain::Minor);
        assert_eq!((read().rating, read().pain), (None, Some(Pain::Minor)));
        rated(&store, TODAY, Part::Morning, 2);
        assert_eq!((read().rating, read().pain), (Some(2), Some(Pain::Minor)));

        // One from before keeps that it does not say.
        let yesterday = TODAY.yesterday().unwrap();
        rated(&store, yesterday, Part::Morning, 3);
        let sql = "UPDATE checkin SET pain = NULL WHERE day = ?1";
        store.conn().execute(sql, (yesterday,)).unwrap();
        rated(&store, yesterday, Part::Morning, 5);
        let old = check_in(&store, yesterday, Part::Morning).unwrap().unwrap();
        assert_eq!((old.rating, old.pain), (Some(5), None));
    }

    #[test]
    fn places_entered_before_come_first() {
        let store = store();
        let days = [0, 1, 2, 3].map(|n| TODAY.saturating_sub(jiff::Span::new().days(n)));
        for (day, place) in days
            .into_iter()
            .zip(["knee", "Left heel", "KNEE", "left heel"])
        {
            rated(&store, day, Part::Morning, 3);
            hurting(&store, day, Pain::Minor);
            set_place(&store, 1, day, place).unwrap();
        }
        let places = places(&store).unwrap();
        assert_eq!(places[..3], ["knee", "Left heel", "Foot"]);
        assert_eq!(places.len(), OFFERED_PLACES);
        assert_eq!(
            places.iter().filter(|p| p.to_lowercase() == "knee").count(),
            1
        );
    }

    #[test]
    fn an_export_carries_the_check_ins_and_an_older_one_gets_the_tables() {
        let modules = [metric::MIGRATIONS, MIGRATIONS];
        let dir = std::env::temp_dir().join(format!("hugin-checkins-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let (export, older) = (dir.join("export.db"), dir.join("older.db"));

        let phone = store();
        rated(&phone, TODAY, Part::Evening, 2);
        set_note(&phone, 1, TODAY, "Tired").unwrap();
        set_tag(&phone, Uuid::now_v7(), 1, TODAY, ALCOHOL, true).unwrap();
        dismiss(&phone, TODAY, Part::Morning).unwrap();
        phone.copy_to(&export).unwrap();

        let mut other = store();
        rated(&other, TODAY, Part::Morning, 5);
        let incoming = Store::open(&export, &modules).unwrap();
        other.replace_with(&incoming).unwrap();
        for part in [Part::Morning, Part::Evening] {
            let read = |store| check_in(store, TODAY, part).unwrap();
            assert_eq!(read(&other), read(&phone));
        }
        let settled = |store| crate::settled(store, Part::Morning, TODAY).unwrap();
        assert_eq!(settled(&other), settled(&phone));

        drop(Store::open(&older, &[metric::MIGRATIONS]).unwrap());
        let incoming = Store::open(&older, &modules).unwrap();
        other.replace_with(&incoming).unwrap();
        assert_eq!(holding(&other).unwrap().count, 0);
        assert_eq!(crate::tags(&other).unwrap().len(), 6);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
