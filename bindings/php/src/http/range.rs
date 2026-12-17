//! Byte ranges of RFC 9110, section 14: the `ByteRanges` a request's
//! `Range` asks for, the `ContentRange` a `206` answers with, and how a
//! server answers a range of a whole of known length, its `RangeAnswer`.
//!
//! A byte's position and a length are up to 64 bits, past what PHP's
//! integer holds, so each is its decimal digits: an `int` is taken where
//! one is given, and a text of digits where it is past `PHP_INT_MAX`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_http::range;

use super::refusal::Refusal as _;
use super::{ByteRangeError, Headers, Method, held};
use crate::failure;
use crate::thrown::made_by_factories;

/// A position or a length PHP handed over: an `int` from zero, or the
/// decimal digits of one up to 2^64 - 1.
///
/// # Errors
///
/// A `ValueError` where it is neither.
fn position(given: &Zval) -> Result<u64, PhpException> {
    let refused = || failure::value_error("a position is a whole number from 0, up to 2^64 - 1");
    if let Some(number) = given.long() {
        return u64::try_from(number).map_err(|_| refused());
    }
    given
        .str()
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(refused)
}

/// `position` as its decimal digits.
fn digits(position: u64) -> String {
    position.to_string()
}

/// One range a `Range` asks for: from a first byte to a last, from a first
/// byte to the end, or the last so many bytes. Only the extension makes
/// one.
#[php_class]
#[php(name = "Lunarlight\\Http\\ByteRange")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct ByteRange(pub(crate) Option<range::ByteRange>);

#[php_impl]
impl ByteRange {
    /// The bytes from `first` to the end.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `first` is no position.
    pub fn starting_at(first: &Zval) -> Result<Self, PhpException> {
        Ok(Self(Some(range::ByteRange::starting_at(position(first)?))))
    }

    /// The bytes from `first` to `last`, both counted, or `null` where
    /// `last` is before `first`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where either is no position.
    pub fn span(first: &Zval, last: &Zval) -> Result<Option<Self>, PhpException> {
        Ok(range::ByteRange::span(position(first)?, position(last)?).map(|span| Self(Some(span))))
    }

    /// The last `length` bytes, or `null` where `length` is 0.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `length` is no position.
    pub fn suffix(length: &Zval) -> Result<Option<Self>, PhpException> {
        Ok(range::ByteRange::suffix(position(length)?).map(|suffix| Self(Some(suffix))))
    }

    /// Its first byte, or `null` for a suffix.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_first(&self) -> Result<Option<String>, PhpException> {
        Ok(held(self.0.as_ref())?.first().map(digits))
    }

    /// Its last byte, or `null` where it runs to the end or is a suffix.
    ///
    /// # Errors
    ///
    /// As `first`.
    #[php(getter)]
    pub fn get_last(&self) -> Result<Option<String>, PhpException> {
        Ok(held(self.0.as_ref())?.last().map(digits))
    }

    /// The length of a suffix, or `null` for any other range.
    ///
    /// # Errors
    ///
    /// As `first`.
    #[php(getter)]
    pub fn get_suffix(&self) -> Result<Option<String>, PhpException> {
        Ok(held(self.0.as_ref())?.suffix_length().map(digits))
    }

    /// The range as a `Range` writes it after `bytes=`.
    ///
    /// # Errors
    ///
    /// As `first`.
    #[php(getter)]
    pub fn get_written(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.to_string())
    }

    /// The part of a whole of `length` bytes it names, or `null` where none
    /// of the whole is in it.
    ///
    /// # Errors
    ///
    /// As `first`, and a `ValueError` where `length` is no position.
    pub fn within(&self, length: &Zval) -> Result<Option<Part>, PhpException> {
        Ok(held(self.0.as_ref())?
            .within(position(length)?)
            .map(|part| Part(Some(part))))
    }
}

/// The ranges of a `Range`, in the order it asks for them. Only the
/// extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\ByteRanges")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct ByteRanges(Option<range::ByteRanges>);

#[php_impl]
impl ByteRanges {
    /// The most ranges a `Range` that is read asks for.
    const MOST_RANGES: i64 = 100;

    /// `field`, a `Range`, read.
    ///
    /// # Errors
    ///
    /// A `ByteRangeError` of `unit`, `malformed`, `number`, `backwards` or
    /// `too_many`, at the byte of the field the fault is at.
    #[php(sensitive(field))]
    pub fn read(field: &str) -> Result<Self, PhpException> {
        range::ByteRanges::read(field)
            .map(|ranges| Self(Some(ranges)))
            .map_err(ByteRangeError::thrown)
    }

