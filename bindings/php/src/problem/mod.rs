//! `Lunarlight\Problem\…`: a problem that says what happened, what it
//! means and what to do about it, under a code an application declares,
//! written as an RFC 9457 problem document, folded where it repeats, and
//! how often to try again before saying so, over the crate.
//!
//! The crate holds a code as a declaration that lives as long as the
//! program, as a registry declares each once. PHP declares one with
//! `Code::declare()`, and the extension keeps each declaration once for
//! the life of the process: declaring the same code again finds it.

mod code;
mod raised;
mod retry;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::prelude::*;

pub(crate) use code::Code;
pub(crate) use raised::{Problem, Repeated};
pub(crate) use retry::Retry;

/// How much a problem matters, by the word every language spells it with.
#[php_enum]
#[php(name = "Lunarlight\\Problem\\Severity")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// For the record: nothing has to be done.
    #[php(value = "advisory")]
    Advisory,
    /// Something is off, and will become a problem if nothing is done.
    #[php(value = "warning")]
    Warning,
    /// Something failed: the default.
    #[php(value = "error")]
    Error,
    /// Something failed that stops more than itself.
    #[php(value = "critical")]
    Critical,
}

impl Severity {
    /// The crate's severity this case is.
    pub(crate) const fn read(self) -> lunarlight_problem::Severity {
        match self {
            Self::Advisory => lunarlight_problem::Severity::Advisory,
            Self::Warning => lunarlight_problem::Severity::Warning,
            Self::Error => lunarlight_problem::Severity::Error,
            Self::Critical => lunarlight_problem::Severity::Critical,
        }
    }

    /// The case the crate's severity is, by its word.
    pub(crate) fn of(severity: lunarlight_problem::Severity) -> Self {
        Self::try_from(severity.as_str()).unwrap_or(Self::Error)
    }
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Severity>()
        .class::<Code>()
        .class::<Problem>()
        .class::<Repeated>()
        .class::<Retry>()
}
