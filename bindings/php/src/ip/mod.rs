//! `Lunarlight\Ip\…`: IP addresses and the ranges they are listed in, each
//! read one way and written one way, over the crate.
//!
//! A text is read as UTF-8, each piece that is none read as U+FFFD, which
//! no address holds, so such a text is refused as the crate refuses it. An
//! address is written as the crate writes it, as RFC 5952 recommends, and a
//! refusal holds the kind of fault alone, nothing of the text.

mod address;
mod error;
mod range;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use address::{Address, Carried, Form, Special};
pub(crate) use error::{IpError, Reason};
pub(crate) use range::Range;

use crate::cases;
use crate::identity::Classes;
use crate::says::{self, Says};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Form>()
        .identity_class::<IpError>()
        .identity_class::<Address>()
        .identity_class::<Carried>()
        .identity_class::<Special>()
        .identity_class::<Range>()
}

/// `Reason`, whose cases say what they mean, which `#[php_impl]` cannot
/// give a case.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::register::<Reason>(vec![says::method::<Reason>()])
}

/// `Reason::says()`: what the reason means, in the crate's words.
impl Says for Reason {
    fn said(self) -> String {
        self.read().to_string()
    }
}
