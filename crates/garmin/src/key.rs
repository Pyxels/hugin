//! How long the key is valid. Garmin does not say, so it is what was chosen on entry.

use jiff::ToSpan;
use jiff::civil::Date;

const HINT_DAYS: i32 = 7;

#[derive(Debug, Clone, Copy)]
pub enum Validity {
    Days30,
    Days90,
    Days180,
    Year,
}

impl Validity {
    pub fn expires_on(self, entered: Date) -> Date {
        entered.saturating_add(match self {
            Self::Days30 => 30.days(),
            Self::Days90 => 90.days(),
            Self::Days180 => 180.days(),
            Self::Year => 1.year(),
        })
    }
}

/// Why the key needs attention.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyHint {
    Rejected,
    Expired,
    /// Days left, 0 on the last one.
    Expires(u32),
}

pub fn key_hint(expires_on: Date, key_rejected: bool, today: Date) -> Option<KeyHint> {
    match (expires_on - today).get_days() {
        ..0 => Some(KeyHint::Expired),
        _ if key_rejected => Some(KeyHint::Rejected),
        left @ 0..=HINT_DAYS => Some(KeyHint::Expires(left as u32)),
        _ => None,
    }
}
