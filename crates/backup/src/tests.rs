//! Export, import and undo with files, as the app runs them.

use std::fs;
use std::path::PathBuf;

use crate::{
    BackupError, Checked, Files, check, record, reminder, replace, seal, snapshot, snooze, status,
    undo, verify,
};
use hugin_store::{Migrations, Store, setting};
use jiff::ToSpan;
use jiff::civil::{Date, date};
use uuid::Uuid;

const NOTES: &str = "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL) STRICT";

const MODULES: [Migrations; 3] = [
    crate::MIGRATIONS,
    setting::MIGRATIONS,
    Migrations {
        module: "notes",
        steps: &[NOTES],
    },
];

/// The next version of the app.
const NEXT: [Migrations; 3] = [
    crate::MIGRATIONS,
    setting::MIGRATIONS,
    Migrations {
        module: "notes",
        steps: &[
            NOTES,
            "ALTER TABLE note ADD COLUMN size INTEGER; UPDATE note SET size = length(body)",
        ],
    },
];

fn day(n: i32) -> Date {
    date(2026, 3, 1).saturating_add(n.days())
}

/// An app with its data in a directory of its own.
struct App {
    dir: PathBuf,
    files: Files,
    store: Store,
}

impl App {
    fn new(notes: &[&str]) -> Self {
        let dir = std::env::temp_dir().join(format!("hugin-backup-{}", Uuid::now_v7()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hugin.db");
        let store = Store::open(&path, &MODULES).unwrap();
        let app = Self {
            files: Files::beside(&path),
            dir,
            store,
        };
        notes.iter().for_each(|note| app.add(note));
        app
    }

    fn add(&self, note: &str) {
        self.store
            .conn()
            .execute("INSERT INTO note (body) VALUES (?1)", [note])
            .unwrap();
    }

    fn notes(&self) -> Vec<String> {
        notes(&self.store)
    }

    fn set(&self, value: &str) {
        setting::write(self.store.conn(), "model", value).unwrap();
    }

    fn setting(&self) -> Option<String> {
        setting::read(self.store.conn(), "model", |value| Some(value.to_owned())).unwrap()
    }

    fn export(&self, today: Date, password: &str) -> Vec<u8> {
        snapshot(&self.store, &self.files).unwrap();
        let sent = seal(&self.files, &MODULES, today, password).unwrap();
        let bytes = fs::read(sent).unwrap();
        fs::write(self.files.received(), &bytes).unwrap();
        verify(&self.files).unwrap();
        record(&self.store, &self.files, today).unwrap();
        bytes
    }

    fn check(&self, file: &[u8], password: Option<&str>) -> Result<Checked, BackupError> {
        self.files.begin().unwrap();
        fs::write(self.files.received(), file).unwrap();
        check(&self.files, &MODULES, password)
    }

    fn import(&mut self, file: &[u8], password: Option<&str>, today: Date) {
        self.check(file, password).unwrap();
        self.replace(today);
    }

    fn replace(&mut self, today: Date) {
        let id = Uuid::now_v7();
        replace(&mut self.store, &self.files, &MODULES, id, today).unwrap();
    }

    fn undo(&mut self, today: Date) -> Result<(), BackupError> {
        undo(&mut self.store, &self.files, &MODULES, today)
    }

    fn can_undo(&self, today: Date) -> bool {
        status(&self.store, &self.files, today)
            .unwrap()
            .undo
            .is_some()
    }

    fn reminds(&self, first_entry: Option<Date>, today: Date) -> bool {
        reminder(&self.store, first_entry, today).unwrap().is_some()
    }

    fn replaced_files(&self) -> usize {
        fs::read_dir(self.dir.join("replaced")).unwrap().count()
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn notes(store: &Store) -> Vec<String> {
    let mut stmt = store.conn().prepare("SELECT body FROM note").unwrap();
    let rows = stmt.query_map((), |row| row.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

#[test]
fn an_export_comes_back_with_and_without_a_password() {
    let old = App::new(&["a", "b"]);
    for password in ["", "correct horse"] {
        let file = old.export(day(0), password);
        assert_eq!(password.is_empty(), file.starts_with(b"SQLite format 3\0"));

        let mut new = App::new(&["c"]);
        let password = Some(password).filter(|p| !p.is_empty());
        let checked = new.check(&file, password).unwrap();
        assert_eq!(checked.exported, day(0));
        assert_eq!(notes(&checked.store), ["a", "b"]);
        assert_eq!(new.notes(), ["c"]);
        drop(checked);

        new.replace(day(5));
        assert_eq!(new.notes(), ["a", "b"]);
        let status = status(&new.store, &new.files, day(5)).unwrap();
        assert_eq!(status.exported, Some(day(0)));
        assert_eq!(status.undo.unwrap().until, day(35));
    }
}

#[test]
fn a_password_is_asked_for_and_can_be_tried_again() {
    let app = App::new(&["a"]);
    let file = app.export(day(0), "right");
    assert!(matches!(
        app.check(&file, None),
        Err(BackupError::PasswordNeeded)
    ));
    let again = |password| check(&app.files, &MODULES, Some(password));
    assert!(matches!(again("wrong"), Err(BackupError::WrongPassword)));
    assert_eq!(notes(&again("right").unwrap().store), ["a"]);
}

#[test]
fn an_older_file_is_upgraded_and_a_newer_one_refused() {
    let app = App::new(&["four"]);
    let file = app.export(day(0), "");
    app.files.begin().unwrap();
    fs::write(app.files.received(), &file).unwrap();
    let upgraded = check(&app.files, &NEXT, None).unwrap().store;
    let size: i64 = upgraded
        .conn()
        .query_row("SELECT size FROM note", (), |row| row.get(0))
        .unwrap();
    assert_eq!(size, 4);
    drop(upgraded);

    let newer = fs::read(app.dir.join("transfer/plain")).unwrap();
    assert!(matches!(app.check(&newer, None), Err(BackupError::Newer)));
}

#[test]
fn damaged_and_foreign_files_are_refused() {
    let app = App::new(&[]);
    for _ in 0..500 {
        app.add(&"a long line of text ".repeat(10));
    }
    let plain = app.export(day(0), "");
    let sealed = app.export(day(0), "x");
    let refuses = |file: &[u8], password| match app.check(file, password) {
        Err(BackupError::Damaged) => "damaged",
        Err(BackupError::Foreign) => "foreign",
        Err(e) => panic!("{e}"),
        Ok(_) => "nothing",
    };
    for cut in [100, 5000, plain.len() / 2, plain.len() - 1] {
        assert_eq!(refuses(&plain[..cut], None), "damaged", "cut at {cut}");
    }
    for cut in [30, 150, sealed.len() / 2, sealed.len() - 1] {
        assert_eq!(
            refuses(&sealed[..cut], Some("x")),
            "damaged",
            "cut at {cut}"
        );
    }
    let mut broken = plain.clone();
    broken[8192..12288].fill(0xff);
    assert_eq!(refuses(&broken, None), "damaged");
    let mut broken = sealed.clone();
    broken[sealed.len() / 2] ^= 1;
    assert_eq!(refuses(&broken, Some("x")), "damaged");

    assert_eq!(refuses(b"", None), "foreign");
    assert_eq!(refuses(b"a letter, not a database", None), "foreign");
    // A database of another app, and Hugin's own file instead of an export of it.
    let other = app.dir.join("other.db");
    let conn = rusqlite::Connection::open(&other).unwrap();
    conn.execute_batch("CREATE TABLE a (b TEXT)").unwrap();
    assert_eq!(refuses(&fs::read(other).unwrap(), None), "foreign");
    let own = App::new(&["a"]);
    let own = fs::read(own.dir.join("hugin.db")).unwrap();
    assert_eq!(refuses(&own, None), "foreign");
    assert_eq!(app.notes().len(), 500);
}

#[test]
fn an_export_that_did_not_arrive_whole_does_not_count() {
    let app = App::new(&["a"]);
    snapshot(&app.store, &app.files).unwrap();
    let sent = fs::read(seal(&app.files, &MODULES, day(0), "").unwrap()).unwrap();
    for arrived in [&sent[..sent.len() - 1], &[], &[&sent[..], b"x"].concat()] {
        fs::write(app.files.received(), arrived).unwrap();
        assert!(matches!(verify(&app.files), Err(BackupError::NotWritten)));
    }
}

#[test]
fn undo_brings_the_replaced_data_back_for_thirty_days() {
    let file = App::new(&["new"]).export(day(0), "");
    let mut app = App::new(&["old"]);
    assert!(!app.can_undo(day(0)));
    app.import(&file, None, day(0));
    assert!(app.can_undo(day(30)));
    assert!(!app.can_undo(day(31)));
    app.add("later");

    app.undo(day(30)).unwrap();
    assert_eq!(app.notes(), ["old"]);
    assert!(!app.can_undo(day(30)));
    assert!(matches!(app.undo(day(30)), Err(BackupError::NothingToUndo)));

    app.import(&file, None, day(0));
    app.files.tidy(&app.store, day(30)).unwrap();
    assert_eq!(app.replaced_files(), 1);
    app.files.tidy(&app.store, day(31)).unwrap();
    assert_eq!(app.replaced_files(), 0);
    assert_eq!(app.notes(), ["new"]);
}

#[test]
fn settings_come_with_an_import_and_go_with_its_undo() {
    let other = App::new(&[]);
    // From before settings were exported.
    let old = other.export(day(0), "");
    other.set("theirs");
    let new = other.export(day(0), "");

    let mut app = App::new(&[]);
    app.set("mine");
    app.import(&old, None, day(0));
    assert_eq!(app.setting().unwrap(), "mine");
    app.import(&new, None, day(0));
    assert_eq!(app.setting().unwrap(), "theirs");
    app.undo(day(0)).unwrap();
    assert_eq!(app.setting().unwrap(), "mine");

    // Data that was replaced before an update of the app has none either.
    let mut app = App::new(&[]);
    app.import(&new, None, day(0));
    app.set("changed");
    app.undo(day(0)).unwrap();
    assert_eq!(app.setting().unwrap(), "changed");
}

#[test]
fn nothing_is_replaced_without_a_checked_file() {
    let mut app = App::new(&["a"]);
    app.files.begin().unwrap();
    let id = Uuid::now_v7();
    assert!(replace(&mut app.store, &app.files, &MODULES, id, day(0)).is_err());
    assert_eq!(app.notes(), ["a"]);
}

#[test]
fn only_the_last_import_can_be_undone() {
    let mut app = App::new(&["first"]);
    let second = App::new(&["second"]).export(day(0), "");
    let third = App::new(&["third"]).export(day(0), "");
    app.import(&second, None, day(1));
    app.import(&third, None, day(2));
    assert_eq!(app.replaced_files(), 1);
    app.undo(day(2)).unwrap();
    assert_eq!(app.notes(), ["second"]);
    assert!(!app.can_undo(day(2)));
}

#[test]
fn the_reminder_shows_when_the_last_export_or_first_entry_is_over_thirty_days_old() {
    let app = App::new(&[]);
    assert!(!app.reminds(None, day(500)));
    assert!(!app.reminds(Some(day(0)), day(30)));
    assert!(app.reminds(Some(day(0)), day(31)));

    snooze(&app.store, day(31)).unwrap();
    assert!(!app.reminds(Some(day(0)), day(37)));
    assert!(app.reminds(Some(day(0)), day(38)));

    app.export(day(38), "");
    assert!(!app.reminds(Some(day(0)), day(68)));
    assert!(app.reminds(Some(day(0)), day(69)));
}
