//! `Lunarlight\Problem\…`: a problem that says what happened, what it
//! means and what to do about it, under a code an application declares,
//! written as an RFC 9457 problem document, folded where it repeats, and
//! how often to try again before saying so, over the crate.
//!
//! The crate holds a code as a declaration that lives as long as the
//! program, as a registry declares each once. PHP declares one with
//! `Code::declare()`, and the extension keeps each declaration once for
//! the life of the process: declaring the same code again finds it.

mod beside;
mod code;
#[cfg(any(
    feature = "activitypub",
    feature = "ci",
    feature = "codeowners",
    feature = "config",
    feature = "gateway",
    feature = "ical",
    feature = "mail",
    feature = "messageformat",
    feature = "oauth",
    feature = "openid",
    feature = "redact",
    feature = "statement",
    feature = "token",
    feature = "toml",
    feature = "webpush"
))]
pub(crate) mod made;
mod raised;
mod retry;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::prelude::*;

use crate::identity::Classes;

pub(crate) use beside::{Came, Remedy, State, Step};
pub(crate) use code::Code;
#[cfg(debug_assertions)]
pub(crate) use code::unexplained;
pub(crate) use raised::{Problem, Repeated};
pub(crate) use retry::Retry;

/// An error that turns into the problem its reader sees. The code is the
/// caller's, because a component's error arises in many projects and each
/// has its own codes: a caller that gives different failures different
/// codes asks the error which one it is first. The errors of a component
/// whose crate explains them implement it, and so may an application's.
#[php_interface]
#[php(name = "Lunarlight\\Problem\\Explain")]
pub trait Explain {
    /// This error, explained, as the problem `code`.
    ///
    /// # Errors
    ///
    /// An `Error` where the error holds nothing to explain, as an error
    /// PHP made with no constructor would, which PHP never makes of a
    /// final class of an extension.
    fn explain(&self, code: &Code) -> Result<Problem, PhpException>;
}

/// What every refusal of the extension is, whichever component threw it:
/// `kind()`, the name of what is wrong that every language shares, which
/// one handler matches on for any of them. Each refusal holds the same
/// thing as the property `$reason`, its own enum's case where it has one.
/// No type of Rust implements it: each class's own `kind()` does, and the
/// class names the interface where the build carries `problem`, which PHP
/// registers before every class of the extension.
#[php_interface]
#[php(name = "Lunarlight\\Problem\\Refusal")]
pub trait Refusal {
    /// What is wrong, in `snake_case`, the same in every language.
    fn kind(&self) -> String;
}

/// The name of what is wrong, as the interface asks for it, which names the
/// trait in every build, as no type of Rust does.
const _: fn(&(dyn Refusal + 'static)) -> String = <dyn Refusal>::kind;

/// How the extension asks an error to explain itself. A build that carries
/// no other component whose crate explains its errors still declares the
/// interface, for an application's own, and this is where the trait is
/// named in every build.
const _: fn(&(dyn Explain + 'static), &Code) -> Result<Problem, PhpException> =
    <dyn Explain>::explain;

#[cfg(any(
    feature = "codegen",
    feature = "codeowners",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "http",
    feature = "ical",
    feature = "ident",
    feature = "json",
    feature = "jsonld",
    feature = "locale",
    feature = "merge",
    feature = "messageformat",
    feature = "openid",
    feature = "redact",
    feature = "schedule",
    feature = "sse",
    feature = "statement",
    feature = "yaml"
))]
/// `error` explained as its crate explains it, under `code`: what the
/// error of a component whose crate explains its errors answers when PHP
/// asks it to explain itself.
pub(crate) fn explained(error: &impl lunarlight_problem::Explain, code: &Code) -> Problem {
    Problem::of(error.explain(code.held()))
}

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
        .interface::<PhpInterfaceExplain>()
        .interface::<PhpInterfaceRefusal>()
        .enumeration::<Severity>()
        .enumeration::<State>()
        .enumeration::<Came>()
        .identity_class::<Code>()
        .identity_class::<Remedy>()
        .identity_class::<Step>()
        .identity_class::<Problem>()
        .identity_class::<Repeated>()
        .identity_class::<Retry>()
}
