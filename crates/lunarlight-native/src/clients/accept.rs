//! What went wrong with an accept, and whose it was.

use std::io::{Error, ErrorKind};

/// Whether `error`, from accepting a connection, says that its own client
/// gave up on it before it was accepted.
///
/// That says nothing of the next one, and the next is accepted at once. Any
/// other failure, as where no file handle is left, is there at the next
/// accept too, so a server rests after it and does not spin. One that rested
/// after this one as well would be deaf for as long as a client cared to
/// keep it so.
///
/// ```
/// use std::io::{Error, ErrorKind};
///
/// use lunarlight_native::clients::given_up;
///
/// assert!(given_up(&Error::from(ErrorKind::ConnectionAborted)));
/// assert!(!given_up(&Error::from(ErrorKind::OutOfMemory)));
/// ```
#[must_use]
pub fn given_up(error: &Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset | ErrorKind::Interrupted
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_its_client_gave_up_on_is_told_from_a_failure() {
        for kind in [
            ErrorKind::ConnectionAborted,
            ErrorKind::ConnectionReset,
            ErrorKind::Interrupted,
        ] {
            assert!(given_up(&kind.into()), "{kind}");
        }
        assert!(!given_up(&ErrorKind::OutOfMemory.into()));
    }
}