    /// Its ranges, in order.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_ranges(&self) -> Result<Vec<ByteRange>, PhpException> {
        Ok(held(self.0.as_ref())?
            .ranges()
            .iter()
            .map(|range| ByteRange(Some(*range)))
            .collect())
    }

    /// The field as a `Range` writes it.
    ///
    /// # Errors
    ///
    /// As `ranges`.
    #[php(getter)]
    pub fn get_written(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.to_string())
    }

    /// How a server answers them for a whole of `length` bytes.
    ///
    /// # Errors
    ///
    /// As `ranges`, and a `ValueError` where `length` is no position.
    pub fn answer(&self, length: &Zval) -> Result<RangeAnswer, PhpException> {
        Ok(RangeAnswer(Some(
            held(self.0.as_ref())?.answer(position(length)?),
        )))
    }

    /// How a server answers a request made with `method` and `headers` for
    /// a whole of `length` bytes: the whole to any method but `GET`, and
    /// where the request has no `Range`, more than one, or one that cannot
    /// be read; and otherwise as `answer()` does.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `length` is no position.
    pub fn answering(
        method: Method,
        headers: &Headers,
        length: &Zval,
    ) -> Result<RangeAnswer, PhpException> {
        Ok(RangeAnswer(Some(range::answer(
            method.read(),
            &headers.0,
            position(length)?,
        ))))
    }
}

/// A part of a whole: its first and last byte, both counted. Only the
/// extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Part")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Part(Option<range::Part>);

#[php_impl]
impl Part {
    /// The bytes from `first` to `last`, or `null` where `last` is before
    /// `first`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where either is no position.
    pub fn of(first: &Zval, last: &Zval) -> Result<Option<Self>, PhpException> {
        Ok(range::Part::new(position(first)?, position(last)?).map(|part| Self(Some(part))))
    }

    /// Its first byte.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_first(&self) -> Result<String, PhpException> {
        Ok(digits(held(self.0.as_ref())?.first()))
    }

    /// Its last byte.
    ///
    /// # Errors
    ///
    /// As `first`.
    #[php(getter)]
    pub fn get_last(&self) -> Result<String, PhpException> {
        Ok(digits(held(self.0.as_ref())?.last()))
    }

    /// How many bytes it is.
    ///
    /// # Errors
    ///
    /// As `first`.
    #[php(getter)]
    pub fn get_length(&self) -> Result<String, PhpException> {
        Ok(digits(held(self.0.as_ref())?.length()))
    }
}

/// What a `Content-Range` says: the part sent and the whole's length, or,
/// in a `416`, the whole's length alone. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\ContentRange")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct ContentRange(pub(crate) Option<range::ContentRange>);

#[php_impl]
impl ContentRange {
    /// `field`, a `Content-Range`, read.
    ///
    /// # Errors
    ///
    /// A `ByteRangeError` as `ByteRanges::read()` has it, or of `beyond`
    /// where the whole ends before the part.
    #[php(sensitive(field))]
    pub fn read(field: &str) -> Result<Self, PhpException> {
        range::ContentRange::read(field)
            .map(|read| Self(Some(read)))
            .map_err(ByteRangeError::thrown)
    }

    /// The range of `part` of a whole of `complete` bytes, or of a whole of
    /// a length not said where it is `null`; `null` where the whole ends
    /// before the part.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `complete` is no position.
    pub fn of(part: &Part, complete: &Zval) -> Result<Option<Self>, PhpException> {
        let complete = if complete.is_null() {
            None
        } else {
            Some(position(complete)?)
        };
        Ok(held(part.0.as_ref())
            .ok()
            .and_then(|part| range::ContentRange::of(*part, complete))
            .map(|read| Self(Some(read))))
    }

    /// The range of a `416`, which names the whole's length alone.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `complete` is no position.
    pub fn unsatisfied(complete: &Zval) -> Result<Self, PhpException> {
        Ok(Self(Some(range::ContentRange::unsatisfied(position(
            complete,
        )?))))
    }

    /// The part sent, or `null` in a `416`'s.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_part(&self) -> Result<Option<Part>, PhpException> {
        Ok(held(self.0.as_ref())?.part().map(|part| Part(Some(part))))
    }

    /// The whole's length, or `null` where it is not said.
    ///
    /// # Errors
    ///
    /// As `part`.
    #[php(getter)]
    pub fn get_complete(&self) -> Result<Option<String>, PhpException> {
        Ok(held(self.0.as_ref())?.complete().map(digits))
    }

    /// The field as a `Content-Range` writes it.
    ///
    /// # Errors
    ///
    /// As `part`.
    #[php(getter)]
    pub fn get_written(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.to_string())
    }
}

/// How a server answers a request for ranges of a whole of known length:
/// its status, `200` for the whole, `206` for one part or `416` where no
/// part asked for is there, and the `Content-Range` it answers with. Only
/// the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\RangeAnswer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct RangeAnswer(Option<range::Answer>);

#[php_impl]
impl RangeAnswer {
    /// The status it is answered with.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_status(&self) -> Result<i64, PhpException> {
        Ok(i64::from(held(self.0.as_ref())?.status()))
    }

    /// The `Content-Range` it is answered with, or `null` for the whole.
    ///
    /// # Errors
    ///
    /// As `status`.
    #[php(getter)]
    pub fn get_content_range(&self) -> Result<Option<ContentRange>, PhpException> {
        Ok(held(self.0.as_ref())?
            .content_range()
            .map(|range| ContentRange(Some(range))))
    }
}
