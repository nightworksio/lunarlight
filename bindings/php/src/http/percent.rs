//! `Lunarlight\Http\Percent`: percent-encoding written and read as every
//! language writes and reads it.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_encoding::percent::{self, Kept};
use lunarlight_http::percent::decode_text;

use super::PercentError;
use super::refusal::Refusal as _;
use crate::thrown::made_by_factories;

/// What is kept beside the unreserved characters where nothing is named.
const NOTHING: &str = "";

/// One encoder that keeps the bytes it is told to, a lenient decoder for a
/// text a service wrote, and a strict one for a value that has to mean one
/// thing. What is encoded or decoded may be a token in a URL, so each is a
/// `SensitiveParameter`.
#[php_class]
#[php(name = "Lunarlight\\Http\\Percent")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Percent;

#[php_impl]
impl Percent {
    /// `bytes` percent-encoded, each byte escaped but the unreserved
    /// characters of RFC 3986, or a form's where `form` is true (letters,
    /// digits and `*-._`), and the ASCII characters of `kept`: a byte past
    /// ASCII is no character of a URL, is passed over in `kept`, and is
    /// always escaped. A `%` among them keeps an escape that is in the text
    /// already, and escapes a `%` that starts none.
    #[php(sensitive(bytes), defaults(kept = NOTHING, form = false))]
    pub fn encode(bytes: BinarySlice<u8>, kept: &str, form: bool) -> String {
        let set = if form { Kept::FORM } else { Kept::UNRESERVED };
        percent::encode(bytes.into(), set.with(kept.as_bytes()))
    }

    /// `bytes` as a form writes a value: letters, digits and `*-._` as they
    /// are, a space as `+`, and every other byte escaped.
    #[php(sensitive(bytes))]
    pub fn form(bytes: BinarySlice<u8>) -> String {
        percent::form(bytes.into())
    }

    /// The bytes `text` decodes to, read leniently: a `%` that starts no
    /// escape is itself.
    #[php(sensitive(text))]
    pub fn decode(text: BinarySlice<u8>) -> Binary<u8> {
        Binary::from(percent::decode(<&[u8]>::from(text)))
    }

    /// The text `text` decodes to, read strictly.
    ///
    /// # Errors
    ///
    /// A `PercentError` of `escape` at a `%` that starts no escape, or of
    /// `text` where the bytes it decodes to are no UTF-8, at the byte of
    /// the text; it never names the text.
    #[php(sensitive(text))]
    pub fn decode_text(text: &str) -> Result<String, PhpException> {
        decode_text(text).map_err(PercentError::thrown)
    }
}
