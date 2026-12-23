//! Why Garmin gave no data. None of it holds the key, the token or an answer.

const HOUR: i64 = 3_600_000;

/// How long to wait when Garmin does not say.
const WAIT: i64 = HOUR;

/// The longest wait that is believed.
const LONGEST_WAIT: i64 = 24 * HOUR;

#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum Failure {
    #[error("no connection")]
    Offline,
    #[error("Garmin rejects the key")]
    KeyRejected,
    #[error("Garmin does not answer as expected")]
    NotAnswering,
    /// Nothing is fetched before `until`, in UTC milliseconds.
    #[error("too many requests")]
    TooManyRequests { until: i64 },
}

#[derive(Debug, thiserror::Error)]
pub enum GarminError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Failed(#[from] Failure),
}

impl Failure {
    /// Whether Garmin asked to wait. A wait far ahead means the phone's clock was changed.
    pub(crate) fn holds_back(self, now: i64) -> bool {
        matches!(self, Self::TooManyRequests { until } if (1..=LONGEST_WAIT).contains(&(until - now)))
    }

    pub(crate) fn of_status(status: u16, retry_after: Option<&str>, now: i64) -> Option<Self> {
        match status {
            200..=299 => None,
            401 => Some(Self::KeyRejected),
            429 => {
                let asked = retry_after.and_then(|s| s.trim().parse::<u32>().ok());
                let wait = asked.map_or(WAIT, |s| (i64::from(s) * 1000).clamp(WAIT, LONGEST_WAIT));
                Some(Self::TooManyRequests { until: now + wait })
            }
            _ => Some(Self::NotAnswering),
        }
    }

    pub(crate) fn of_transport(error: &ureq::Error) -> Self {
        use std::io::ErrorKind;
        use ureq::{Error, Timeout};
        match error {
            // How TLS reports a certificate it does not trust.
            Error::Io(e) if e.kind() == ErrorKind::InvalidData => Self::NotAnswering,
            Error::Io(_)
            | Error::HostNotFound
            | Error::ConnectionFailed
            | Error::Timeout(Timeout::Resolve | Timeout::Connect) => Self::Offline,
            _ => Self::NotAnswering,
        }
    }
}
