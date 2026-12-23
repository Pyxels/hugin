//! The SQLite database every module shares: the connection and the migrations.
//! A module owns its tables and hands its [`Migrations`] to [`Store::open`].

use std::path::Path;

use rusqlite::Connection;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("{module}: the database is at step {found}, newer than this build's {known}")]
    Newer {
        module: &'static str,
        found: u32,
        known: u32,
    },
}

/// The schema steps of one module, in order. A step that shipped is never edited: a change
/// is a new step.
pub struct Migrations {
    pub module: &'static str,
    pub steps: &'static [&'static str],
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path, modules: &[Migrations]) -> Result<Self, StoreError> {
        Self::migrate(Connection::open(path)?, modules)
    }

    pub fn open_in_memory(modules: &[Migrations]) -> Result<Self, StoreError> {
        Self::migrate(Connection::open_in_memory()?, modules)
    }

    fn migrate(mut conn: Connection, modules: &[Migrations]) -> Result<Self, StoreError> {
        conn.pragma_update(None, "foreign_keys", true)?;
        let tx = conn.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_step (
                module TEXT PRIMARY KEY,
                step INTEGER NOT NULL
            ) STRICT",
        )?;
        for module in modules {
            let known = module.steps.len() as u32;
            let found = step(&tx, module.module)?;
            if found > known {
                return Err(StoreError::Newer {
                    module: module.module,
                    found,
                    known,
                });
            }
            for sql in &module.steps[found as usize..] {
                tx.execute_batch(sql)?;
            }
            tx.execute(
                "INSERT INTO schema_step (module, step) VALUES (?1, ?2)
                 ON CONFLICT (module) DO UPDATE SET step = excluded.step",
                (module.module, known),
            )?;
        }
        tx.commit()?;
        Ok(Self { conn })
    }

    /// How many schema steps of `module` the database has applied.
    pub fn step(&self, module: &str) -> Result<u32, StoreError> {
        step(&self.conn, module)
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }
}

fn step(conn: &Connection, module: &str) -> Result<u32, StoreError> {
    let mut stmt = conn.prepare("SELECT step FROM schema_step WHERE module = ?1")?;
    let mut rows = stmt.query_map([module], |row| row.get(0))?;
    Ok(rows.next().transpose()?.unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &[&str] = &["CREATE TABLE a (x INTEGER) STRICT"];
    const TWO: &[&str] = &[
        "CREATE TABLE a (x INTEGER) STRICT",
        "ALTER TABLE a ADD COLUMN y INTEGER",
    ];

    fn module(steps: &'static [&'static str]) -> [Migrations; 1] {
        [Migrations { module: "m", steps }]
    }

    #[test]
    fn applies_only_the_steps_a_database_lacks() {
        let dir = std::env::temp_dir().join(format!("hugin-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("steps.db");
        let _ = std::fs::remove_file(&path);

        let store = Store::open(&path, &module(ONE)).unwrap();
        store
            .conn()
            .execute("INSERT INTO a (x) VALUES (1)", ())
            .unwrap();
        drop(store);

        let store = Store::open(&path, &module(TWO)).unwrap();
        assert_eq!(store.step("m").unwrap(), 2);
        let row: (i64, Option<i64>) = store
            .conn()
            .query_row("SELECT x, y FROM a", (), |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(row, (1, None));
        drop(store);

        // An older build never opens a database a newer build has migrated.
        assert!(matches!(
            Store::open(&path, &module(ONE)),
            Err(StoreError::Newer {
                found: 2,
                known: 1,
                ..
            })
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_failing_step_leaves_the_database_as_it_was() {
        const BROKEN: &[&str] = &["CREATE TABLE a (x INTEGER) STRICT", "NOT SQL"];
        let dir = std::env::temp_dir().join(format!("hugin-store-broken-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("broken.db");
        let _ = std::fs::remove_file(&path);

        assert!(Store::open(&path, &module(BROKEN)).is_err());
        let store = Store::open(&path, &module(ONE)).unwrap();
        assert_eq!(store.step("m").unwrap(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
