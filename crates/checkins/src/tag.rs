//! The tags of an evening: some to start with, and the user's own.

use hugin_store::Store;
use jiff::civil::Date;
use rusqlite::{Connection, Params, Row};
use uuid::Uuid;

use crate::{CheckInError, Part, check_in};

#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub id: String,
    pub name: String,
    /// No longer offered. Days that have it keep it.
    pub hidden: bool,
}

/// The last of the tags to start with. Those of the user come after it.
const LAST_GIVEN: &str = "01900000-0000-7000-8000-000000000006";

impl Tag {
    /// Whether the user added it. Only then it can be renamed and deleted.
    pub fn is_own(&self) -> bool {
        self.id.as_str() > LAST_GIVEN
    }

    fn is_called(&self, name: &str) -> bool {
        self.name.to_lowercase() == name.to_lowercase()
    }
}

/// A tag to choose for a day.
#[derive(Debug, PartialEq)]
pub struct Choice {
    pub tag: Tag,
    pub chosen: bool,
}

/// All tags, hidden ones too: those to start with, then the user's own from oldest to newest.
pub fn tags(store: &Store) -> Result<Vec<Tag>, CheckInError> {
    let sql = "SELECT id, name, hidden FROM checkin_tag WHERE deleted_at IS NULL ORDER BY id";
    Ok(read(store.conn(), sql, ())?)
}

/// The tags offered for the evening of `day`: a hidden or deleted one only if the day has it.
pub fn choices(store: &Store, day: Date) -> Result<Vec<Choice>, CheckInError> {
    let evening = check_in(store, day, Part::Evening)?;
    let chosen = evening.map(|evening| evening.tags).unwrap_or_default();
    let mut tags = tags(store)?;
    tags.retain(|tag| !tag.hidden && !chosen.contains(tag));
    tags.extend(chosen.iter().cloned());
    tags.sort_by(|a, b| a.id.cmp(&b.id));
    let choices = tags.into_iter().map(|tag| Choice {
        chosen: chosen.contains(&tag),
        tag,
    });
    Ok(choices.collect())
}

/// Adds a tag and returns its id. One that has the name already is shown again instead, and one
/// that was deleted comes back, so that past days and new ones have the same.
pub fn add_tag(store: &Store, id: Uuid, now: i64, name: &str) -> Result<String, CheckInError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CheckInError::TagNameMissing);
    }
    let deleted = "SELECT id, name, hidden FROM checkin_tag WHERE deleted_at IS NOT NULL
                   ORDER BY deleted_at DESC";
    let mut known = tags(store)?;
    known.extend(read(store.conn(), deleted, ())?);
    if let Some(tag) = known.into_iter().find(|tag| tag.is_called(name)) {
        store.conn().execute(
            "UPDATE checkin_tag SET name = ?1, hidden = 0, updated_at = ?2, deleted_at = NULL
             WHERE id = ?3 AND (hidden OR deleted_at IS NOT NULL)",
            (&tag.name, now, &tag.id),
        )?;
        return Ok(tag.id);
    }
    let id = id.to_string();
    store.conn().execute(
        "INSERT INTO checkin_tag (id, name, updated_at) VALUES (?1, ?2, ?3)",
        (&id, name, now),
    )?;
    Ok(id)
}

/// Hides a tag, or shows it again.
pub fn hide_tag(store: &Store, now: i64, id: &str, hidden: bool) -> Result<(), CheckInError> {
    store.conn().execute(
        "UPDATE checkin_tag SET hidden = ?1, updated_at = ?2 WHERE id = ?3",
        (hidden, now, id),
    )?;
    Ok(())
}

/// Renames one of the user's own, also on the days that have it.
pub fn rename_tag(store: &Store, now: i64, id: &str, name: &str) -> Result<(), CheckInError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CheckInError::TagNameMissing);
    }
    let is_taken = |tag: &Tag| tag.id != id && tag.is_called(name);
    if tags(store)?.iter().any(is_taken) {
        return Err(CheckInError::TagNameTaken);
    }
    store.conn().execute(
        "UPDATE checkin_tag SET name = ?1, updated_at = ?2 WHERE id = ?3 AND id > ?4",
        (name, now, id, LAST_GIVEN),
    )?;
    Ok(())
}

/// Deletes one of the user's own. Days that have it keep it.
pub fn delete_tag(store: &Store, now: i64, id: &str) -> Result<(), CheckInError> {
    store.conn().execute(
        "UPDATE checkin_tag SET updated_at = ?1, deleted_at = ?1 WHERE id = ?2 AND id > ?3",
        (now, id, LAST_GIVEN),
    )?;
    Ok(())
}

