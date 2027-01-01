//! `Lunarlight\Http\Target`: a request's target held to the one normal
//! form every reader of it agrees on, so a gate that checks a path and the
//! service that serves it read the same one.
//!
//! Its query may carry a token, as an OAuth callback's `code` does, and its
//! path a key, so each is handed over only through a method, what is of the
//! query as a `SecretText` or a `Secret`: a property is shown by
//! `var_export` and `json_encode` whatever a dump says. A dump shows the path
//! without a key in it, and the query withheld.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::refusal::{Refusal as _, kinds};
use super::{TargetError, held, listed, secret_text, text_from};
use crate::number;
use crate::secret::{Secret, SecretText};
use crate::thrown::made_by_factories;

kinds!(
    /// How the query of a target is read. Its path is read one way.
    QueryReading = "Lunarlight\\Http\\QueryReading", default Strict, into lunarlight_http::QueryReading, [
        /// As RFC 3986 writes a query.
        Strict = "Strict": "strict",
        /// As its client wrote it: every byte of ASCII that is seen but
        /// `#`, and no name that holds a `%`.
        AsWritten = "AsWritten": "as_written",
    ]
);

/// A request's target in origin form (RFC 9112, section 3.2.1), as its
/// bytes arrived, in the normal form: a path of segments that are none of
/// empty, `.` and `..`, each byte one a target holds as it is or escaped
/// once, and a query whose names are not encoded. Only the extension makes
/// one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Target")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Target(Option<lunarlight_http::Target>);

#[php_impl]
impl Target {
    /// The most bytes of a target that is read, unless a bound is given:
    /// what RFC 9112 asks every server to take.
    const MOST_BYTES: i64 = 8000;

    /// `raw` read as a request's target, within `most` bytes, its query as
    /// `query` says.
    ///
    /// # Errors
    ///
    /// A `TargetError` naming the first rule of the normal form it breaks,
    /// and the first byte that breaks it, and a `ValueError` where `most`
    /// is below zero.
    #[php(sensitive(raw), defaults(most = 8000, query = QueryReading::Strict))]
    pub fn read(raw: &str, most: i64, query: QueryReading) -> Result<Self, PhpException> {
        let most = number::count(most, "the most bytes")?;
        lunarlight_http::Target::read_as(raw, most, query.read())
            .map(|target| Self(Some(target)))
            .map_err(TargetError::thrown)
    }

    /// The target, as its bytes arrived: its path, and its query as a
    /// secret, which an OAuth callback's `code` or an `access_token` may be
    /// carried in.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn target(&self) -> Result<SecretText, PhpException> {
        Ok(secret_text(written(held(self.0.as_ref())?)))
    }

    /// The path, everything before the first `?`, as it arrived.
    ///
    /// # Errors
    ///
    /// As `target()`.
    pub fn path(&self) -> Result<String, PhpException> {
        text_from(self.0.as_ref(), lunarlight_http::Target::path)
    }

    /// The query, everything after the first `?`, as it arrived, or `null`
    /// where there is no `?`, as a `Secret`.
    ///
    /// # Errors
    ///
    /// As `target()`.
    pub fn query(&self) -> Result<Option<Secret>, PhpException> {
        let query = held(self.0.as_ref())?.query();
        Ok(query.map(|query| Secret::made(query.as_bytes(), None)))
    }

    /// Each segment of the path, decoded once: a `%2F` stays inside its
    /// segment.
    ///
    /// # Errors
    ///
    /// As `target()`.
    pub fn segments(&self) -> Result<Vec<String>, PhpException> {
        Ok(held(self.0.as_ref())?.segments())
    }

    /// The query's parameters in the order they came, each its name and its
    /// value as a `Secret`, `null` where it carries no `=`, as they arrived.
    ///
    /// # Errors
    ///
    /// As `target()`, and memory for the list.
    pub fn pairs(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        listed(
            held(self.0.as_ref())?
                .pairs()
                .into_iter()
                .map(|(name, value)| {
                    let value = value.map(|value| Secret::made(value.as_bytes(), None));
                    (name.to_owned(), value)
                }),
        )
    }

    /// What a dump shows of it: its path without a key in a segment of it, and
    /// its query withheld.
    ///
    /// # Errors
    ///
    /// As `target()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let target = held(self.0.as_ref())?;
        let mut shown = ZendHashTable::new();
        let path = lunarlight_secret::withheld::path_without_credentials(target.path());
        shown.insert("path", path)?;
        shown.insert("query", target.query().map(|_| lunarlight_secret::REDACTED))?;
        Ok(shown)
    }
}

/// `target` as a text that holds its query as a secret.
fn written(target: &lunarlight_http::Target) -> lunarlight_secret::SecretText {
    let path = lunarlight_secret::SecretText::plain(target.path());
    match target.query() {
        Some(query) => path
            .and("?")
            .and_secret(lunarlight_secret::Secret::new(query.to_owned())),
        None => path,
    }
}
