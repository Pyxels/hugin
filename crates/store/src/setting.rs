//! The settings that are part of an export: one text for each key. A module owns its keys and says
//! what they mean.

use rusqlite::{Connection, OptionalExtension};

use crate::{Migrations, StoreError};

pub const MIGRATIONS: Migrations = Migrations {
    module: "setting",
    steps: &["CREATE TABLE setting (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        ) STRICT, WITHOUT ROWID"],
};

/// What `parse` makes of the setting. None while there is none it understands.
pub fn read<T>(
    conn: &Connection,
    key: &str,
    parse: impl FnOnce(&str) -> Option<T>,
) -> Result<Option<T>, StoreError> {
    let value: Option<String> = conn
        .query_row("SELECT value FROM setting WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(value.and_then(|value| parse(&value)))
}

pub fn write(conn: &Connection, key: &str, value: &str) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO setting (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        (key, value),
    )?;
    Ok(())
}

/// Whether the data has none, for it is from before they were kept here.
pub fn is_missing(conn: &Connection) -> Result<bool, StoreError> {
    Ok(!conn.prepare("SELECT 1 FROM setting")?.exists(())?)
}

/// Copies the settings to data that has none.
pub fn hand_on(from: &Connection, to: &Connection) -> Result<(), StoreError> {
    if !is_missing(to)? {
        return Ok(());
    }
    let mut stmt = from.prepare("SELECT key, value FROM setting")?;
    let settings = stmt.query_map((), |row| Ok((row.get(0)?, row.get(1)?)))?;
    for setting in settings {
        let (key, value): (String, String) = setting?;
        write(to, &key, &value)?;
    }
    Ok(())
}
