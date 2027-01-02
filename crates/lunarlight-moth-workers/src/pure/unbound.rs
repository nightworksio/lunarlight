//! A binding the Worker does not have.

use std::error::Error;
use std::fmt;

/// A binding, a variable or a secret the Worker does not have.
///
/// It names the binding, which is the Worker's configuration and no value
/// of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Unbound(String);

impl Unbound {
    /// That the Worker has no binding `name`.
    pub(crate) fn named(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// The name the Worker has no binding of.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.0
    }

    /// The error's kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unbound"
    }
}

impl fmt::Display for Unbound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the Worker has no binding `{}`", self.0)
    }
}

impl Error for Unbound {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_binding_that_is_not_there_is_named() {
        let unbound = Unbound::named("DB");
        assert_eq!((unbound.name(), unbound.kind()), ("DB", "unbound"));
        assert_eq!(unbound.to_string(), "the Worker has no binding `DB`");
    }
}
