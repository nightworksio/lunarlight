//! `Lunarlight\Webhook\Unsigned`: why a delivery cannot be signed, in the
//! engine's words.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

use super::enums::{UnsignedReason, unsigned_words};
use crate::cases;
use crate::entries;
use crate::thrown::{self, Made};

/// Why a delivery cannot be signed.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\Unsigned")]
#[php(extends(ce = entries::runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = unsigned_constructor)]
#[derive(Default)]
pub struct Unsigned {
    reason: UnsignedReason,
}

#[php_impl]
impl Unsigned {
    /// Why.
    #[php(getter)]
    pub fn get_reason(&self) -> UnsignedReason {
        self.reason
    }
}

impl Unsigned {
    /// The refusal to sign for `reason`, in the words the bridge gave
    /// it, to be thrown.
    pub(crate) fn thrown(reason: UnsignedReason, message: &str) -> PhpException {
        Made::new(Self { reason }, message).thrown()
    }
}

/// Adds `Unsigned`'s constructor to its class.
fn unsigned_constructor(class: ClassBuilder) -> ClassBuilder {
    class.method(
        FunctionBuilder::new("__construct", construct_unsigned).arg(reason_parameter()),
        MethodFlags::Public,
    )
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
            .and_then(|reason| Ok(Made::new(Unsigned { reason }, unsigned_words(reason)?)));
        thrown::construct(call, made);
    });
}
