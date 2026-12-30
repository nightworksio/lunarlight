//! `Lunarlight\Secret\SecretText`: a text that may carry secrets, kept as
//! its pieces.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_secret::Segment;

use super::{Bound, Carried, Secret};
use crate::asked::Asked;
use crate::entries::json_serializable;
use crate::failure;

/// A text that may carry secrets, such as a URL or a header value.
///
/// It is kept as its pieces rather than as one string, so showing it never
/// has to find the secret in it again: `Bot ` stays readable and the token
/// after it is redacted, with nothing guessed. Its string, its JSON and every
/// dump of it are the plain pieces with each secret's redaction between
/// them, and the text with its values leaves only through `expose()`.
#[php_class]
#[php(name = "Lunarlight\\Secret\\SecretText")]
#[php(implements(ce = json_serializable, stub = "\\JsonSerializable"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct SecretText(pub(crate) lunarlight_secret::SecretText);

#[php_impl]
impl SecretText {
    /// The text of `segments`, in their order, each a plain piece as its
    /// text or a `Secret`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a piece is neither, and a `ValueError` where one
    /// is not UTF-8.
    #[php(sensitive(segments))]
    pub fn __construct(segments: Option<&ZendHashTable>) -> Result<Self, PhpException> {
        let mut text = lunarlight_secret::SecretText::default();
        for segment in segments.into_iter().flat_map(ZendHashTable::values) {
            text = match piece(segment)? {
                Segment::Plain(plain) => text.and(plain),
                Segment::Secret(secret) => text.and_secret(secret),
            };
        }
        Ok(Self(text))
    }

    /// The text with nothing in it, to be added to.
    pub fn empty() -> Self {
        Self(lunarlight_secret::SecretText::default())
    }

    /// The text `value` is: plain where it is a text, a secret where it is a
    /// `Secret`, and itself where it is a `SecretText`.
    ///
    /// # Errors
    ///
    /// As the constructor's, for its one piece.
    #[php(sensitive(value))]
    pub fn of(value: &Zval) -> Result<Self, PhpException> {
        if let Some(text) = value.extract::<ClassRef<SecretText>>() {
            return Ok(Self(text.0.clone()));
        }
        Ok(Self(match piece(value)? {
            Segment::Plain(plain) => lunarlight_secret::SecretText::plain(plain),
            Segment::Secret(secret) => lunarlight_secret::SecretText::secret(secret),
        }))
    }

    /// The text with `text` after it, as plain text.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `text` is not UTF-8.
    #[php(sensitive(text))]
    pub fn and(&self, text: BinarySlice<u8>) -> Result<Self, PhpException> {
        Ok(Self(self.0.clone().and(plain(text.into())?)))
    }

    /// The text with `secret` after it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the secret is not UTF-8.
    pub fn and_secret(&self, secret: &Secret) -> Result<Self, PhpException> {
        Ok(Self(self.0.clone().and_secret(secret.text()?)))
    }

    /// The text with every secret's value, for the code that sends it and
    /// nothing else.
    pub fn expose(&self) -> String {
        self.0.expose().to_string()
    }

    /// The text with every secret redacted.
    pub fn redacted(&self) -> String {
        self.0.redacted()
    }

    /// The text with what `marker` answers for each secret in its place:
    /// a log that spells a redaction its own way writes it so.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `marker` is no callable or answers no text, and
    /// what it throws.
    pub fn redacted_with(&self, marker: &Zval) -> Result<String, PhpException> {
        let asked = Asked::of(marker, STAND_IN)?;
        let redacted = self.0.redacted_with(|secret| stood_in(&asked, secret));
        asked.answered(redacted)
    }

    /// The text of a URL as a log or an error shows it: each secret as the
    /// bare marker, and the query, a login, a fragment of parameters and a
    /// key in the path withheld, though a caller called them plain.
    pub fn without_credentials(&self) -> String {
        self.0.without_credentials()
    }

    /// Its secrets, in their order.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the objects.
    pub fn secrets(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut secrets = ZendHashTable::new();
        for secret in self.0.secrets() {
            secrets.push(Secret::object(secret))?;
        }
        Ok(secrets)
    }

    /// What it keeps of each secret in it that is bound to hosts, in their
    /// order: the name and the hosts, without the value.
    pub fn carried(&self) -> Vec<Carried> {
        self.0.carried().map(Carried::of).collect()
    }

