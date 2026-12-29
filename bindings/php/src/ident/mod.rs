//! `Lunarlight\Ident\…`: the standard identifiers a business is given or
//! asked for, each checked by its issuer's rule and written in its normal
//! form, over the crate.
//!
//! A text is read as UTF-8, each piece that is none read as U+FFFD, which
//! no identifier holds, so such a text is refused as the crate refuses a
//! character none is written with. What an identifier is written as, and
//! its parts, are read once, when it is read, and held as plain values. A
//! refusal holds the identifier and the kind of fault alone, nothing of the
//! text: an account, a phone number and a sole trader's VAT number are a
//! person's data, and a refusal is the thing most often printed.

mod codes;
mod error;
mod phone;
mod sums;
mod vat;

use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::flags::DataType;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

pub(crate) use codes::{Gtin, Iban, Kvk, Postcode, Restricted};
pub(crate) use error::{IdentError, Reason, Scheme};
pub(crate) use phone::{Dialling, Phone};
pub(crate) use sums::{Reading, Sums};
pub(crate) use vat::{Country, Vat};

use crate::cases;
use crate::identity::Classes;
use crate::says::{self, Says};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Restricted>()
        .identity_class::<IdentError>()
        .identity_class::<Gtin>()
        .identity_class::<Iban>()
        .identity_class::<Kvk>()
        .identity_class::<Postcode>()
        .identity_class::<Vat>()
        .identity_class::<Dialling>()
        .identity_class::<Phone>()
        .identity_class::<Reading>()
        .identity_class::<Sums>()
}

/// `Reason`, `Scheme` and `Country`, whose cases have methods, which
/// `#[php_impl]` cannot give a case.
///
/// # Errors
///
/// Where PHP refuses an enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let called = FunctionBuilder::new("called", called).returns(DataType::String, false, false);
    let iso = FunctionBuilder::new("iso", iso).returns(DataType::String, false, false);
    cases::register::<Reason>(vec![says::method::<Reason>()])
        .and_then(|()| cases::register::<Scheme>(vec![says::method::<Scheme>(), called]))
        .and_then(|()| cases::register::<Country>(vec![iso]))
}

/// `Reason::says()`: what is wrong, without which identifier, in the
/// crate's words.
impl Says for Reason {
    fn said(self) -> String {
        self.read().to_string()
    }
}

/// `Scheme::says()`: what one is called in a sentence, `an IBAN`.
impl Says for Scheme {
    fn said(self) -> String {
        self.read().to_string()
    }
}

/// `Scheme::called()`: what one is called after "the", `IBAN`.
extern "C" fn called(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let scheme = cases::this::<Scheme>(call);
        cases::answer(answered, scheme.map(|scheme| scheme.read().called()));
    });
}

/// `Country::iso()`: the country's code in ISO 3166-1, as an address writes
/// it, `GR` for Greece.
extern "C" fn iso(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let country = cases::this::<Country>(call).and_then(Country::read);
        cases::answer(answered, country.map(lunarlight_ident::Country::iso));
    });
}
