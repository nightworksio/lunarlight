//! Whether a text is the name of a secret, and plainly no secret itself.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_redact::reference;

/// The form of a name a configuration gives a secret by, which a redactor
/// leaves as a reference, and which a program holds its own names to, so
/// that none is a value a redactor would take.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Reference")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Reference;

#[php_impl]
impl Reference {
    /// The longest name, in bytes: as long as the longest name a marker
    /// shows, so that every one can be written as `[REDACTED:NAME]`.
    const MOST_BYTES: usize = reference::MOST_BYTES;

    /// The longest word of a name, in bytes. A Base32 secret of 80 bits is
    /// 16 capitals, so no such secret is one word of a name.
    const MOST_WORD_BYTES: usize = reference::MOST_WORD_BYTES;

    /// Whether `name` is plainly the name of a secret and no secret: words
    /// of capitals, each with digits after it or none, or of digits alone,
    /// joined by `_`, beginning with a capital, as the crate's
    /// `is_reference` says. Bytes that are not UTF-8 are none.
    pub fn is(name: BinarySlice<u8>) -> bool {
        let name: &[u8] = name.into();
        reference::is_reference(name)
    }
}
