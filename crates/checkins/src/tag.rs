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

/// The tags offered for the evening of `day`: a hidden one only if the day has it.
pub fn choices(store: &Store, day: Date) -> Result<Vec<Choice>, CheckInError> {
    let evening = check_in(store, day, Part::Evening)?;
    let chosen = evening.map(|evening| evening.tags).unwrap_or_default();
    let choices = tags(store)?.into_iter().map(|tag| Choice {
        chosen: chosen.contains(&tag),
        tag,
    });
    Ok(choices.filter(|c| c.chosen || !c.tag.hidden).collect())
}

/// Adds a tag and returns its id. One that has the name already is shown again instead.
pub fn add_tag(store: &Store, id: Uuid, now: i64, name: &str) -> Result<String, CheckInError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CheckInError::TagNameMissing);
    }
    let same = |tag: &Tag| tag.name.to_lowercase() == name.to_lowercase();
    if let Some(tag) = tags(store)?.into_iter().find(same) {
        if tag.hidden {
            hide_tag(store, now, &tag.id, false)?;
        }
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
}
