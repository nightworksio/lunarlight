//! `Lunarlight\Http\ContentCoding`: the coding an answer is sent in, chosen
//! by a request's `Accept-Encoding`, and what the answer says beside it.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::coding;

use super::text_of;
use crate::thrown::made_by_factories;

/// A content coding of RFC 9110, section 8.4: which of those a server has an
/// answer in the client takes best, the `Vary` that says how it was chosen,
/// and the `ETag` of an answer whose bytes were changed on the way out. None
/// of it is a credential.
#[php_class]
#[php(name = "Lunarlight\\Http\\ContentCoding")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct ContentCoding;

#[php_impl]
impl ContentCoding {
    /// The coding of gzip.
    const GZIP: &str = coding::GZIP;
    /// No coding at all.
    const IDENTITY: &str = coding::IDENTITY;
    /// The header a client says its codings in, which `vary()` is given.
    const ACCEPT_ENCODING: &str = coding::ACCEPT_ENCODING;
    /// How many entries of an `Accept-Encoding` are read.
    const MOST_CODINGS: i64 = 32;

    /// The coding of `offered` that suits the client best whose request has
    /// the `Accept-Encoding` `field`, `null` where it has none, or `null`
    /// where the client takes none of them. `offered` is every coding the
    /// answer can be sent in, the one the server likes best first, and
    /// `identity` among them where it can be sent as it is.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member of `offered` is no text.
    pub fn choose(
        offered: &ZendHashTable,
        field: Option<&str>,
    ) -> Result<Option<String>, PhpException> {
        let offered = offered
            .values()
            .map(text_of)
            .collect::<Result<Vec<String>, PhpException>>()?;
        let offered: Vec<&str> = offered.iter().map(String::as_str).collect();
        Ok(coding::choose(field, &offered).map(str::to_owned))
    }

    /// The `Vary` of an answer that was chosen by the request's header
    /// `name`, beside what it says already, `present`: on every answer the
    /// header might have changed, one it left as it is among them.
    pub fn vary(name: &str, present: Option<&str>) -> String {
        coding::vary(present, name)
    }

    /// The `ETag` of an answer whose bytes are not the ones `tag` was made
    /// of: the same tag, weak, or `null` where it is no entity tag in
    /// printable ASCII, and the answer then has none.
    pub fn weakened(tag: &str) -> Option<String> {
        coding::weakened(tag)
    }
}
