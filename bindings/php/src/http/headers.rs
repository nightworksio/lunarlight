//! `Lunarlight\Http\Headers`: the headers a request or a response carries,
//! each value a `SecretText`, as a header may carry a credential.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use ext_php_rs::zend::ce;

use super::{HeaderError, ShownHeaders, header_value_of, listed, pairs_of, secret_text, text_of};
use crate::secret::SecretText;

/// Headers in the order they were given: each name as written and its
/// value as a `SecretText`, so a token in one is shown redacted in every
/// dump, and leaves only through `expose()`. A header given that cannot be
/// written as one header is not held, and `unsendable()` says why; a
/// client sends no request it names a fault for.
#[php_class]
#[php(name = "Lunarlight\\Http\\Headers")]
#[php(implements(ce = ce::countable, stub = "\\Countable"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Headers(pub(crate) lunarlight_http::Headers);

#[php_impl]
impl Headers {
    /// The headers of `headers`, each a pair of a name and a value, the
    /// value a text, a `Secret` or a `SecretText`, given in order as
    /// `with()` gives each. A text is held as `received()` holds one.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member is not such a pair.
    #[php(sensitive(headers))]
    pub fn __construct(headers: Option<&ZendHashTable>) -> Result<Self, PhpException> {
        let mut held = lunarlight_http::Headers::new();
        for (name, value) in headers.map(pairs_of).transpose()?.unwrap_or_default() {
            let name = text_of(name)?;
            let value = header_value_of(&name, value)?;
            held.add(name, value);
        }
        Ok(Self(held))
    }

    /// The headers of a message that came from elsewhere, as a client or a
    /// framework read them, each a pair of a name and a text. Nobody here
    /// knows which values are credentials, so each is held as one, but for
    /// those of `shown`, such as `Content-Type`, where the value reads as
    /// none: the set a new `ShownHeaders` is, where it is left out.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member is not a pair of texts of UTF-8.
    #[php(sensitive(headers))]
    pub fn received(
        headers: &ZendHashTable,
        shown: Option<&ShownHeaders>,
    ) -> Result<Self, PhpException> {
        let pairs = pairs_of(headers)?
            .into_iter()
            .map(|(name, value)| Ok((text_of(name)?, text_of(value)?)))
            .collect::<Result<Vec<_>, PhpException>>()?;
        let shown = shown_of(shown);
        Ok(Self(lunarlight_http::Headers::received_showing(
            pairs, &shown,
        )))
    }

    /// As `received()`, each value the bytes it arrived as, each byte read
    /// as the character of its own number, as Fetch reads a header: so a
    /// value past ASCII is read the same by every client.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member is not a pair of a text and a string.
    #[php(sensitive(headers))]
    pub fn received_bytes(
        headers: &ZendHashTable,
        shown: Option<&ShownHeaders>,
    ) -> Result<Self, PhpException> {
        let pairs = pairs_of(headers)?
            .into_iter()
            .map(|(name, value)| Ok((text_of(name)?, crate::php::text(value)?)))
            .collect::<Result<Vec<_>, PhpException>>()?;
        let shown = shown_of(shown);
        Ok(Self(lunarlight_http::Headers::received_bytes_showing(
            pairs, &shown,
        )))
    }

    /// The same headers, with `name` after any of that name, where it can
    /// be written as one header. A text is held as `received()` holds one:
    /// a secret but in a header that is shown, such as `Content-Type`. Where it cannot, it is not held, and
    /// `unsendable()` names the fault.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `value` is neither a text, a `Secret` nor a
    /// `SecretText`.
    #[php(sensitive(value))]
    pub fn with(&self, name: &str, value: &Zval) -> Result<Self, PhpException> {
        let mut held = self.0.clone();
        held.add(name, header_value_of(name, value)?);
        Ok(Self(held))
    }

    /// The same headers, with `name` set to `value` alone, in place of
    /// every value it held, and added as `with()` adds it.
    ///
    /// # Errors
    ///
    /// As `with()`.
    #[php(sensitive(value))]
    pub fn replacing(&self, name: &str, value: &Zval) -> Result<Self, PhpException> {
        let mut held = self.0.clone();
        held.set(name, header_value_of(name, value)?);
        Ok(Self(held))
    }

    /// The first value of `name`, in any case, or `null` where there is
    /// none.
    pub fn get(&self, name: &str) -> Option<SecretText> {
        self.0.get(name).cloned().map(secret_text)
    }

    /// Every value of `name`, in any case, in order.
    pub fn all(&self, name: &str) -> Vec<SecretText> {
        self.0.all(name).cloned().map(secret_text).collect()
    }

    /// Each header as a pair of its name and its value, in order.
    ///
    /// # Errors
    ///
    /// Memory for the list.
    pub fn pairs(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        listed(
            self.0
                .iter()
                .map(|(name, value)| (name.clone(), secret_text(value.clone()))),
        )
    }

    /// How many headers there are.
    pub fn count(&self) -> i64 {
        crate::number::whole(self.0.iter().len())
    }

    /// Why these headers cannot be sent, as a `HeaderError`, or `null`
    /// where they can: the first given that could not be written as one
    /// header, and otherwise the first held that cannot, as one received
    /// may be.
    ///
    /// # Errors
    ///
    /// An `Error` where the crate names a kind PHP has no case for.
    pub fn unsendable(&self) -> Result<Zval, PhpException> {
        crate::refusal::object::<HeaderError>(self.0.unsendable())
    }

    /// Why `name: value` cannot be written as one header, as a
    /// `HeaderError`, or `null` where it can: the name a token of RFC 9110,
    /// the value a field-value of it in ASCII, with no control byte but a
    /// tab and no space or tab at either end. The rule every header given
    /// to headers is held to, for whatever else writes one.
    ///
    /// # Errors
    ///
    /// As `unsendable()`.
    #[php(sensitive(name, value))]
    pub fn unwritable(name: &str, value: &str) -> Result<Zval, PhpException> {
        crate::refusal::object::<HeaderError>(lunarlight_http::Headers::unwritable(name, value))
    }

    /// Why a header received, `name: value`, is not a header of RFC 9110,
    /// as a `HeaderError`, or `null` where it is: as `unwritable()`, but a
    /// byte past ASCII is taken, as RFC 9110 lets a message carry one.
    ///
    /// # Errors
    ///
    /// As `unsendable()`.
    #[php(sensitive(name, value))]
    pub fn malformed(name: &str, value: &str) -> Result<Zval, PhpException> {
        crate::refusal::object::<HeaderError>(lunarlight_http::Headers::malformed(name, value))
    }

    /// Whether `text` is a token of RFC 9110, whole: what a header's name,
    /// a method and a parameter's name are written as.
    pub fn is_token(text: BinarySlice<u8>) -> bool {
        std::str::from_utf8(text.into()).is_ok_and(lunarlight_http::is_token)
    }

    /// What a dump shows of them: each name, and its value as it is shown,
    /// each secret in it redacted, and a credential withheld where the
    /// header carries one, however it was given.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let headers = lunarlight_http::withheld::shown_each(self.0.iter());
        let headers = headers.map(|(name, value)| (name.to_owned(), value));
        let mut shown = ZendHashTable::new();
        shown.insert("headers", listed(headers)?)?;
        Ok(shown)
    }
}

/// The set of `shown`, and the standard one where it was left out.
fn shown_of(shown: Option<&ShownHeaders>) -> lunarlight_http::ShownHeaders {
    shown.map(|shown| shown.0.clone()).unwrap_or_default()
}
