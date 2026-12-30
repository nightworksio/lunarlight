//! `Lunarlight\Webhook\Refused`: why a delivery is refused.
//!
//! A refusal says what is wrong in the engine's words, and nothing an
//! attacker can use: never which byte of a signature differed, and never a
//! value that was presented. What a store threw may quote what it connects
//! with, so a refusal of a store keeps it withheld, by `secret`'s rule.
//! Each holds the crate's refusal, which explains it.

use ext_php_rs::args::Arg;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendObject, Zval};
use ext_php_rs::zend::{ExecuteData, ce};
use lunarlight_said::Says as _;
use lunarlight_secret::withheld::withheld_text;

use super::enums::{Reason, Timing, told};
use crate::entries;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{self, Made};
use crate::{cases, failure};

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
#[php(no_constructor, modifier = refused_constructor)]
#[derive(Default)]
pub struct Refused {
    reason: Reason,
    what: Option<String>,
    timing: Option<Timing>,
    /// The crate's refusal, which explains it. None where PHP made the
    /// object with no constructor, which it never does of a final class of
    /// an extension.
    refusal: Option<lunarlight_webhook::Refused>,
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

impl Refused {
    /// The refusal of `reason`, about `what` and of the time `timing`, in
    /// the words of `refusal`, the crate's, to be thrown.
    pub(crate) fn thrown(
        reason: Reason,
        what: Option<String>,
        timing: Option<Timing>,
        refusal: lunarlight_webhook::Refused,
    ) -> PhpException {
        let message = refusal.to_string();
        let said = refusal.said().into_owned();
        let fields = Self {
            reason,
            what,
            timing,
            refusal: Some(refusal),
        };
        Made {
            said: Some(said),
            ..Made::new(fields, message)
        }
        .thrown()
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
    let message = failed.try_call_method("getMessage", vec![]).ok();
    let message = message.ok_or_else(failure::thrown)?;
    let message = message.str().unwrap_or_default();
    let said = withheld_text(&format!("{class}: {message}"));
    let previous = failure::new("RuntimeException", vec![&said])?;
    let refusal = told(Reason::Unkept, &said, None);
    Ok(Made {
        message: refusal.to_string(),
        said: Some(refusal.said().into_owned()),
        fields: Refused {
            reason: Reason::Unkept,
            what: Some(said),
            timing: None,
            refusal: Some(refusal),
        },
        previous: Some(previous),
    })
}

/// Adds `Refused`'s constructor to its class, and `said()`.
fn refused_constructor(class: ClassBuilder) -> ClassBuilder {
    let [reason, what, timing, previous] = refused_parameters();
    thrown::saying(
        class.method(
            FunctionBuilder::new("__construct", construct_refused)
                .arg(reason)
                .not_required()
                .arg(what)
                .arg(timing)
                .arg(previous),
            MethodFlags::Public,
        ),
    )
}

/// The parameters of `Refused`'s constructor.
fn refused_parameters() -> [Arg<'static>; 4] {
    [
        Arg::new("reason", DataType::object(Reason::CLASS_NAME)),
        Arg::new("what", DataType::String)
            .allow_null()
            .default("null"),
        Arg::new("timing", DataType::object(Timing::CLASS_NAME))
            .allow_null()
            .default("null"),
        Arg::new("previous", DataType::object("Throwable"))
            .allow_null()
            .default("null")
            .sensitive(),
    ]
}

/// `new Refused(Reason $reason, ?string $what = null, ?Timing $timing =
/// null, ?Throwable $previous = null)`, which says what the engine says of
/// the reason.
extern "C" fn construct_refused(call: &mut ExecuteData, _: &mut Zval) {
    crate::fault::caught(|| {
        let [mut reason, mut what, mut timing, mut previous] = refused_parameters();
        if call
            .parser()
            .arg(&mut reason)
            .not_required()
            .arg(&mut what)
            .arg(&mut timing)
            .arg(&mut previous)
            .parse()
            .is_err()
        {
            return;
        }
        let made = (|| {
            let reason = cases::given::<Reason>(&mut reason, "reason")?;
            let what = cases::maybe::<String>(&mut what, "what")?;
            let timing = cases::maybe::<Timing>(&mut timing, "timing")?;
            let previous = match previous.zval() {
                Some(given) if !given.is_null() => Some(thrown::throwable(given, "previous")?),
                _ => None,
            };
            let refusal = told(reason, what.as_deref().unwrap_or_default(), timing);
            Ok(Made {
                message: refusal.to_string(),
                said: Some(refusal.said().into_owned()),
                fields: Refused {
                    reason,
                    what,
                    timing,
                    refusal: Some(refusal),
                },
                previous,
            })
        })();
        thrown::construct(call, made);
    });
}
