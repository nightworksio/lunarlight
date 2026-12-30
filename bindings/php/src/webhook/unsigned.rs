//! `Lunarlight\Webhook\Unsigned`: why a delivery cannot be signed, in the
//! engine's words.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;
use lunarlight_bridge::Failure;

use super::enums::{UnsignedReason, unsigned_told};
use crate::cases;
use crate::entries;
use crate::explanation::Explanation;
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
    explanation: Explanation,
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
    /// The refusal to sign for `reason`, in the words of the `failure` the
    /// bridge gave it as.
    fn made(reason: UnsignedReason, failure: &Failure) -> Made<Self> {
        let explanation = Explanation::of(failure);
        let fields = Self {
            reason,
            explanation,
        };
        Made {
            said: failure.said.as_deref().cloned(),
            ..Made::new(fields, failure.message.as_str())
        }
    }

    /// The same, to be thrown.
    pub(crate) fn thrown(reason: UnsignedReason, failure: &Failure) -> PhpException {
        Self::made(reason, failure).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Unsigned {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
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
            .and_then(|reason| Ok(Unsigned::made(reason, &unsigned_told(reason)?)));
        thrown::construct(call, made);
    });
}
