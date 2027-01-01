//! `Lunarlight\Codegen\Language`, the `Place` a name stands in, and the
//! `Style` and `Quote` a literal is written in.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::{ClassFlags, DataType};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, Zval};
use ext_php_rs::zend::ExecuteData;

use super::{Casing, Indent};
use crate::{cases, enumeration};

/// A language code is generated in, by the name every language gives it.
/// TypeScript stands for JavaScript too: every name and literal written
/// for it reads the same in JavaScript.
#[php_enum]
#[php(name = "Lunarlight\\Codegen\\Language")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// Rust, edition 2024.
    #[php(value = "rust")]
    Rust,
    /// TypeScript, and JavaScript as ECMAScript 2025 writes it, in a
    /// module.
    #[php(value = "typescript")]
    TypeScript,
    /// PHP 8.4 and 8.5.
    #[php(value = "php")]
    Php,
    /// Python 3.
    #[php(value = "python")]
    Python,
    /// Go 1.
    #[php(value = "go")]
    Go,
    /// Java, and so the JVM.
    #[php(value = "java")]
    Java,
    /// Swift 6.
    #[php(value = "swift")]
    Swift,
}

impl Language {
    /// The crate's language this case is.
    pub(super) const fn read(self) -> lunarlight_codegen::Language {
        match self {
            Self::Rust => lunarlight_codegen::Language::Rust,
            Self::TypeScript => lunarlight_codegen::Language::TypeScript,
            Self::Php => lunarlight_codegen::Language::Php,
            Self::Python => lunarlight_codegen::Language::Python,
            Self::Go => lunarlight_codegen::Language::Go,
            Self::Java => lunarlight_codegen::Language::Java,
            Self::Swift => lunarlight_codegen::Language::Swift,
        }
    }
}

/// Where a name stands, which decides the words it cannot be, by the name
/// every language gives the place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The name of a type: a struct, a class, an interface, an enum.
    Type,
    /// The name of a function or a method.
    Function,
    /// The name of a variable or a parameter.
    Variable,
    /// The name of a field or a property, written after a `.` or `->`.
    Member,
}

impl Place {
    /// The crate's place this case is.
    pub(super) const fn read(self) -> lunarlight_codegen::Place {
        match self {
            Self::Type => lunarlight_codegen::Place::Type,
            Self::Function => lunarlight_codegen::Place::Function,
            Self::Variable => lunarlight_codegen::Place::Variable,
            Self::Member => lunarlight_codegen::Place::Member,
        }
    }
}

// `Function` is a word of PHP's, which `#[php_enum]` refuses as the name of
// a case.
enumeration::enumeration!(Place, "Lunarlight\\Codegen\\Place", [
    Type = "Type": "type",
    Function = "Function": "function",
    Variable = "Variable": "variable",
    Member = "Member": "member",
]);

/// A quote a string literal may be written in.
#[php_enum]
#[php(name = "Lunarlight\\Codegen\\Quote")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quote {
    /// `'`.
    #[php(value = "single")]
    Single,
    /// `"`, which every language here has.
    #[php(value = "double")]
    Double,
}

/// How a literal is written where the language leaves a choice: by
/// default in double quotes, with every character that needs no escape
/// written as itself, as Prettier, Black and rustfmt leave a literal. Each
/// change answers a new style, as the crate's does.
#[php_class]
#[php(name = "Lunarlight\\Codegen\\Style")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Debug, Clone)]
pub struct Style {
    quote: Quote,
    ascii: bool,
}

#[php_impl]
impl Style {
    /// The style where nothing else is asked for.
    pub fn __construct() -> Self {
        Self {
            quote: Quote::Double,
            ascii: false,
        }
    }

    /// The quote written where the text gives no reason for the other.
    #[php(getter)]
    pub fn get_quote(&self) -> Quote {
        self.quote
    }

    /// Whether every character beyond ASCII is written as an escape.
    #[php(getter)]
    pub fn get_ascii(&self) -> bool {
        self.ascii
    }

    /// This style, preferring `quote`. Rust, Go, Java and Swift have one
    /// quote for a string, and write it whatever is preferred.
    pub fn prefer(&self, quote: Quote) -> Self {
        Self {
            quote,
            ascii: self.ascii,
        }
    }

    /// This style, writing every character beyond ASCII as an escape where
    /// `ascii` is true, for a file that must be ASCII.
    pub fn ascii(&self, ascii: bool) -> Self {
        Self {
            quote: self.quote,
            ascii,
        }
    }
}

impl Style {
    /// The crate's style this is.
    pub(super) fn read(&self) -> lunarlight_codegen::Style {
        let quote = match self.quote {
            Quote::Single => lunarlight_codegen::Quote::Single,
            Quote::Double => lunarlight_codegen::Quote::Double,
        };
        lunarlight_codegen::Style::default()
            .prefer(quote)
            .ascii(self.ascii)
    }
}

