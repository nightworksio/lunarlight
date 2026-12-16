//! `Lunarlight\Http\Target`: a request's target held to the one normal
//! form every reader of it agrees on, so a gate that checks a path and the
//! service that serves it read the same one.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::refusal::Refusal as _;
use super::{TargetError, held, listed, maybe_text_from, text_from};
use crate::number;
use crate::thrown::made_by_factories;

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

    /// `raw` read as a request's target, within `most` bytes.
    ///
    /// # Errors
    ///
    /// A `TargetError` naming the first rule of the normal form it breaks,
    /// and the first byte that breaks it, and a `ValueError` where `most`
    /// is below zero.
    #[php(sensitive(raw), defaults(most = 8000))]
    pub fn read(raw: &str, most: i64) -> PhpResult<Self> {
        lunarlight_http::Target::read_within(raw, number::count(most, "the most bytes")?)
            .map(|target| Self(Some(target)))
            .map_err(TargetError::thrown)
    }

    /// The target, as its bytes arrived.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_target(&self) -> PhpResult<String> {
        text_from(self.0.as_ref(), lunarlight_http::Target::as_str)
    }

    /// The path, everything before the first `?`, as it arrived.
    ///
    /// # Errors
    ///
    /// As `target`.
    #[php(getter)]
    pub fn get_path(&self) -> PhpResult<String> {
        text_from(self.0.as_ref(), lunarlight_http::Target::path)
    }

    /// The query, everything after the first `?`, as it arrived, or `null`
    /// where there is no `?`.
    ///
    /// # Errors
    ///
    /// As `target`.
    #[php(getter)]
    pub fn get_query(&self) -> PhpResult<Option<String>> {
        maybe_text_from(self.0.as_ref(), lunarlight_http::Target::query)
    }

    /// Each segment of the path, decoded once: a `%2F` stays inside its
    /// segment.
    ///
    /// # Errors
    ///
    /// As `target`.
    #[php(getter)]
    pub fn get_segments(&self) -> PhpResult<Vec<String>> {
        Ok(held(self.0.as_ref())?.segments())
    }

    /// The query's parameters in the order they came, each its name and its
    /// value, `null` where it carries no `=`, as they arrived.
    ///
    /// # Errors
    ///
    /// As `target`, and memory for the list.
    #[php(getter)]
    pub fn get_pairs(&self) -> PhpResult<ZBox<ZendHashTable>> {
        listed(
            held(self.0.as_ref())?
                .pairs()
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value.map(str::to_owned))),
        )
    }
}
