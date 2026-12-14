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
//! as one. A text is UTF-8: a secret that is not is refused where it is put
//! in a text, and the withholder reads what is not UTF-8 with each piece
//! that is not replaced by U+FFFD.

mod text;
mod withholder;

use std::cell::RefCell;

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::convert::{IntoZval, IntoZvalDyn};
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::{ClassFlags, DataType};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendCallable, Zval};
use ext_php_rs::zend::ce;
use lunarlight_secret::REDACTED;

use crate::entries::json_serializable;
use crate::{failure, interface};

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
/// one.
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
    const REDACTED: &'static str = REDACTED;

    /// The secret whose value is `value`, named `name` where it has a name.
    #[php(sensitive(value))]
    pub fn __construct(value: BinarySlice<u8>, name: Option<String>) -> Self {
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
    pub fn named(name: String, value: BinarySlice<u8>) -> Self {
        Self::made(value.into(), Some(name))
    }

    /// What the configuration calls it, or nothing where it has no name.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.0.name().map(str::to_owned)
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

    /// Whether `other` has the same name and the same value. The values are
    /// compared in time that does not depend on where they differ, so the
    /// time taken says nothing of either.
    pub fn same_as(&self, other: &Secret) -> bool {
        self.0 == other.0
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
    pub(crate) fn made(value: &[u8], name: Option<String>) -> Self {
        Self(match name {
            Some(name) => lunarlight_secret::Secret::named(name, value),
            None => lunarlight_secret::Secret::new(value),
        })
    }

    /// The secret as one a text holds, whose value is text.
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
        Ok(match self.0.name() {
            Some(name) => lunarlight_secret::Secret::named(name, value),
            None => lunarlight_secret::Secret::new(value),
        })
    }

    /// The secret of a text, as PHP holds one.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the object.
    pub(crate) fn object(secret: &lunarlight_secret::Secret<String>) -> PhpResult<Zval> {
        let value = secret.expose().as_bytes();
        Self::made(value, secret.name().map(str::to_owned))
            .into_zval(false)
            .map_err(PhpException::from)
    }
}

/// A callable of the application's, asked something for each piece the
/// crate walks, and the first thing that failed as it was asked: the
/// crate's walk cannot stop, so what failed is kept, nothing more is asked,
/// and it is thrown once the walk is done, in place of what the walk made.
pub(crate) struct Asked<'a> {
    callable: ZendCallable<'a>,
    failed: RefCell<Option<PhpException>>,
}

impl<'a> Asked<'a> {
    /// `callable`, to be asked.
    ///
    /// # Errors
    ///
    /// A `TypeError` that says `refused` where it is no callable.
    pub(crate) fn of(callable: &'a Zval, refused: &str) -> PhpResult<Self> {
        let callable = ZendCallable::new(callable).map_err(|_| failure::type_error(refused))?;
        Ok(Self {
            callable,
            failed: RefCell::new(None),
        })
    }

    /// What the callable answers for `argument`, as `read` reads it, or the
    /// default once anything failed. An answer `read` reads nothing of is a
    /// `TypeError` that says `wanted`.
    pub(crate) fn ask<T: Default>(
        &self,
        argument: &dyn IntoZvalDyn,
        read: fn(&Zval) -> Option<T>,
        wanted: &str,
    ) -> T {
        if self.failed.borrow().is_some() {
            return T::default();
        }
        let answer = self.callable.try_call(vec![argument]);
        match answer.map(|answer| read(&answer)) {
            Ok(Some(answer)) => answer,
            Ok(None) => self.failed(failure::type_error(wanted)),
            Err(_) => self.failed(failure::thrown()),
        }
    }

    /// Keeps `failed`, where nothing failed before it, and answers the
    /// default in place of what failed.
    pub(crate) fn failed<T: Default>(&self, failed: PhpException) -> T {
        self.failed.borrow_mut().get_or_insert(failed);
        T::default()
    }

    /// `answer`, or what failed first as it was made.
    ///
    /// # Errors
    ///
    /// That.
    pub(crate) fn answered<T>(self, answer: T) -> PhpResult<T> {
        self.failed.into_inner().map_or(Ok(answer), Err)
    }
}