pub(crate) fn chosen(conn: &Connection, check_in_id: &str) -> rusqlite::Result<Vec<Tag>> {
    let sql = "SELECT t.id, t.name, t.hidden
               FROM checkin_chosen_tag c JOIN checkin_tag t ON t.id = c.tag_id
               WHERE c.checkin_id = ?1 AND c.deleted_at IS NULL ORDER BY t.id";
    read(conn, sql, [check_in_id])
}

fn read(conn: &Connection, sql: &str, params: impl Params) -> rusqlite::Result<Vec<Tag>> {
    let tag = |row: &Row<'_>| {
        Ok(Tag {
            id: row.get(0)?,
            name: row.get(1)?,
            hidden: row.get(2)?,
        })
    };
    conn.prepare(sql)?.query_map(params, tag)?.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ALCOHOL, TODAY, rated, store};
    use crate::set_tag;

    #[test]
    fn a_hidden_tag_stays_on_the_days_that_have_it() {
        let store = store();
        let yesterday = TODAY.yesterday().unwrap();
        for day in [yesterday, TODAY] {
            rated(&store, day, Part::Evening, 3);
        }
        set_tag(&store, Uuid::now_v7(), 1, yesterday, ALCOHOL, true).unwrap();
        hide_tag(&store, 1, ALCOHOL, true).unwrap();

        let offered = |day| {
            let choices = choices(&store, day).unwrap();
            let names = choices.into_iter().map(|c| (c.tag.name, c.chosen));
            names.collect::<Vec<_>>()
        };
        assert_eq!(offered(yesterday)[0], ("Alcohol".to_owned(), true));
        assert_eq!(offered(yesterday).len(), 6);
        assert_eq!(offered(TODAY)[0], ("Late meal".to_owned(), false));
        assert_eq!(offered(TODAY).len(), 5);
        let kept = check_in(&store, yesterday, Part::Evening).unwrap().unwrap();
        assert_eq!(kept.tags[0].name, "Alcohol");
    }

    #[test]
    fn a_tag_is_not_added_twice() {
        let store = store();
        let add = |name| add_tag(&store, Uuid::now_v7(), 1, name);
        assert!(matches!(add(" "), Err(CheckInError::TagNameMissing)));
        let own = add(" Übermüdet ").unwrap();
        assert_eq!(add("übermüdet").unwrap(), own);
        hide_tag(&store, 1, ALCOHOL, true).unwrap();
        assert_eq!(add("alcohol").unwrap(), ALCOHOL);
        let tags = tags(&store).unwrap();
        assert!(!tags[0].hidden);
        assert_eq!((tags.len(), &*tags[6].name), (7, "Übermüdet"));
    }

    #[test]
    fn past_days_follow_a_new_name_and_keep_a_deleted_tag() {
        let store = store();
        let yesterday = TODAY.yesterday().unwrap();
        for day in [yesterday, TODAY] {
            rated(&store, day, Part::Evening, 3);
        }
        let own = add_tag(&store, Uuid::now_v7(), 1, "Migrane").unwrap();
        set_tag(&store, Uuid::now_v7(), 1, yesterday, &own, true).unwrap();
        let on = |day| {
            let choices = choices(&store, day).unwrap();
            let last = choices.into_iter().next_back().unwrap();
            (last.tag.name, last.chosen)
        };

        let rename = |id, name| rename_tag(&store, 2, id, name);
        assert!(matches!(
            rename(&own, "stress"),
            Err(CheckInError::TagNameTaken)
        ));
        rename(&own, "migrane").unwrap();
        rename(&own, " Migraine ").unwrap();
        assert_eq!(on(yesterday), ("Migraine".to_owned(), true));

        delete_tag(&store, 3, &own).unwrap();
        assert_eq!(on(yesterday), ("Migraine".to_owned(), true));
        assert_eq!(on(TODAY), ("Social".to_owned(), false));
        let again = add_tag(&store, Uuid::now_v7(), 4, "migraine").unwrap();
        assert_eq!(again, own);
        assert_eq!(on(TODAY), ("Migraine".to_owned(), false));
    }

    #[test]
    fn a_given_tag_can_only_be_hidden() {
        let store = store();
        rename_tag(&store, 1, ALCOHOL, "Wine").unwrap();
        delete_tag(&store, 1, ALCOHOL).unwrap();
        let tags = tags(&store).unwrap();
        assert_eq!(&*tags[0].name, "Alcohol");
        assert!(tags.iter().all(|tag| !tag.is_own()));
    }
}
