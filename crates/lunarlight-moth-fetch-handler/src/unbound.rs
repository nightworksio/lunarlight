//! Why a port is not there, and why no client was made of one.

use std::error::Error;
use std::fmt;

use lunarlight_egress::HostedError;

/// A port the JavaScript did not hand in.
///
/// It names the port, and of a port asked by a name the name, which is the
/// application's choice and no value of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnboundPort(String);

impl UnboundPort {
    /// That the port `name` was not handed in.
    pub(crate) fn named(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// The port it was handed none of, as `secret(TOKEN)` or `vars.REGION`
    /// names one asked by a name.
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

impl fmt::Display for UnboundPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no port `{}` was handed in", self.0)
    }
}

impl Error for UnboundPort {}

/// A client of the egress that could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PortError {
    /// The port it sends through was not handed in.
    Unbound(UnboundPort),
    /// The policy asks what the port cannot keep.
    Unkept(HostedError),
}

impl PortError {
    /// The error's kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unbound(_) => "unbound",
            Self::Unkept(_) => "unkept",
        }
    }
}

impl From<UnboundPort> for PortError {
    fn from(unbound: UnboundPort) -> Self {
        Self::Unbound(unbound)
    }
}

impl From<HostedError> for PortError {
    fn from(unkept: HostedError) -> Self {
        Self::Unkept(unkept)
    }
}

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unbound(unbound) => unbound.fmt(f),
            Self::Unkept(unkept) => unkept.fmt(f),
        }
    }
}

impl Error for PortError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unbound(unbound) => Some(unbound),
            Self::Unkept(unkept) => Some(unkept),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_that_is_not_there_is_named() {
        let unbound = UnboundPort::named("vars.REGION");
        assert_eq!((unbound.name(), unbound.kind()), ("vars.REGION", "unbound"));
        assert_eq!(unbound.to_string(), "no port `vars.REGION` was handed in");
    }

    #[test]
    fn a_client_that_was_not_made_says_what_its_reason_says() {
        for (unported, kind, said) in [
            (
                PortError::from(UnboundPort::named("fetch")),
                "unbound",
                "no port `fetch` was handed in".to_owned(),
            ),
            (
                PortError::from(HostedError::Pins),
                "unkept",
                HostedError::Pins.to_string(),
            ),
        ] {
            assert_eq!(unported.kind(), kind);
            assert_eq!(unported.to_string(), said);
            assert_eq!(unported.source().map(ToString::to_string), Some(said));
        }
    }
}
