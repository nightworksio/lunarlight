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

use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::flags::DataType;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

pub(crate) use address::{Address, Carried, Form, Special};
pub(crate) use error::{IpError, Reason};
pub(crate) use range::Range;

use crate::cases;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Form>()
        .class::<IpError>()
        .class::<Address>()
        .class::<Carried>()
        .class::<Special>()
        .class::<Range>()
}

/// `Reason`, whose cases say what they mean, which `#[php_impl]` cannot
/// give a case.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let says = FunctionBuilder::new("says", says).returns(DataType::String, false, false);
    cases::register::<Reason>(vec![says])
}

/// `Reason::says()`: what the reason means, in the crate's words.
extern "C" fn says(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let said = cases::this::<Reason>(call).map(|reason| reason.read().to_string());
        cases::answer(answered, said);
    });
}
