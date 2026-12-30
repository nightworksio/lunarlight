//! `Lunarlight\Locale\TagError`: why a text is not a language tag, or not
//! one that can be used, in the engine's words.
//!
//! It may hold a part of the text, which can be anything: the message
//! quotes it as Rust's `{:?}` does, so that it reads the same in every
//! language. The part is what makes the message useful, so it is kept,
//! and it is bounded, since no tag longer than 128 bytes is read; what the
//! error says in no language keeps it private.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;
use lunarlight_bridge::Failure;
use lunarlight_bridge::locale as bridge;
use serde_json::json;

use super::Fault;
use crate::entries;
use crate::explanation::Explanation;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{self, Made};
use crate::{cases, failure};

/// Why a text is not a language tag, or not one that can be used.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Locale\\TagError")]
#[php(extends(ce = entries::invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = constructor)]
#[derive(Default)]
pub struct TagError {
    fault: Fault,
    subtag: Option<String>,
    explanation: Explanation,
}

#[php_impl]
impl TagError {
    /// Why.
    #[php(getter)]
    pub fn get_reason(&self) -> Fault {
        self.fault
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.fault.into()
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
    /// The refusal of `fault`, about `subtag`, in the words of the `failure`
    /// the bridge gave it as.
    fn made(fault: Fault, subtag: Option<String>, failure: Failure) -> Made<Self> {
        let fields = Self {
            fault,
            subtag,
            explanation: Explanation::of(&failure),
        };
        Made {
            said: failure.said.map(|said| *said),
            ..Made::new(fields, failure.message)
        }
    }

    /// The same, to be thrown.
    pub(crate) fn thrown(fault: Fault, subtag: Option<String>, failure: Failure) -> PhpException {
        Self::made(fault, subtag, failure).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for TagError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}

/// The refusal of `fault` about `subtag`, as the engine tells it.
///
/// # Errors
///
/// An `Error` that names the fault where the bridge knows no such refusal,
/// which no case of `Fault` is.
fn refusal(fault: Fault, subtag: Option<&str>) -> Result<Failure, PhpException> {
    let kind: &str = fault.into();
    let about = json!({ "subtag": subtag.unwrap_or_default() });
    failure::known(kind, bridge::refused(kind, &about.to_string()))
}

/// Adds `TagError`'s constructor to its class, and `said()`.
fn constructor(class: ClassBuilder) -> ClassBuilder {
    let [fault, subtag] = parameters();
    thrown::saying(
        class.method(
            FunctionBuilder::new("__construct", construct)
                .arg(fault)
                .not_required()
                .arg(subtag),
            MethodFlags::Public,
        ),
    )
}

/// The parameters of `TagError`'s constructor.
fn parameters() -> [Arg<'static>; 2] {
    [
        Arg::new("reason", DataType::object(Fault::CLASS_NAME)),
        Arg::new("subtag", DataType::String)
            .allow_null()
            .default("null")
            .sensitive(),
    ]
}

/// `new TagError(Fault $reason, ?string $subtag = null)`, which says what the
/// engine says of the fault.
extern "C" fn construct(call: &mut ExecuteData, _: &mut Zval) {
    crate::fault::caught(|| {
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
            let failure = refusal(fault, subtag.as_deref())?;
            Ok(TagError::made(fault, subtag, failure))
        })();
        thrown::construct(call, made);
    });
}
