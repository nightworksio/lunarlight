//! `Lunarlight\Doctor\…`: a doctor's report, from what its checks found,
//! over the bridge's `doctor`.
//!
//! A `Check` is one check and what it found: how it came out, a `Status`,
//! what it means and what to do about it, the `Location` it points at and
//! the `Evidence` it saw. A `Report` holds the checks of one doctor and
//! renders them seven ways, for a person, for a program and for a CI.
//!
//! What a check saw may be a credential, so it is held as a `SecretText` and
//! handed over by a method alone. Each secret of it is lent to the bridge
//! beside the report, and no rendering shows one.
//!
//! A report names files and quotes what a check read, which on some hosts is
//! no UTF-8: each text is read with U+FFFD for what is not, so that a check
//! is reported whatever it is about.

mod finding;
mod report;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::prelude::*;

use crate::identity::Classes;

pub(crate) use finding::{Check, Evidence, Location};
pub(crate) use report::{ExitCodes, Report};

/// How a check came out, the worst first, by the word every language spells
/// it with.
#[php_enum]
#[php(name = "Lunarlight\\Doctor\\Status")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Something is wrong, and has to be put right.
    #[php(value = "fail")]
    Fail,
    /// Something is off, and nothing stops for it.
    #[php(value = "warn")]
    Warn,
    /// It holds.
    #[php(value = "ok")]
    Ok,
    /// It was not looked at.
    #[php(value = "skip")]
    Skip,
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Status>()
        .identity_class::<Location>()
        .identity_class::<Evidence>()
        .identity_class::<Check>()
        .identity_class::<ExitCodes>()
        .identity_class::<Report>()
}

/// `bytes` as a text of a report, with U+FFFD for what is not UTF-8.
fn text(bytes: BinarySlice<u8>) -> String {
    let bytes: &[u8] = bytes.into();
    String::from_utf8_lossy(bytes).into_owned()
}
