//! `Lunarlight\Locale\Spelling`: the systems that write a language their
//! own way, `pt_BR` for the tag `pt-BR` in a POSIX locale and `pt-rBR` in
//! an Android resource.
//!
//! A case reads a text in its system's spelling into the tag it means, and
//! writes a tag back. Writing a tag and reading the text gives the same
//! tag. A tag holds parts a system has no place for, and a system has parts
//! no tag holds: either is refused as `Fault::Unspellable`, rather than left
//! out or read as something near it. `Spelling::readAny()` reads a text in
//! whichever system wrote it, and answers the tag and that system's case.

use ext_php_rs::args::Arg;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::DataType;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, Zval};
use ext_php_rs::zend::ExecuteData;

use super::{Tag, refusal};
use crate::{cases, failure};

/// A system that writes a language its own way.
#[php_enum]
#[php(name = "Lunarlight\\Locale\\Spelling")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spelling {
    /// A POSIX locale name, as `LANG`, `setlocale` and gettext's catalogs
    /// have it: `language[_territory][.codeset][@modifier]`.
    #[php(value = "posix")]
    Posix,
    /// An Android resource qualifier for a language: `pt` and `pt-rBR`, or
    /// the BCP 47 form, `b+sr+Latn`.
    #[php(value = "android")]
    Android,
    /// The tag with `_` between its subtags, such as `zh_Hant_TW`. It
    /// spells every tag.
    #[php(value = "underscored")]
    Underscored,
    /// The tag itself, as BCP 47 writes it, such as `zh-Hant-TW`. It spells
    /// every tag.
    #[php(value = "bcp47")]
    Bcp47,
}

/// Registers `Spelling`, whose cases read and write, when PHP starts the
/// extension.
///
/// # Errors
///
/// Where PHP refuses it, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::register_with::<Spelling>(
        vec![
            FunctionBuilder::new("read", read)
                .arg(cases::text())
                .returns(DataType::object(Tag::CLASS_NAME), false, false),
            FunctionBuilder::new("write", write)
                .arg(tag_parameter())
                .returns(DataType::String, false, false),
        ],
        vec![
            FunctionBuilder::new("readAny", read_any)
                .arg(cases::text())
                .returns(DataType::Array, false, false),
        ],
    )
}

impl Spelling {
    /// The crate's system this case is, by the word both name it with.
    ///
    /// # Errors
    ///
    /// An `Error` that names the case where the crate has no system of its
    /// name, which no case declared from the crate's own is. It is made
    /// before it is known to be needed, as a closure for it would be code no
    /// call runs.
    fn system(self) -> Result<lunarlight_locale::Spelling, PhpException> {
        let name = <&str>::from(self);
        let unknown = failure::failed("a spelling", format_args!("the crate has no {name:?}"));
        lunarlight_locale::Spelling::named(name).ok_or(unknown)
    }
}

/// The parameter of `Spelling::write()`.
fn tag_parameter() -> Arg<'static> {
    Arg::new("tag", DataType::object(Tag::CLASS_NAME))
}

/// `Spelling::read()`: the language `text` spells in the case's system.
/// The language need not exist: `Tag::validate()` asks the registry.
extern "C" fn read(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let spelling = cases::this::<Spelling>(call);
        let mut text = cases::text();
        if call.parser().arg(&mut text).parse().is_err() {
            return;
        }
        let read = spelling.and_then(|spelling| {
            let text = cases::given::<BinarySlice<u8>>(&mut text, "text")?;
            spelling
                .system()?
                .read_bytes(text.into())
                .map(Tag)
                .map_err(refusal)
        });
        cases::answer(answered, read);
    });
}

/// `Spelling::write()`: `tag` as the case's system spells it.
extern "C" fn write(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let spelling = cases::this::<Spelling>(call);
        let mut tag = tag_parameter();
        if call.parser().arg(&mut tag).parse().is_err() {
            return;
        }
        let written = spelling.and_then(|spelling| {
            let tag = cases::given::<&ZendClassObject<Tag>>(&mut tag, "tag")?;
            let tag = tag.try_borrow()?;
            spelling.system()?.write(&tag.0).map_err(refusal)
        });
        cases::answer(answered, written);
    });
}

/// `Spelling::readAny()`: the language `text` spells in whichever system
/// wrote it, told from the marks only that system makes, and that system's
/// case, as the list `[$tag, $spelling]`.
extern "C" fn read_any(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let mut text = cases::text();
        if call.parser().arg(&mut text).parse().is_err() {
            return;
        }
        let read = cases::given::<BinarySlice<u8>>(&mut text, "text").and_then(|text| {
            let (tag, told) =
                lunarlight_locale::Spelling::read_any_bytes(text.into()).map_err(refusal)?;
            // The crate names a system by the word of its case, which the
            // enum is declared from.
            let name = told.name();
            let told = Spelling::try_from(name).ok();
            let told = told.ok_or(("a spelling", name)).map_err(failure::no_case)?;
            Ok(vec![Tag(tag).into_zval(false)?, told.into_zval(false)?])
        });
        cases::answer(answered, read);
    });
}
