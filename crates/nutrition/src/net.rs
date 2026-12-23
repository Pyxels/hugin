//! What the network clients share.

use std::io::ErrorKind;

use ureq::{Error, Timeout};

/// Whether a request failed for want of a connection, and not because of what was at its end.
pub(crate) fn is_offline(error: &Error) -> bool {
    match error {
        // How TLS reports a certificate it does not trust.
        Error::Io(e) => e.kind() != ErrorKind::InvalidData,
        Error::HostNotFound | Error::ConnectionFailed => true,
        Error::Timeout(at) => {
            matches!(at, Timeout::Resolve | Timeout::Connect | Timeout::SendBody)
        }
        _ => false,
    }
}
