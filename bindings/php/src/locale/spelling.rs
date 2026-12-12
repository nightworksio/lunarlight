//! `Lunarlight\Locale\Spelling`: the systems that write a language their
//! own way, `pt_BR` for the tag `pt-BR` in a POSIX locale and `pt-rBR` in
//! an Android resource.
//!
//! A case reads a text in its system's spelling into the tag it means, and
//! writes a tag back. Writing a tag and reading the text gives the same
//! tag. A tag holds parts a system has no place for, and a system has parts
//! no tag holds: either is refused as `Fault::Unspellable`, rather than left
//! out or read as something near it.

use ext_php_rs::args::Arg;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::DataType;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, Zval};
use ext_php_rs::zend::ExecuteData;
use lunarlight_bridge::locale as bridge;

use super::{Tag, refusal};
use crate::cases;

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
}

/// Registers `Spelling`, whose cases read and write, when PHP starts the
/// extension.
///
/// # Errors
///
/// Where PHP refuses it, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::register::<Spelling>(vec![
        FunctionBuilder::new("read", read)
            .arg(text_parameter())
            .returns(DataType::object(Tag::CLASS_NAME), false, false),
        FunctionBuilder::new("write", write)
            .arg(tag_parameter())
            .returns(DataType::String, false, false),
    ])
}

/// The parameter of `Spelling::read()`.
fn text_parameter() -> Arg<'static> {
    Arg::new("text", DataType::String).sensitive()
}

/// The parameter of `Spelling::write()`.
fn tag_parameter() -> Arg<'static> {
    Arg::new("tag", DataType::object(Tag::CLASS_NAME))
}

/// `Spelling::read()`: the language `text` spells in the case's system.
/// The language need not exist: `Tag::validate()` asks the registry.
extern "C" fn read(call: &mut ExecuteData, answered: &mut Zval) {
    let spelling = cases::this::<Spelling>(call);
    let mut text = text_parameter();
    if call.parser().arg(&mut text).parse().is_err() {
        return;
    }
    let read = spelling.and_then(|spelling| {
        let text = cases::given::<BinarySlice<u8>>(&mut text, "text")?;
        bridge::read_spelled(spelling.into(), text.into())
            .map(Tag)
            .map_err(|failure| refusal(&failure))
    });
    cases::answer(answered, read);
}

/// `Spelling::write()`: `tag` as the case's system spells it.
extern "C" fn write(call: &mut ExecuteData, answered: &mut Zval) {
    let spelling = cases::this::<Spelling>(call);
    let mut tag = tag_parameter();
    if call.parser().arg(&mut tag).parse().is_err() {
        return;
    }
    let written = spelling.and_then(|spelling| {
        let tag = cases::given::<&ZendClassObject<Tag>>(&mut tag, "tag")?;
        let tag = tag.try_borrow()?;
        bridge::write_spelled(spelling.into(), &tag.0).map_err(|failure| refusal(&failure))
    });
    cases::answer(answered, written);
}
