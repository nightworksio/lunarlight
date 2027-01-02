//! `Lunarlight\Webhook\Unsigned`: why a delivery cannot be signed, in the
//! engine's words.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

use super::enums::UnsignedReason;
use crate::cases;
use crate::entries;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{self, Made};

/// Why a delivery cannot be signed.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Webhook\\Unsigned")]
#[php(extends(ce = entries::runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = unsigned_constructor)]
#[derive(Default)]
pub struct Unsigned {
    reason: UnsignedReason,
    /// The crate's refusal, which explains it. None where PHP made the
    /// object with no constructor, which it never does of a final class of
    /// an extension.
    refusal: Option<lunarlight_webhook::SignError>,
}

#[php_impl]
impl Unsigned {
    /// Why.
    #[php(getter)]
    pub fn get_reason(&self) -> UnsignedReason {
        self.reason
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl Unsigned {
    /// The refusal to sign for `reason`, in the words of `refusal`, the
    /// crate's.
    fn made(reason: UnsignedReason, refusal: lunarlight_webhook::SignError) -> Made<Self> {
        let fields = Self {
            reason,
            refusal: Some(refusal),
        };
        Made::of(fields, &refusal)
    }

    /// The same, to be thrown.
    pub(crate) fn thrown(
        reason: UnsignedReason,
        refusal: lunarlight_webhook::SignError,
    ) -> PhpException {
        Self::made(reason, refusal).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Unsigned {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}

/// Adds `Unsigned`'s constructor to its class, and `said()`.
fn unsigned_constructor(class: ClassBuilder) -> ClassBuilder {
    thrown::saying(class.method(
        FunctionBuilder::new("__construct", construct_unsigned).arg(reason_parameter()),
        MethodFlags::Public,
    ))
}

/// The parameter of `Unsigned`'s constructor.
fn reason_parameter() -> Arg<'static> {
    Arg::new("reason", DataType::object(UnsignedReason::CLASS_NAME))
}

/// `new Unsigned(UnsignedReason $reason)`, which says what the engine
/// says of the reason.
extern "C" fn construct_unsigned(call: &mut ExecuteData, _: &mut Zval) {
    crate::fault::caught(|| {
        let mut reason = reason_parameter();
        if call.parser().arg(&mut reason).parse().is_err() {
            return;
        }
        let made = cases::given::<UnsignedReason>(&mut reason, "reason")
            .map(|reason| Unsigned::made(reason, reason.engine()));
        thrown::construct(call, made);
    });
}
