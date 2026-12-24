//! The page about the user, and the lines Claude proposes for it.

use hugin_store::{Store, setting};
use rusqlite::OptionalExtension;
use uuid::Uuid;

use crate::CoachError;

const ABOUT: &str = "coach_about";

/// The most characters of the page.
pub const MOST_ABOUT: u32 = 4000;

/// A line that changes the page once the user accepts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub id: String,
    pub line: String,
    /// The line it stands for. None if it is added.
    pub replaces: Option<String>,
    pub decision: Decision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Open,
    /// The page has it already, lost the line it replaces, or has no room for it any more.
    Outdated,
    Accepted,
    Declined,
}

/// What Claude proposes, before it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub line: String,
    pub replaces: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Misfit {
    /// The page has the line already.
    Known,
    /// The line it replaces is not there.
    Gone,
    TooLong,
}

impl Line {
    /// Trimmed, or what is wrong with it for Claude. None if the page has it already.
    pub fn checked(self, about: &str) -> Result<Option<Self>, String> {
        let trimmed = |text: String| text.trim().to_owned();
        let line = Self {
            line: trimmed(self.line),
            replaces: self.replaces.map(trimmed).filter(|line| !line.is_empty()),
        };
        if line.line.is_empty() {
            return Err("it is empty".to_owned());
        }
        if line.line.lines().count() > 1 {
            return Err("it has more than one line".to_owned());
        }
        match line.applied(about) {
            Ok(_) => Ok(Some(line)),
            Err(Misfit::Known) => Ok(None),
            Err(Misfit::Gone) => {
                Err("the page has no line such as the one in `replaces`".to_owned())
            }
            Err(Misfit::TooLong) => Err(format!(
                "the page would be longer than {MOST_ABOUT} characters, so it has to be shorter or \
                 replace another"
            )),
        }
    }

    /// The page with it.
    pub fn applied(&self, about: &str) -> Result<String, Misfit> {
        let mut lines: Vec<_> = about.trim_end().lines().collect();
        if lines.iter().any(|line| line.trim() == self.line) {
            return Err(Misfit::Known);
        }
        match &self.replaces {
            Some(old) => {
                let mut same = lines.iter_mut().filter(|line| line.trim() == old.trim());
                *same.next().ok_or(Misfit::Gone)? = &self.line;
            }
            None => lines.push(&self.line),
        }
        let page = lines.join("\n");
        (about_length(&page) <= MOST_ABOUT)
            .then_some(page)
            .ok_or(Misfit::TooLong)
    }
}

/// How many characters of [`MOST_ABOUT`] a page takes.
pub fn about_length(text: &str) -> u32 {
    let length = text.trim_end().chars().count();
    u32::try_from(length).unwrap_or(u32::MAX)
}

/// Empty until something is entered.
pub fn about(store: &Store) -> Result<String, CoachError> {
    let about = setting::read(store.conn(), ABOUT, |text| Some(text.to_owned()))?;
    Ok(about.unwrap_or_default())
}

pub fn set_about(store: &Store, text: &str) -> Result<(), CoachError> {
    if about_length(text) > MOST_ABOUT {
        return Err(CoachError::AboutTooLong { high: MOST_ABOUT });
    }
    Ok(setting::write(store.conn(), ABOUT, text.trim_end())?)
}

/// Those made with the answer to `question`, in their order.
pub(crate) fn of_question(store: &Store, question: &str) -> Result<Vec<Proposal>, CoachError> {
    let about = about(store)?;
    let mut stmt = store.conn().prepare(
        "SELECT id, line, replaces, decision FROM coach_about_proposal
         WHERE question = ?1 ORDER BY id",
    )?;
    let proposals = stmt.query_map([question], |row| {
        let decision: Option<String> = row.get(3)?;
        let line = Line {
            line: row.get(1)?,
            replaces: row.get(2)?,
        };
        Ok(Proposal {
            id: row.get(0)?,
            decision: match decision.as_deref() {
                Some("accepted") => Decision::Accepted,
                Some(_) => Decision::Declined,
                None if line.applied(&about).is_err() => Decision::Outdated,
                None => Decision::Open,
            },
            line: line.line,
            replaces: line.replaces,
        })
    })?;
    Ok(proposals.collect::<Result<_, _>>()?)
}

pub(crate) fn add(
    store: &Store,
    new_id: fn() -> Uuid,
    now: i64,
    question: &str,
    lines: &[Line],
) -> Result<(), CoachError> {
    for line in lines {
        store.conn().execute(
            "INSERT INTO coach_about_proposal (id, question, line, replaces, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            (
                new_id().to_string(),
                question,
                &line.line,
                &line.replaces,
                now,
            ),
        )?;
    }
    Ok(())
}

/// Changes the page as proposed. Does nothing once the proposal is decided.
pub fn accept(store: &Store, now: i64, id: &str) -> Result<(), CoachError> {
    let line = store.conn().query_row(
        "SELECT line, replaces FROM coach_about_proposal WHERE id = ?1 AND decision IS NULL",
        [id],
        |row| {
            Ok(Line {
                line: row.get(0)?,
                replaces: row.get(1)?,
            })
        },
    );
    let Some(line) = line.optional()? else {
        return Ok(());
    };
    let page = line
        .applied(&about(store)?)
        .map_err(|misfit| match misfit {
            Misfit::Known | Misfit::Gone => CoachError::ProposalOutdated,
            Misfit::TooLong => CoachError::AboutTooLong { high: MOST_ABOUT },
        })?;
    let tx = store.conn().unchecked_transaction()?;
    set_about(store, &page)?;
    decide(store, now, id, "accepted")?;
    Ok(tx.commit()?)
}

pub fn decline(store: &Store, now: i64, id: &str) -> Result<(), CoachError> {
    decide(store, now, id, "declined")
}

fn decide(store: &Store, now: i64, id: &str, decision: &str) -> Result<(), CoachError> {
    store.conn().execute(
        "UPDATE coach_about_proposal SET decision = ?1, updated_at = ?2
         WHERE id = ?3 AND decision IS NULL",
        (decision, now, id),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_fits_the_page() {
        let page = "Likes trails\n  Knee surgery in 2019 ";
        let line = |line: &str, replaces: Option<&str>| Line {
            line: line.to_owned(),
            replaces: replaces.map(str::to_owned),
        };
        let old = "Knee surgery in 2019";
        for (proposed, expected) in [
            (line(" Runs early ", None), line("Runs early", None)),
            (line("Runs early", Some(" ")), line("Runs early", None)),
            (
                line("Knee is fine", Some(old)),
                line("Knee is fine", Some(old)),
            ),
        ] {
            assert_eq!(proposed.checked(page), Ok(Some(expected)));
        }
        assert_eq!(line("Likes trails", Some(old)).checked(page), Ok(None));
        for wrong in [
            line(" ", None),
            line("One\nTwo", None),
            line("New", Some("Something else")),
            line(&"x".repeat(4000), None),
        ] {
            assert!(wrong.clone().checked(page).is_err(), "{wrong:?}");
        }
    }
}
