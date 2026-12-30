//! What a checked ID token says, which token it is, and until when it
//! holds.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use super::dumped;
use crate::time;

/// What a checked ID token says. Nothing shows who it is about.
#[php_class]
#[php(name = "Lunarlight\\OpenId\\IdToken")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct IdToken(pub(crate) lunarlight_openid::IdToken);

#[php_impl]
impl IdToken {
    /// Who issued it.
    #[php(getter)]
    pub fn get_issuer(&self) -> String {
        self.0.issuer().to_owned()
    }

    /// Which token it is: `openid:` and the SHA-256 of what its signature
    /// covers, in lower-case hex. A store that takes each token once
    /// remembers it by this.
    #[php(getter)]
    pub fn get_id(&self) -> String {
        self.0.id().to_owned()
    }

    /// Until when it holds, its expiry and the leeway after it, which a
    /// store remembers it for at least.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_until(&self) -> Result<Zval, PhpException> {
        time::date(self.0.until())
    }

    /// Who it is about, at its issuer: nothing, as an empty text, where a
    /// bearer token names no one.
    pub fn subject(&self) -> String {
        self.0.subject().unwrap_or_default().to_owned()
    }

    /// The claim `name` as text: a text as it is, and a number or a boolean
    /// as JSON writes it. Nothing where it is left out or is anything else.
    pub fn claim(&self, name: &str) -> Option<String> {
        self.0.claim(name)
    }

    /// What a dump shows of it: who issued it, and the redaction of whom it
    /// is about and of its claims.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        dumped(&[("issuer", Some(self.0.issuer()))], &["subject", "claims"])
    }
}
