//! `Lunarlight\Glob\…`: globs over paths, `*`, `?` and `**`, matched in
//! bounded time, what each wildcard took of a path, and paths kept below
//! their root, over the crate.
//!
//! A glob and a path are UTF-8 text, as the crate reads them: PHP refuses
//! a string that is not as it refuses a parameter of another type. Each
//! names files, never a secret, so a glob prints as it is written, and a
//! refusal holds a number at most.

mod captures;
mod error;
mod options;
mod pattern;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use captures::{Candidate, Capture, Captures, Wildcard};
pub(crate) use error::{GlobError, Reason};
pub(crate) use options::{Limits, Options};
pub(crate) use pattern::Glob;

use crate::cases;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Wildcard>()
        .class::<GlobError>()
        .class::<Limits>()
        .class::<Options>()
        .class::<Glob>()
        .class::<Captures>()
        .class::<Capture>()
        .class::<Candidate>()
}

/// `Reason`, one of whose cases is named `Parent`, as PHP names a class's
/// parent, which `#[php_enum]` refuses a case.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::register::<Reason>(Vec::new())
}
