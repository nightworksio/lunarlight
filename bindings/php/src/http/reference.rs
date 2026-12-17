//! `Lunarlight\Http\Reference`: a URI reference split as RFC 3986 splits
//! one, and resolved against a base exactly as its section 5.2 resolves
//! it, with nothing normalised and nothing decoded.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::reference;

use crate::thrown::made_by_factories;

/// The splitter and the resolver of URI references. A reference may hold
/// a login or a signed address's token, so each is a
/// `SensitiveParameter`.
#[php_class]
#[php(name = "Lunarlight\\Http\\Reference")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Reference;

#[php_impl]
impl Reference {
    /// `text` split into the five parts of a URI reference, as RFC 3986's
    /// Appendix B splits one: `scheme`, `authority`, `query` and `fragment`
    /// each `null` where it has none, and `path`, empty where it has none.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    #[php(sensitive(text))]
    pub fn split(text: &str) -> Result<ZBox<ZendHashTable>, PhpException> {
        let parts = reference::split(text);
        let mut split = ZendHashTable::new();
        split.insert("scheme", parts.scheme)?;
        split.insert("authority", parts.authority)?;
        split.insert("path", parts.path)?;
        split.insert("query", parts.query)?;
        split.insert("fragment", parts.fragment)?;
        Ok(split)
    }

    /// `reference` resolved against `base`, or `null` where the base has
    /// no scheme and so is no base.
    #[php(sensitive(base, reference))]
    pub fn resolve(base: &str, reference: &str) -> Option<String> {
        reference::resolve(base, reference)
    }
}
