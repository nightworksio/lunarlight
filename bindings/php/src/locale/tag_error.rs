//! `Lunarlight\Locale\TagError`: why a text is not a language tag, or not
//! one that can be used, in the engine's words.
//!
//! It may hold a part of the text, which can be anything: the message
//! quotes it as Rust's `{:?}` does, so that it reads the same in every
//! language.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;
use lunarlight_bridge::locale as bridge;
use serde_json::json;

use super::Fault;
use crate::thrown::{self, Made};
use crate::{cases, failure};

/// Why a text is not a language tag, or not one that can be used.
#[php_class]
#[php(name = "Lunarlight\\Locale\\TagError")]
#[php(extends(ce = thrown::invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = constructor)]
#[derive(Default)]
pub struct TagError {
    fault: Fault,
    subtag: Option<String>,
}

#[php_impl]
impl TagError {
    /// Why.
    #[php(getter)]
    pub fn get_fault(&self) -> Fault {
        self.fault
    }

    /// The subtag it is about, which is empty where two hyphens meet, or
    /// nothing for a tag too long. Of a part no spelling holds, the part as
    /// the side it was found on writes it, and of a language CLDR knows no
    /// likely subtags of, the language.
    #[php(getter)]
    pub fn get_subtag(&self) -> Option<String> {
        self.subtag.clone()
    }
}

impl TagError {
    /// The refusal of `fault`, about `subtag`, in the words the bridge gave
    /// it, to be thrown.
    pub(crate) fn thrown(fault: Fault, subtag: Option<String>, message: String) -> PhpException {
        Made::new(Self { fault, subtag }, message).thrown()
    }
}

/// What a refusal of `fault` about `subtag` says, in the engine's words.
///
/// # Errors
///
/// An `Error` that names the fault where the bridge knows no such refusal,
/// which no case of `Fault` is. It is made before it is known to be
/// needed, as a closure for it would be code no refusal runs.
fn words(fault: Fault, subtag: Option<&str>) -> PhpResult<String> {
    let kind: &str = fault.into();
    let unanswered = failure::failed("the engine did not answer", kind);
    let about = json!({ "subtag": subtag.unwrap_or_default() });
    bridge::refused(kind, &about.to_string())
        .map(|refusal| refusal.message)
        .or(Err(unanswered))
}

/// Adds `TagError`'s constructor to its class.
fn constructor(class: ClassBuilder) -> ClassBuilder {
    let [fault, subtag] = parameters();
    class.method(
        FunctionBuilder::new("__construct", construct)
            .arg(fault)
            .not_required()
            .arg(subtag),
        MethodFlags::Public,
    )
}

/// The parameters of `TagError`'s constructor.
fn parameters() -> [Arg<'static>; 2] {
    [
        Arg::new("fault", DataType::object(Fault::CLASS_NAME)),
        Arg::new("subtag", DataType::String)
            .allow_null()
            .default("null")
            .sensitive(),
    ]
}

/// `new TagError(Fault $fault, ?string $subtag = null)`, which says what the
/// engine says of the fault.
extern "C" fn construct(call: &mut ExecuteData, _: &mut Zval) {
    let [mut fault, mut subtag] = parameters();
    if call
        .parser()
        .arg(&mut fault)
        .not_required()
        .arg(&mut subtag)
        .parse()
        .is_err()
    {
        return;
    }
    let made = (|| {
        let fault = cases::given::<Fault>(&mut fault, "fault")?;
        let subtag = cases::maybe::<String>(&mut subtag, "subtag")?;
        let message = words(fault, subtag.as_deref())?;
        Ok(Made::new(TagError { fault, subtag }, message))
    })();
    thrown::construct(call, made);
}