/// Registers `Language`, whose cases answer what each language reserves
/// and how it writes a name and a literal.
///
/// # Errors
///
/// Where PHP refuses it, which it does only for a name in use.
pub(super) fn startup() -> ext_php_rs::error::Result<()> {
    cases::register::<Language>(vec![
        FunctionBuilder::new("indent", indent).returns(
            DataType::object(Indent::CLASS_NAME),
            false,
            false,
        ),
        FunctionBuilder::new("reserved", reserved)
            .arg(place_parameter())
            .returns(DataType::Array, false, false),
        FunctionBuilder::new("isReserved", is_reserved)
            .arg(word_parameter())
            .arg(place_parameter())
            .returns(DataType::Bool, false, false),
        FunctionBuilder::new("unreserved", unreserved)
            .arg(word_parameter())
            .arg(place_parameter())
            .returns(DataType::String, false, false),
        FunctionBuilder::new("identifier", identifier)
            .arg(cases::text())
            .arg(casing_parameter())
            .arg(place_parameter())
            .returns(DataType::String, false, true),
        FunctionBuilder::new("literal", literal)
            .arg(cases::text())
            .not_required()
            .arg(style_parameter())
            .returns(DataType::String, false, false),
    ])
}

/// The parameter `place`.
fn place_parameter() -> Arg<'static> {
    Arg::new("place", DataType::object(Place::CLASS_NAME))
}

/// The parameter `word`: a name as it would be written.
fn word_parameter() -> Arg<'static> {
    Arg::new("word", DataType::String)
}

/// The parameter `casing`.
fn casing_parameter() -> Arg<'static> {
    Arg::new("casing", DataType::object(Casing::CLASS_NAME))
}

/// The parameter `style`, which may be left out.
fn style_parameter() -> Arg<'static> {
    Arg::new("style", DataType::object(Style::CLASS_NAME))
        .allow_null()
        .default("null")
}

/// `Language::indent()`: how a level of the language's code is indented
/// where nothing else is asked for.
extern "C" fn indent(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let indent = cases::this::<Language>(call).map(|language| Indent(language.read().indent()));
        cases::answer(answered, indent);
    });
}

/// `Language::reserved()`: every word a name in `place` cannot be, in the
/// order of their bytes.
extern "C" fn reserved(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let language = cases::this::<Language>(call);
        let mut place = place_parameter();
        if call.parser().arg(&mut place).parse().is_err() {
            return;
        }
        let words = language.and_then(|language| {
            let place = cases::given::<Place>(&mut place, "place")?;
            Ok(language.read().reserved(place.read()))
        });
        cases::answer(answered, words);
    });
}

/// `Language::isReserved()`: whether a name in `place` cannot be `word`.
extern "C" fn is_reserved(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let language = cases::this::<Language>(call);
        let (mut word, mut place) = (word_parameter(), place_parameter());
        if call
            .parser()
            .arg(&mut word)
            .arg(&mut place)
            .parse()
            .is_err()
        {
            return;
        }
        let reserved = language.and_then(|language| {
            let word = cases::given::<&str>(&mut word, "word")?;
            let place = cases::given::<Place>(&mut place, "place")?;
            Ok(language.read().is_reserved(word, place.read()))
        });
        cases::answer(answered, reserved);
    });
}

/// `Language::unreserved()`: `word` as a name in `place`, kept clear of
/// the words reserved there.
extern "C" fn unreserved(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let language = cases::this::<Language>(call);
        let (mut word, mut place) = (word_parameter(), place_parameter());
        if call
            .parser()
            .arg(&mut word)
            .arg(&mut place)
            .parse()
            .is_err()
        {
            return;
        }
        let name = language.and_then(|language| {
            let word = cases::given::<&str>(&mut word, "word")?;
            let place = cases::given::<Place>(&mut place, "place")?;
            Ok(language.read().unreserved(word, place.read()).into_owned())
        });
        cases::answer(answered, name);
    });
}

/// `Language::identifier()`: the name `text` gives in `casing` in `place`,
/// or null where it holds no word, or `casing` is kebab case, which no
/// language takes as a name.
extern "C" fn identifier(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let language = cases::this::<Language>(call);
        let (mut text, mut casing, mut place) =
            (cases::text(), casing_parameter(), place_parameter());
        let parsed = call
            .parser()
            .arg(&mut text)
            .arg(&mut casing)
            .arg(&mut place);
        if parsed.parse().is_err() {
            return;
        }
        let name = language.and_then(|language| {
            let text = cases::given::<&str>(&mut text, "text")?;
            let casing = cases::given::<Casing>(&mut casing, "casing")?;
            let place = cases::given::<Place>(&mut place, "place")?;
            Ok(language
                .read()
                .identifier(text, casing.read(), place.read()))
        });
        cases::answer(answered, name);
    });
}

/// `Language::literal()`: `text` as a string literal of the language,
/// quotes included, which it reads back as exactly `text`, in `style`, or
/// the default one where it is left out.
extern "C" fn literal(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let language = cases::this::<Language>(call);
        let (mut text, mut style) = (cases::text(), style_parameter());
        let parsed = call.parser().arg(&mut text).not_required().arg(&mut style);
        if parsed.parse().is_err() {
            return;
        }
        let written = language.and_then(|language| {
            let text = cases::given::<&str>(&mut text, "text")?;
            let style = cases::maybe::<&ZendClassObject<Style>>(&mut style, "style")?;
            let style = match style {
                Some(style) => style.try_borrow()?.read(),
                None => lunarlight_codegen::Style::default(),
            };
            Ok(language.read().literal(text, style))
        });
        cases::answer(answered, written);
    });
}
