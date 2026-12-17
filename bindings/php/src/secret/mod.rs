//! `Lunarlight\Secret\…`: the component, over its crate.
//!
//! `Secret` holds one value and `SecretText` a text with secrets in it, such
//! as a URL or a header value; nothing shows either's value but its
//! `expose()`. `Withholder` takes credentials out of another service's words
//! before an operator is shown them, and `HoldsSecret` is what a class of an
//! application's own implements that is made from a secret, to be shown as
//! that secret.
//!
//! A secret is bytes, as PHP's strings are, so a key that is no text is held
//! as one. A secret issued for a time carries when it expires, a date of
//! PHP's, which is no secret. A text is UTF-8: a secret that is not is refused where it is put
//! in a text, and the withholder reads what is not UTF-8 with each piece
//! that is not replaced by U+FFFD.

mod text;
mod withholder;

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::{ClassFlags, DataType};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, Zval};
use ext_php_rs::zend::ce;
use lunarlight_secret::{REDACTED, REDACTED_PREFIX};

use crate::entries::json_serializable;
use crate::{failure, interface, time};

pub(crate) use text::SecretText;
pub(crate) use withholder::Withholder;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<Secret>()
        .class::<SecretText>()
        .class::<Withholder>()
}

/// The interface a class of an application's own implements that is made
/// from a secret.
const HOLDS_SECRET: &str = "Lunarlight\\Secret\\HoldsSecret";

/// Declares `HoldsSecret`, what a class of an application's own implements
/// that is made from a secret, such as a key read from one, to be shown only
/// as that secret: its string and its JSON are the secret's redaction, which
/// names it where it has a name, and the secret leaves only through a method
/// of the class's own. Its `name()` is the name of the secret it was read
/// from, where it has one, and its `redacted()` how it is shown wherever its
/// bytes would be.
///
/// # Errors
///
/// Where PHP refuses the interface, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let name = FunctionBuilder::new_abstract("name").returns(DataType::String, false, true);
    let redacted =
        FunctionBuilder::new_abstract("redacted").returns(DataType::String, false, false);
    interface::declare(
        HOLDS_SECRET,
        &[
            (ce::stringable, "Stringable"),
            (json_serializable, "JsonSerializable"),
        ],
        vec![name, redacted],
    )
}

/// A secret's value, with the name its configuration gives it where it has
/// one, and when it stops being good where it is issued for a time.
///
/// A token that reaches a log is a token that has to be rotated, and it gets
/// there through a dump nobody thought about. So its string, its JSON and
/// every dump PHP makes of it show its redaction, `[REDACTED]`, or
/// `[REDACTED:NAME]` where it has a name, and it cannot be serialised: the
/// value is Rust's, which no printer of PHP reaches, and leaves only through
/// `expose()`.
#[php_class]
#[php(name = "Lunarlight\\Secret\\Secret")]
#[php(implements(ce = json_serializable, stub = "\\JsonSerializable"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Secret(pub(crate) lunarlight_secret::Secret<Vec<u8>>);

#[php_impl]
impl Secret {
    /// What is shown in place of a secret's value: one spelling for the whole
    /// of Lunarlight, so a scan for it finds every place a value was taken
    /// out.
    const REDACTED: &str = REDACTED;

    /// What every redaction opens with, named or not: what a scan for a
    /// place a value was taken out looks for, and what a text already
    /// redacted is told by.
    const REDACTED_PREFIX: &str = REDACTED_PREFIX;

    /// The value a stand-in holds: one every rule a credential is held to
    /// takes, and plainly no credential.
    const STAND_IN: &str = lunarlight_secret::STAND_IN;

    /// The secret whose value is `value`, named `name` where it has a name.
    #[php(sensitive(value))]
    pub fn __construct(value: BinarySlice<u8>, name: Option<&str>) -> Self {
        Self::made(value.into(), name)
    }

    /// A secret with no name: a key made in this process, or one whose name
    /// would say nothing.
    #[php(sensitive(value))]
    pub fn of(value: BinarySlice<u8>) -> Self {
        Self::made(value.into(), None)
    }