    /// The hosts the whole text may be sent to: those every bound secret
    /// in it may go to, or nothing where none is bound.
    pub fn bound(&self) -> Option<Bound> {
        self.0.bound().map(Bound)
    }

    /// The whole text as one secret: its plain pieces and the values of
    /// its secrets, named and held to hosts as `derived()` says.
    pub fn whole(&self) -> Secret {
        Secret(self.0.derived(self.0.expose().as_bytes()))
    }

    /// A secret holding `value`, made from the whole text, such as a URL
    /// spelled again: it goes where the text may, under the name of the one
    /// bound secret in it, or of its one secret where none is bound, and is
    /// issued for no time.
    #[php(sensitive(value))]
    pub fn derived(&self, value: BinarySlice<u8>) -> Secret {
        let value: &[u8] = value.into();
        Secret(self.0.derived(value))
    }

    /// Whether any piece of it is a secret.
    pub fn holds_secret(&self) -> bool {
        self.0.holds_secret()
    }

    /// Its pieces, in their order, a plain one as its text and a secret as a
    /// `Secret`.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the pieces.
    pub fn segments(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut segments = ZendHashTable::new();
        for segment in self.0.segments() {
            match segment {
                Segment::Plain(plain) => segments.push(plain.as_str())?,
                Segment::Secret(secret) => segments.push(Secret::object(secret))?,
            }
        }
        Ok(segments)
    }

    /// `text` with each of `secrets` in it replaced by what `marker`
    /// answers for it, an empty one passed over. Values that overlap are
    /// one run with one stand-in, that of the longest, counted in UTF-8
    /// bytes, of two as long the first in the list. For a text that was
    /// never held in pieces, such as another system's words that quote what
    /// it was sent.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a secret is no `Secret` or `marker` is no
    /// callable or answers no text, a `ValueError` where the text or a
    /// secret is not UTF-8, and what `marker` throws.
    #[php(sensitive(text, secrets))]
    pub fn without_secrets(
        text: BinarySlice<u8>,
        secrets: &ZendHashTable,
        marker: &Zval,
    ) -> Result<String, PhpException> {
        let text = plain(text.into())?;
        let mut known = Vec::new();
        for secret in secrets.values() {
            let secret = secret
                .extract::<ClassRef<Secret>>()
                .ok_or_else(|| failure::type_error("a secret is a Secret"))?;
            known.push(secret.text()?);
        }
        let asked = Asked::of(marker, STAND_IN)?;
        let taken =
            lunarlight_secret::without_secrets(&text, &known, |secret| stood_in(&asked, secret));
        asked.answered(taken)
    }

    /// The redaction.
    pub fn __to_string(&self) -> String {
        self.0.redacted()
    }

    /// The redaction, as JSON writes it.
    pub fn json_serialize(&self) -> String {
        self.0.redacted()
    }
}

/// `bytes` as a text.
///
/// # Errors
///
/// A `ValueError` where they are not UTF-8, which says nothing of them.
fn plain(bytes: &[u8]) -> Result<String, PhpException> {
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| failure::value_error("a text is UTF-8"))
}

/// One piece of a text, from PHP: its text, or a `Secret`.
///
/// # Errors
///
/// As [`SecretText::__construct`]'s.
fn piece(value: &Zval) -> Result<Segment, PhpException> {
    if let Some(secret) = value.extract::<ClassRef<Secret>>() {
        return Ok(Segment::Secret(secret.text()?));
    }
    let bytes = value
        .zend_str()
        .ok_or_else(|| failure::type_error("a piece of a text is a string or a Secret"))?;
    Ok(Segment::Plain(plain(bytes.as_bytes())?))
}

/// Why a callable that stands in for a secret is refused.
const STAND_IN: &str = "what stands in for a secret is a callable";

/// What `asked` answers stands in for `secret`, handed to it as a `Secret`.
fn stood_in(asked: &Asked, secret: &lunarlight_secret::Secret<String>) -> String {
    let secret = Secret::object(secret);
    asked.ask(&secret, text_of, "what stands in for a secret is a string")
}

/// The text `answer` is, where it is a string.
fn text_of(answer: &Zval) -> Option<String> {
    answer.str().map(str::to_owned)
}
