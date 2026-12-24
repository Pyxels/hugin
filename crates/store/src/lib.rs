//! The SQLite database every module shares: the connection and the migrations.
//! A module owns its tables and hands its [`Migrations`] to [`Store::open`].

pub mod activity;
pub mod day;
pub mod metric;
pub mod setting;

use std::ops::Deref;
use std::path::Path;
use std::time::Duration;

use jiff::civil::Date;
use rusqlite::Connection;
use rusqlite::backup::Backup;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("{module}: the database is at step {found}, newer than this build's {known}")]
    Newer {
        module: String,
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

/// What a module holds of one kind of entry, for the summary of an export and its reminder.
pub struct Holding {
    pub count: u32,
    /// The day of the first entry the user made. None for what can be fetched again.
    pub since: Option<Date>,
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
        // What is deleted leaves the file at once, and with it every copy.
        conn.pragma_update(None, "secure_delete", true)?;
        let tx = conn.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_step (
                module TEXT PRIMARY KEY,
                step INTEGER NOT NULL
            ) STRICT",
        )?;
        refuse_newer(&tx, modules)?;
        for module in modules {
            let known = module.steps.len() as u32;
            let found = step(&tx, module.module)?;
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

    /// Begins a transaction, or a part of the one that is under way: then committing only keeps it
    /// for the whole, and dropping undoes only this part.
    pub fn transaction(&self) -> rusqlite::Result<Transaction<'_>> {
        let is_whole = self.conn.is_autocommit();
        self.conn.execute_batch("SAVEPOINT part")?;
        Ok(Transaction {
            conn: &self.conn,
            is_whole,
            is_over: false,
        })
    }

    /// Writes a consistent copy of the whole database to a new file at `path`.
    pub fn copy_to(&self, path: &Path) -> Result<(), StoreError> {
        copy(&self.conn, &mut Connection::open(path)?)
    }

    /// Replaces the whole content with that of `other`, in one transaction: after a crash or a
    /// failure at any point the database holds what it held before.
    pub fn replace_with(&mut self, other: &Store) -> Result<(), StoreError> {
        copy(&other.conn, &mut self.conn)
    }
}

/// Undone when it is dropped before [`Transaction::commit`].
pub struct Transaction<'a> {
    conn: &'a Connection,
    /// Whether it is no part of another.
    is_whole: bool,
    is_over: bool,
}

impl Transaction<'_> {
    pub fn commit(mut self) -> rusqlite::Result<()> {
        self.conn.execute_batch("RELEASE part")?;
        self.is_over = true;
        Ok(())
    }
}

impl Deref for Transaction<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.conn
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        if !self.is_over {
            // Releasing the whole would commit it, which writes to disk and can fail.
            let undo = if self.is_whole {
                "ROLLBACK"
            } else {
                "ROLLBACK TO part; RELEASE part"
            };
            // It fails only if SQLite has undone the whole already, as on a full phone.
            let _ = self.conn.execute_batch(undo);
        }
    }
}

fn copy(from: &Connection, to: &mut Connection) -> Result<(), StoreError> {
    // All pages in one step, so that no write comes in between.
    Backup::new(from, to)?.run_to_completion(i32::MAX, Duration::from_millis(50), None)?;
    Ok(())
}

fn refuse_newer(conn: &Connection, modules: &[Migrations]) -> Result<(), StoreError> {
    let mut stmt = conn.prepare("SELECT module, step FROM schema_step")?;
    let rows = stmt.query_map((), |row| Ok((row.get(0)?, row.get(1)?)))?;
    for row in rows {
        let (module, found): (String, u32) = row?;
        let known = modules
            .iter()
            .find(|m| m.module == module)
            .map_or(0, |m| m.steps.len() as u32);
        if found > known {
            return Err(StoreError::Newer {
                module,
                found,
                known,
            });
        }
    }
    Ok(())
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
    fn a_part_of_a_transaction_can_be_undone_alone() {
        let store = Store::open_in_memory(&module(ONE)).unwrap();
        let add = |x: i64| store.conn().execute("INSERT INTO a VALUES (?1)", [x]);
        let sum = || -> i64 {
            let sum = "SELECT coalesce(sum(x), 0) FROM a";
            store.conn().query_row(sum, (), |row| row.get(0)).unwrap()
        };
        let whole = store.transaction().unwrap();
        add(1).unwrap();
        let part = store.transaction().unwrap();
        add(2).unwrap();
        part.commit().unwrap();
        let part = store.transaction().unwrap();
        add(4).unwrap();
        drop(part);
        assert_eq!(sum(), 3);
        drop(whole);
        assert_eq!(sum(), 0);
        let whole = store.transaction().unwrap();
        add(8).unwrap();
        whole.commit().unwrap();
        assert!(store.conn().is_autocommit());
        assert_eq!(sum(), 8);
    }

    #[test]
    fn undoing_a_transaction_commits_nothing() {
        let dir = std::env::temp_dir().join(format!("hugin-undone-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("undone.db");
        let _ = std::fs::remove_file(&path);
        let store = Store::open(&path, &module(ONE)).unwrap();
        store.conn().busy_timeout(Duration::ZERO).unwrap();
        let add = || store.conn().execute("INSERT INTO a VALUES (1)", ());

        // It cannot commit while another connection reads.
        let reader = Connection::open(&path).unwrap();
        reader
            .execute_batch("BEGIN; SELECT count(*) FROM a")
            .unwrap();
        let whole = store.transaction().unwrap();
        add().unwrap();
        drop(whole);
        assert!(store.conn().is_autocommit());
        let whole = store.transaction().unwrap();
        add().unwrap();
        assert!(whole.commit().is_err());
        assert!(store.conn().is_autocommit());

        reader.execute_batch("COMMIT").unwrap();
        add().unwrap();
        let count = "SELECT count(*) FROM a";
        let count: i64 = reader.query_row(count, (), |row| row.get(0)).unwrap();
        assert_eq!(count, 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_is_deleted_is_in_no_copy() {
        let dir = std::env::temp_dir().join(format!("hugin-deleted-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::open_in_memory(&module(&["CREATE TABLE a (x TEXT) STRICT"])).unwrap();
        let has = |name: &str| {
            store.copy_to(&dir.join(name)).unwrap();
            let bytes = std::fs::read(dir.join(name)).unwrap();
            bytes.windows(6).any(|part| part == b"secret")
        };
        let long = "secret ".repeat(10_000);
        store
            .conn()
            .execute("INSERT INTO a VALUES (?1)", [long])
            .unwrap();
        assert!(has("before.db"));
        store.conn().execute("DELETE FROM a", ()).unwrap();
        assert!(!has("after.db"));
        std::fs::remove_dir_all(&dir).unwrap();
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
        // Nor one with a module it does not know.
        assert!(matches!(
            Store::open(&path, &[]),
            Err(StoreError::Newer { known: 0, .. })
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
