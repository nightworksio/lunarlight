//! Why a socket took nothing.

use std::error::Error;
use std::fmt;

use lunarlight_withheld::Quoted;

/// Why a socket took nothing, as the runtime said, with every
/// credential in its words withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsent(Quoted);

impl Unsent {
    /// What the runtime said.
    pub(crate) const fn quoting(said: Quoted) -> Self {
        Self(said)
    }

    /// The error's kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unsent"
    }
}

impl fmt::Display for Unsent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the connection took nothing: {}", self.0)
    }
}

impl Error for Unsent {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_socket_that_took_nothing_says_why() {
        let unsent = Unsent::quoting(Quoted::new("it is closed"));
        assert_eq!(unsent.kind(), "unsent");
        assert_eq!(
            unsent.to_string(),
            "the connection took nothing: it is closed"
        );
    }
}
