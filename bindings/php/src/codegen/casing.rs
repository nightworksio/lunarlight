//! `Lunarlight\Codegen\Casing`: how the words of a name are joined, and
//! the words a name is split into.

use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::flags::DataType;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

use crate::cases;

/// How the words of a name are joined, by the name every language gives
/// the casing. Each joins the words `Casing::words()` finds, so a name in
/// any case is written in any other the same way in every language.
#[php_enum]
#[php(name = "Lunarlight\\Codegen\\Casing")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Casing {
    /// `user_id`: lower case, joined by `_`.
    #[php(value = "snake")]
    Snake,
    /// `USER_ID`: upper case, joined by `_`.
    #[php(value = "screaming_snake")]
    ScreamingSnake,
    /// `user-id`: lower case, joined by `-`, for files, packages and
    /// addresses rather than names.
    #[php(value = "kebab")]
    Kebab,
    /// `userId`: the first word in lower case, each after it with its first
    /// letter in upper case.
    #[php(value = "camel")]
    Camel,
    /// `UserId`: each word with its first letter in upper case and the rest
    /// in lower case, an acronym among them.
    #[php(value = "pascal")]
    Pascal,
}

impl Casing {
    /// The crate's casing this case is.
    pub(super) const fn read(self) -> lunarlight_codegen::Casing {
        match self {
            Self::Snake => lunarlight_codegen::Casing::Snake,
            Self::ScreamingSnake => lunarlight_codegen::Casing::ScreamingSnake,
            Self::Kebab => lunarlight_codegen::Casing::Kebab,
            Self::Camel => lunarlight_codegen::Casing::Camel,
            Self::Pascal => lunarlight_codegen::Casing::Pascal,
        }
    }
}

/// Registers `Casing`, whose cases join words, with the static `words()`
/// that splits them.
///
/// # Errors
///
/// Where PHP refuses it, which it does only for a name in use.
pub(super) fn startup() -> ext_php_rs::error::Result<()> {
    cases::register_with::<Casing>(
        vec![FunctionBuilder::new("of", of).arg(cases::text()).returns(
            DataType::String,
            false,
            false,
        )],
        vec![
            FunctionBuilder::new("words", words)
                .arg(cases::text())
                .returns(DataType::Array, false, false),
        ],
    )
}

/// `Casing::of()`: `text`'s words, joined in the case's casing.
extern "C" fn of(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let casing = cases::this::<Casing>(call);
        let mut text = cases::text();
        if call.parser().arg(&mut text).parse().is_err() {
            return;
        }
        let cased = casing.and_then(|casing| {
            let text = cases::given::<&str>(&mut text, "text")?;
            Ok(casing.read().of(text))
        });
        cases::answer(answered, cased);
    });
}

/// `Casing::words()`: the words of `text`, each as it is written there:
/// runs of ASCII letters and digits, split where the case of a letter
/// starts a word.
extern "C" fn words(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let mut text = cases::text();
        if call.parser().arg(&mut text).parse().is_err() {
            return;
        }
        let words = cases::given::<&str>(&mut text, "text").map(|text| {
            lunarlight_codegen::words(text)
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<String>>()
        });
        cases::answer(answered, words);
    });
}
