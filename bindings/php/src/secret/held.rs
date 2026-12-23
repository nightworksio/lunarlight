//! How a `Secret` is made of the crate's and handed to it: a secret of PHP
//! is bytes and one a text holds is text, and each is derived from the
//! other, so its name and the hosts it is bound to go with it.

use ext_php_rs::exception::PhpException;
#[cfg(any(feature = "http", feature = "redact"))]
use ext_php_rs::types::ClassRef;
use ext_php_rs::types::{ZendClassObject, Zval};

use super::Secret;
use crate::failure;

impl Secret {
    /// The secret whose value is `value`, named `name` where it has one.
    pub(crate) fn made(value: &[u8], name: Option<&str>) -> Self {
        Self(lunarlight_secret::Secret::named_if(name, value))
    }

    /// The secret as one a text holds, whose value is text, with its
    /// expiry.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the value is not UTF-8, which says nothing of
    /// it.
    pub(crate) fn text(&self) -> Result<lunarlight_secret::Secret<String>, PhpException> {
        // The bytes are copied only once they are known to be text, straight
        // into the new secret: a copy made first would be dropped unzeroized
        // with the error where they are not.
        let value = std::str::from_utf8(self.0.expose())
            .map(str::to_owned)
            .map_err(|_| failure::value_error("a secret in a text is UTF-8"))?;
        let held: lunarlight_secret::Secret<String> = self.0.derived(value);
        Ok(match self.0.expires() {
            Some(expires) => held.with_expires(expires),
            None => held,
        })
    }

    /// A secret the crate made, whose value is text, as PHP holds one: with
    /// the name, the hosts and the expiry the crate gave it. Whether what
    /// is made from a key goes where the key goes is the crate's to say,
    /// so the glue hands its answer over whole and names nothing again.
    pub(crate) fn of_text(secret: &lunarlight_secret::Secret<String>) -> Self {
        let made: lunarlight_secret::Secret<Vec<u8>> = secret.derived(secret.expose().as_bytes());
        Self(match secret.expires() {
            Some(expires) => made.with_expires(expires),
            None => made,
        })
    }

    /// The secret of a text, as an object of PHP's, with its expiry.
    pub(crate) fn object(secret: &lunarlight_secret::Secret<String>) -> Zval {
        let mut object = ZendClassObject::new(Self::of_text(secret));
        // The value takes a reference of its own, and the box lets go of
        // the one it held as it drops.
        let mut held = Zval::new();
        held.set_object(object.get_mut_zend_obj());
        held
    }
}

/// What PHP handed over where a `Secret` or a text is taken: one reading
/// of the two for every call that takes either, each of which makes of
/// them what it holds.
#[cfg(any(feature = "http", feature = "redact"))]
pub(crate) enum Handed<'a> {
    /// A `Secret`, whose value is read where it lies.
    Secret(ClassRef<'a, Secret>),
    /// A text, as its bytes.
    Text(&'a [u8]),
}

#[cfg(any(feature = "http", feature = "redact"))]
impl<'a> Handed<'a> {
    /// `value` as a `Secret` or a text, or nothing where it is neither.
    pub(crate) fn of(value: &'a Zval) -> Option<Self> {
        if let Some(secret) = value.extract::<ClassRef<'a, Secret>>() {
            return Some(Self::Secret(secret));
        }
        crate::php::bytes(value).map(Self::Text)
    }

    /// The bytes it holds: the secret's value, or the text's.
    pub(crate) fn bytes(&self) -> &[u8] {
        match self {
            Self::Secret(secret) => secret.0.expose(),
            Self::Text(text) => text,
        }
    }
}
