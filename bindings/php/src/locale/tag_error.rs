//! `Lunarlight\Locale\TagError`: why a text is not a language tag, or not
//! one that can be used, in the crate's words.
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
use lunarlight_locale::TagError as Refused;
use lunarlight_said::Says as _;

use super::Fault;
use crate::cases;
use crate::entries;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{self, Made};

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
pub struct TagError {
    fault: Fault,
    subtag: Option<String>,
    refusal: Refused,
}

/// A tag too long, which PHP never makes of a final class of an extension
/// with no constructor.
impl Default for TagError {
    fn default() -> Self {
        Self {
            fault: Fault::default(),
            subtag: None,
            refusal: Refused::TooLong,
        }
    }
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
    /// The refusal of `fault`, about `subtag`, in the words of the crate's
    /// `refusal` and by the id of its message.
    fn made(fault: Fault, subtag: Option<String>, refusal: Refused) -> Made<Self> {
        let message = refusal.to_string();
        let said = refusal.said().into_owned();
        let fields = Self {
            fault,
            subtag,
            refusal,
        };
        Made {
            said: Some(said),
            ..Made::new(fields, message)
        }
    }

    /// The same, to be thrown.
    pub(crate) fn thrown(fault: Fault, subtag: Option<String>, refusal: Refused) -> PhpException {
        Self::made(fault, subtag, refusal).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for TagError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}

/// The crate's refusal of `fault` about `subtag`, as the crate tells it.
/// One that names a part of the tag names an empty one where it is given
/// none.
fn refusal(fault: Fault, subtag: Option<&str>) -> Refused {
    let subtag = subtag.unwrap_or_default().to_owned();
    match fault {
        Fault::TooLong => Refused::TooLong,
        Fault::NotUtf8 => Refused::NotUtf8,
        Fault::Malformed => Refused::Malformed { subtag },
        Fault::Repeated => Refused::Repeated { subtag },
        Fault::Unregistered => Refused::Unregistered { subtag },
        Fault::Unspellable => Refused::Unspellable { part: subtag },
        Fault::NoLikelySubtags => Refused::NoLikelySubtags { language: subtag },
    }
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
/// crate says of the fault.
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
            let fault = cases::given::<Fault>(&mut fault, "reason")?;
            let subtag = cases::maybe::<String>(&mut subtag, "subtag")?;
            let refused = refusal(fault, subtag.as_deref());
            Ok(TagError::made(fault, subtag, refused))
        })();
        thrown::construct(call, made);
    });
}
