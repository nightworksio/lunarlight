//! `Lunarlight\Webhook\Refused`: why a delivery is refused.
//!
//! A refusal says what is wrong in the engine's words, and nothing an
//! attacker can use: never which byte of a signature differed, and never a
//! value that was presented. What a store threw may quote what it connects
//! with, so a refusal of a store keeps it withheld, by `secret`'s rule.
//! Each holds the crate's refusal, which explains it.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ClassBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendObject};
use ext_php_rs::zend::ce;
use lunarlight_withheld::withheld_text;

use super::enums::{Reason, Timing, told};
use crate::openid::refusing::{self, Refusing};
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::Made;
use crate::{calling, entries, failure};

/// Why a delivery is refused. Answer every one the same way, such as with
/// a 401, and keep the reason for your own log.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Webhook\\Refused")]
#[php(extends(ce = entries::runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = CONSTRUCTED)]
#[derive(Default)]
pub struct Refused {
    reason: Reason,
    what: Option<String>,
    timing: Option<Timing>,
    /// The crate's refusal, which explains it. None where PHP made the
    /// object with no constructor, which it never does of a final class of
    /// an extension.
    refusal: Option<lunarlight_webhook::VerifyError>,
}

#[php_impl]
impl Refused {
    /// Why.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// What it is about: the header or the claim, or what a store said,
    /// withheld. Nothing where the reason names nothing.
    #[php(getter)]
    pub fn get_what(&self) -> Option<String> {
        self.what.clone()
    }

    /// Which time is not accepted, where that is the reason.
    #[php(getter)]
    pub fn get_timing(&self) -> Option<Timing> {
        self.timing
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }

    /// The refusal of a delivery whose store threw `failed`: what it said is
    /// kept withheld, here and in the exception before the refusal, which
    /// stands in for `failed`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `failed` is no `Throwable`, and whatever its
    /// `getMessage()` throws.
    #[php(sensitive(failed))]
    pub fn unkept(failed: &ZendObject) -> Result<ZBox<ZendClassObject<Refused>>, PhpException> {
        unkept(failed)?.object()
    }
}

/// How PHP constructs it, which the extension adds to its class with
/// `said()`.
const CONSTRUCTED: fn(ClassBuilder) -> ClassBuilder = refusing::constructor::<Refused>;

impl Refusing for Refused {
    type Reason = Reason;

    fn holding(
        reason: Reason,
        what: Option<String>,
        timing: Option<Timing>,
        refusal: lunarlight_webhook::VerifyError,
    ) -> Self {
        Self {
            reason,
            what,
            timing,
            refusal: Some(refusal),
        }
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Refused {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}

/// The refusal of a delivery whose store threw `failed`.
///
/// # Errors
///
/// A `TypeError` where `failed` is no `Throwable`. Its `getMessage()` is
/// final and throws nothing.
pub(crate) fn unkept(failed: &ZendObject) -> Result<Made<Refused>, PhpException> {
    if !failed.instance_of(ce::throwable()) {
        return Err(failure::type_error("what failed is a Throwable"));
    }
    let class = failed.get_class_name().map_err(PhpException::from)?;
    let message = calling::method(failed, "getMessage", &[]).ok();
    let message = message.ok_or_else(failure::thrown)?;
    let message = message.str().unwrap_or_default();
    let said = withheld_text(&format!("{class}: {message}"));
    let previous = failure::new("RuntimeException", &[&said.as_str()])?;
    let refusal = told(Reason::Unkept, &said, None);
    Ok(refusing::made(
        Reason::Unkept,
        Some(said),
        None,
        refusal,
        Some(previous),
    ))
}
