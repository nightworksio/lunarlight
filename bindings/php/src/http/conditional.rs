//! `Lunarlight\Http\Conditions`: a request answered only where what it
//! names is, or is not, the version its client holds (RFC 9110, section
//! 13), weighed against the `Revision` a server has, told by an
//! `EntityTag` or by when it last changed.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use jiff::Timestamp;
use lunarlight_http::conditional;

use super::security::pairs;
use super::{Headers, held};
use crate::failure;
use crate::refusal::kinds;
use crate::thrown::made_by_factories;

kinds!(
    /// What a request's conditions make of the version a server has.
    Weighed = "Lunarlight\\Http\\Weighed", default Holds, [
        /// The request is carried out, and answered as one with no
        /// condition.
        Holds = "Holds": "holds",
        /// The client holds the version there is: a `304`.
        NotModified = "NotModified": "not_modified",
        /// The request is for another version: a `412`, and nothing is
        /// done.
        Failed = "Failed": "failed",
    ]
);

/// An entity tag: what a version is told from others by, and whether it is
/// weak, which says that two versions are as good as one another and not
/// that they are the same bytes. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\EntityTag")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct EntityTag(Option<conditional::EntityTag>);

#[php_impl]
impl EntityTag {
    /// `text` as one tag, whole, such as `"v1"` or `W/"v1"`, in printable
    /// ASCII, or `null` where it is not written so.
    pub fn read(text: &str) -> Option<Self> {
        conditional::EntityTag::read(text).map(|tag| Self(Some(tag)))
    }

    /// The strong tag of the body whose SHA-256 is `digest`, as
    /// `hash('sha256', $body, true)` answers it: two bodies of one tag are
    /// the same bytes. It is of the body as it is sent, so of one that is
    /// compressed, after it was.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `digest` is not 32 bytes.
    pub fn of_sha256(digest: BinarySlice<u8>) -> Result<Self, PhpException> {
        let digest = <[u8; 32]>::try_from(<&[u8]>::from(digest))
            .map_err(|_| failure::value_error("a SHA-256 digest is 32 bytes"))?;
        Ok(Self(Some(conditional::EntityTag::of_sha256(&digest))))
    }

    /// Whether it is weak.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_weak(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.is_weak())
    }

    /// The tag as an `ETag` writes it.
    ///
    /// # Errors
    ///
    /// As `$weak`.
    #[php(getter)]
    pub fn get_written(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.to_string())
    }

    /// Whether the two are the same bytes' tag: neither is weak, and they
    /// say the same.
    ///
    /// # Errors
    ///
    /// As `$weak`.
    pub fn strongly(&self, other: &EntityTag) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.strongly(held(other.0.as_ref())?))
    }

    /// Whether the two say the same, weak or not.
    ///
    /// # Errors
    ///
    /// As `$weak`.
    pub fn weakly(&self, other: &EntityTag) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.weakly(held(other.0.as_ref())?))
    }
}

/// The version a server has of what a request names: its entity tag, and
/// the second it was last changed at, each where it is known. Each change
/// answers a new one. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Revision")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Revision(Option<conditional::Revision>);

#[php_impl]
impl Revision {
    /// A version nothing is known of but that there is one.
    pub fn untold() -> Self {
        Self(Some(conditional::Revision::new()))
    }

    /// The same, told by `tag`.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made either with no constructor, which it
    /// never does.
    pub fn tagged(&self, tag: &EntityTag) -> Result<Self, PhpException> {
        let tag = held(tag.0.as_ref())?.clone();
        Ok(Self(Some(held(self.0.as_ref())?.clone().tagged(tag))))
    }

    /// The same, last changed at the second `seconds` since 1970, as
    /// `getTimestamp()` answers it, or `null` where that is before 1970 or
    /// past the last moment an HTTP date is written of.
    ///
    /// # Errors
    ///
    /// As `tagged()`.
    pub fn modified(&self, seconds: i64) -> Result<Option<Self>, PhpException> {
        let own = held(self.0.as_ref())?.clone();
        let at = Timestamp::from_second(seconds).ok();
        let dated = at.and_then(|at| own.modified(at));
        Ok(dated.map(|own| Self(Some(own))))
    }

    /// The headers an answer of it says it in, `etag` and `last-modified`,
    /// each where it is known.
    ///
    /// # Errors
    ///
    /// As `tagged()`, and memory for the list.
    pub fn write(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        pairs(held(self.0.as_ref())?.write())
    }
}

/// The conditions a request is to be answered under: its `If-Match`,
/// `If-Unmodified-Since`, `If-None-Match`, `If-Modified-Since` and
/// `If-Range`, and whether it reads. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Conditions")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Conditions(Option<conditional::Conditions>);

#[php_impl]
impl Conditions {
    /// The conditions of a request of `method`, spelt as HTTP spells it,
    /// whose headers are `headers`, of which it holds those of its
    /// conditions alone.
    pub fn read(method: &str, headers: &Headers) -> Self {
        Self(Some(conditional::Conditions::read(method, &headers.0)))
    }

    /// What they make of `held`, the version there is, or of there being
    /// none where it is `null`, in the order RFC 9110, section 13.2.2
    /// gives. `*` names whatever version there is. A time that cannot be
    /// read is passed over; a list of tags that cannot be read is passed
    /// over by a request that reads, and fails one that changes something.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made either with no constructor, which it
    /// never does.
    pub fn weigh(&self, held: Option<&Revision>) -> Result<Weighed, PhpException> {
        let version = held.and_then(|held| held.0.as_ref());
        Ok(match super::held(self.0.as_ref())?.weigh(version) {
            conditional::Weighed::Holds => Weighed::Holds,
            conditional::Weighed::NotModified => Weighed::NotModified,
            conditional::Weighed::Failed => Weighed::Failed,
        })
    }

    /// Whether a part of `held` may be answered, as the request's
    /// `If-Range` has it: where it names none, and where it names `held` by
    /// a strong tag, or by the very second it was last changed at where it
    /// has no tag, as two versions may be of one second. Where it may not,
    /// the whole is answered.
    ///
    /// # Errors
    ///
    /// As `weigh()`.
    pub fn lets_a_part_of(&self, held: &Revision) -> Result<bool, PhpException> {
        let version = super::held(held.0.as_ref())?;
        Ok(super::held(self.0.as_ref())?.lets_a_part_of(version))
    }

    /// Whether a `304` carries the header `name` that its `200` would, in
    /// any case: every one but those that say what a body is (RFC 9110,
    /// section 15.4.5), and but `Last-Modified` where the version is
    /// `tagged`, as the tag tells it better.
    pub fn not_modified_keeps(name: &str, tagged: bool) -> bool {
        conditional::not_modified_keeps(name, tagged)
    }
}
