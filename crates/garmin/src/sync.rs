//! The sync and the import. The store is only locked to read and write, never during a request.
//! Whatever was fetched is saved at once, and saving it again changes nothing, so both can be
//! stopped at any moment. The caller runs [`check_key`], [`sync`] and [`import_step`] one at a time.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use hugin_store::Store;
use jiff::civil::Date;
use serde_json::Value;

use crate::plan::{Kind, Range, Trigger, is_due, next_import, requests, sync_range};
use crate::state::{self, Import, Status, progress, status};
use crate::tables::{delete, missing, oldest_data, save};
use crate::{Client, Failure, GarminError, Token};

/// The time between two requests.
pub const PAUSE: Duration = Duration::from_secs(1);

#[derive(Debug, PartialEq)]
pub enum Synced {
    Yes,
    /// Garmin did not answer for some kinds of data; the others are synced and can be imported.
    Partly,
    /// The trigger did not call for a sync now.
    NotDue,
}

/// Checks a newly entered key with one request. The caller stores the key only if this succeeds,
/// and the token with it, then calls [`key_stored`]. Never at the same time as [`sync`] or [`import_step`].
pub fn check_key(
    store: &Mutex<Store>,
    key: &str,
    today: Date,
    now: i64,
    pause: fn(),
) -> Result<Token, GarminError> {
    refuse_while_waiting(&status(lock(store).conn(), today)?, now)?;
    let mut client = Client::new(key, None, now, pause);
    let result = client.sign_in();
    // Counts for everything that asks Garmin. Any other failure is only about this key.
    if let Err(failure @ Failure::TooManyRequests { .. }) = result {
        state::failed(lock(store).conn(), failure)?;
    }
    result?;
    Ok(client.token().cloned().ok_or(Failure::NotAnswering)?)
}

/// Forgets what Garmin said about the key before, once a new one is checked and stored.
pub fn key_stored(store: &Store) -> Result<(), GarminError> {
    Ok(state::succeeded(store.conn())?)
}

/// Fetches the last two weeks, or everything since the last sync if that is longer ago. Never at
/// the same time as [`import_step`] or [`check_key`].
pub fn sync(
    store: &Mutex<Store>,
    client: &mut Client,
    trigger: Trigger,
    today: Date,
    now: i64,
) -> Result<Synced, GarminError> {
    let before = {
        let store = lock(store);
        let status = status(store.conn(), today)?;
        refuse_while_waiting(&status, now)?;
        if !is_due(&status, trigger, now)? {
            return Ok(Synced::NotDue);
        }
        progress(store.conn())?
    };
    let mut failed = 0;
    for kind in Kind::ALL {
        let synced_day = before.iter().find(|p| p.kind == kind).map(|p| p.synced_day);
        match sync_kind(
            store,
            client,
            kind,
            sync_range(today, synced_day),
            synced_day,
        ) {
            // With a token Garmin did sign in, so it may be about this kind only.
            Err(GarminError::Failed(Failure::NotAnswering)) if client.token().is_some() => {
                state::stuck(lock(store).conn(), kind)?;
                failed += 1;
            }
            result => {
                noting_no_answer(store, now, result)?;
                if kind == Kind::Daily {
                    state::daily_synced(lock(store).conn(), now)?;
                }
            }
        }
    }
    if failed == Kind::ALL.len() {
        state::unanswered(lock(store).conn(), now)?;
        return Err(Failure::NotAnswering.into());
    }
    state::finished(lock(store).conn(), failed == 0, now)?;
    Ok(if failed == 0 {
        Synced::Yes
    } else {
        Synced::Partly
    })
}

fn sync_kind(
    store: &Mutex<Store>,
    client: &mut Client,
    kind: Kind,
    range: Range,
    before: Option<Date>,
) -> Result<(), GarminError> {
    for part in requests(kind, range) {
        let mut fetched = client.fetch(kind, part);
        let mut gone = Vec::new();
        if let (Kind::Activities, Ok(activities)) = (kind, &fetched) {
            gone = missing(lock(store).conn(), part, activities)?;
        }
        if !gone.is_empty() {
            fetched = fetched.and_then(|activities| client.confirm(part, activities));
        }
        save_fetched(store, kind, fetched, |conn, activities| {
            if !gone.is_empty() {
                delete(conn, &missing(conn, part, activities)?)?;
            }
            Ok(())
        })?;
    }
    state::synced(lock(store).conn(), kind, range, before)?;
    Ok(())
}

/// Fetches the next older part of the history: up to a year of one kind, a month of sleep.
/// To be repeated while it returns [`Import::Reached`]. A kind that fails is left out until the
/// next sync; it is an error only when no other is left. Never at the same time as [`sync`] or
/// [`check_key`].
pub fn import_step(
    store: &Mutex<Store>,
    client: &mut Client,
    today: Date,
    now: i64,
) -> Result<Import, GarminError> {
    let next = {
        let store = lock(store);
        let status = status(store.conn(), today)?;
        refuse_while_waiting(&status, now)?;
        if status.key_rejected {
            return Err(Failure::KeyRejected.into());
        }
        let mut progress = progress(store.conn())?;
        progress.retain(|p| !p.stuck);
        let next = next_import(
            &state::reached(&progress),
            oldest_data(store.conn())?,
            today,
        );
        if next.is_none() && matches!(status.import, Import::Reached(_)) {
            state::failed(store.conn(), Failure::NotAnswering)?;
            if !progress.is_empty() {
                state::partly(store.conn())?;
            }
            return Err(Failure::NotAnswering.into());
        }
        next
    };
    if let Some((kind, range)) = next {
        let fetched = client.fetch(kind, range);
        let saved = save_fetched(store, kind, fetched, |conn, _| {
            state::imported(conn, kind, range)
        });
        match saved {
            Err(GarminError::Failed(Failure::NotAnswering)) if client.token().is_some() => {
                state::stuck(lock(store).conn(), kind)?;
            }
            result => noting_no_answer(store, now, result)?,
        }
    }
    Ok(status(lock(store).conn(), today)?.import)
}

/// Saves one answer in one transaction, together with what `also` notes about it, or its failure.
fn save_fetched(
    store: &Mutex<Store>,
    kind: Kind,
    fetched: Result<Vec<Value>, Failure>,
    also: impl FnOnce(&rusqlite::Connection, &[Value]) -> rusqlite::Result<()>,
) -> Result<(), GarminError> {
    let store = lock(store);
    let records = match fetched {
        Ok(records) => records,
        Err(failure) => {
            state::failed(store.conn(), failure)?;
            return Err(failure.into());
        }
    };
    let tx = store.conn().unchecked_transaction()?;
    save(&tx, kind, &records)?;
    also(&tx, &records)?;
    state::succeeded(&tx)?;
    tx.commit()?;
    Ok(())
}

/// Notes when Garmin did not even answer the sign-in, so that [`is_due`] knows.
fn noting_no_answer(
    store: &Mutex<Store>,
    now: i64,
    result: Result<(), GarminError>,
) -> Result<(), GarminError> {
    if let Err(GarminError::Failed(Failure::NotAnswering)) = result {
        state::unanswered(lock(store).conn(), now)?;
    }
    result
}

fn refuse_while_waiting(status: &Status, now: i64) -> Result<(), Failure> {
    match status.failure {
        Some(failure) if failure.holds_back(now) => Err(failure),
        _ => Ok(()),
    }
}

fn lock(store: &Mutex<Store>) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(PoisonError::into_inner)
}