    /// The secret `name`, whose value is `value`. The name is shown wherever
    /// the value would be, so it is never a part of the secret itself.
    #[php(sensitive(value))]
    pub fn named(name: &str, value: BinarySlice<u8>) -> Self {
        Self::made(value.into(), Some(name))
    }

    /// A stand-in for the secret `name`, for what writes a request it never
    /// sends, such as a dry run or a preview: its value is `STAND_IN`, so a
    /// header written from it is written as one from the real secret would
    /// be, and it is shown by its name, as the real secret is.
    pub fn stand_in(name: &str) -> Self {
        Self(lunarlight_secret::Secret::stand_in(name))
    }

    /// How a secret named `name` is shown: `[REDACTED:NAME]`, with the name
    /// as it is, or `[REDACTED]` where it has no name. It is what
    /// `redacted()` answers, for a caller that writes a redaction by a name
    /// it holds no secret of.
    pub fn redaction(name: Option<&str>) -> String {
        lunarlight_secret::redaction(name)
    }

    /// What the configuration calls it, or nothing where it has no name.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.0.name().map(str::to_owned)
    }

    /// When it stops being good, a `DateTimeImmutable` in UTC, or nothing
    /// where it was issued for no time.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_expires(&self) -> Result<Option<Zval>, PhpException> {
        self.0.expires().map(time::date).transpose()
    }

    /// The same secret, good until `at`, a `DateTimeInterface`, and not from
    /// then on: a credential issued for a time, such as a token minted for
    /// an hour. The instant is no secret, but the secret is shown by its
    /// name alone, as every secret is.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date or its instant is outside what
    /// the engines read.
    pub fn with_expires(&self, at: &Zval) -> Result<Self, PhpException> {
        Ok(Self(self.0.clone().with_expires(time::given(at)?)))
    }

    /// Whether it is no longer good at `now`, a `DateTimeInterface`: from
    /// the instant it expires on, that instant included, as a token valid
    /// until a time is refused at it. A secret issued for no time never
    /// expires.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `now` is no date or its instant is outside what
    /// the engines read.
    pub fn expired_at(&self, now: &Zval) -> Result<bool, PhpException> {
        Ok(self.0.expired_at(time::given(now)?))
    }

    /// The value, for the code that sends it and nothing else: whatever is
    /// done with what it answers, writing it to a log included, is done by a
    /// caller that wrote `expose`.
    pub fn expose(&self) -> Binary<u8> {
        Binary::from(self.0.expose().clone())
    }

    /// How it is shown wherever a value would be: `[REDACTED:NAME]`, or
    /// `[REDACTED]` where it has no name.
    pub fn redacted(&self) -> String {
        self.0.redacted()
    }

    /// Whether `other` has the same name, the same expiry and the same
    /// value. The values are compared in time that does not depend on where
    /// they differ, so the time taken says nothing of either.
    pub fn same_as(&self, other: &Secret) -> bool {
        self.0 == other.0
    }

    /// Whether `presented`, such as a token that came with a request, is
    /// the value, in time that tells neither where the two differ nor how
    /// long the value is. The name and the expiry are not asked: what was
    /// presented has neither.
    #[php(sensitive(presented))]
    pub fn matches(&self, presented: BinarySlice<u8>) -> bool {
        self.0.matches(presented.into())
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
        let held = lunarlight_secret::Secret::named_if(self.0.name(), value);
        Ok(match self.0.expires() {
            Some(expires) => held.with_expires(expires),
            None => held,
        })
    }

    /// The secret of a text, as PHP holds one, with its expiry.
    pub(crate) fn object(secret: &lunarlight_secret::Secret<String>) -> Zval {
        let made = lunarlight_secret::Secret::named_if(secret.name(), secret.expose().as_bytes());
        let made = match secret.expires() {
            Some(expires) => made.with_expires(expires),
            None => made,
        };
        let mut object = ZendClassObject::new(Self(made));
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
