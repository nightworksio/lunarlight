//! `Lunarlight\Http\Multipart`: the parts of a form posted as
//! `multipart/form-data`, read from a body within `MultipartLimits`,
//! between the lines of the `Boundary` its `Content-Type` names.
//!
//! A part may be a password, so its content is a `Secret`, and a dump of
//! a form or of a part shows names alone. A field's name and a file's name
//! are text a stranger wrote, handed over as sent.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::multipart;

use super::refusal::Refusal as _;
use super::{MultipartError, held, listed, maybe_text_from};
use crate::number;
use crate::secret::Secret;
use crate::thrown::made_by_factories;

/// How much of a body is read: its bytes, its parts, and of each part its
/// headers, its content and its name. Each is checked before the work it
/// bounds.
#[php_class]
#[php(name = "Lunarlight\\Http\\MultipartLimits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct MultipartLimits(multipart::Limits);

#[php_impl]
impl MultipartLimits {
    /// The most bytes of a body that are read where none are given.
    const MOST_BYTES: i64 = 33_554_432;
    /// The most parts that are read where none are given.
    const MOST_PARTS: i64 = 1000;
    /// The most bytes of one part's headers that are read where none are
    /// given.
    const MOST_HEADER_BYTES: i64 = 8192;
    /// The most bytes of one part's content that are read where none are
    /// given.
    const MOST_PART_BYTES: i64 = 33_554_432;
    /// The most bytes of a part's name that are read where none are given.
    const MOST_NAME_BYTES: i64 = 256;

    /// At most `most_bytes` bytes of a body and `most_parts` parts, and of
    /// one part `most_header_bytes` bytes of headers, `most_part_bytes`
    /// bytes of content and `most_name_bytes` bytes of its name, each the
    /// reader's own where it is left out.
    ///
    /// # Errors
    ///
    /// A `ValueError` where one is below zero.
    pub fn __construct(
        most_bytes: Option<i64>,
        most_parts: Option<i64>,
        most_header_bytes: Option<i64>,
        most_part_bytes: Option<i64>,
        most_name_bytes: Option<i64>,
    ) -> Result<Self, PhpException> {
        let mut limits = multipart::Limits::new();
        if let Some(bytes) = most_bytes {
            limits = limits.bytes(number::limit(bytes)?);
        }
        if let Some(parts) = most_parts {
            limits = limits.parts(number::limit(parts)?);
        }
        if let Some(bytes) = most_header_bytes {
            limits = limits.header_bytes(number::limit(bytes)?);
        }
        if let Some(bytes) = most_part_bytes {
            limits = limits.part_bytes(number::limit(bytes)?);
        }
        if let Some(bytes) = most_name_bytes {
            limits = limits.name_bytes(number::limit(bytes)?);
        }
        Ok(Self(limits))
    }

    /// The most bytes of a body that are read.
    #[php(getter)]
    pub fn get_most_bytes(&self) -> i64 {
        number::whole(self.0.most_bytes())
    }

    /// The most parts that are read.
    #[php(getter)]
    pub fn get_most_parts(&self) -> i64 {
        number::whole(self.0.most_parts())
    }

    /// The most bytes of one part's headers that are read.
    #[php(getter)]
    pub fn get_most_header_bytes(&self) -> i64 {
        number::whole(self.0.most_header_bytes())
    }

    /// The most bytes of one part's content that are read.
    #[php(getter)]
    pub fn get_most_part_bytes(&self) -> i64 {
        number::whole(self.0.most_part_bytes())
    }

    /// The most bytes of a part's name that are read.
    #[php(getter)]
    pub fn get_most_name_bytes(&self) -> i64 {
        number::whole(self.0.most_name_bytes())
    }
}

/// The boundary a body's parts are told apart by, checked as RFC 2046,
/// section 5.1.1 writes one. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Boundary")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Boundary(Option<multipart::Boundary>);

#[php_impl]
impl Boundary {
    /// The most characters of a boundary.
    const MOST_BYTES: i64 = 70;

    /// `text` as a boundary, or `null` where it is none: from one to
    /// seventy letters, digits, spaces and `'()+_,-./:=?`, with no space at
    /// its end.
    pub fn read(text: &str) -> Option<Self> {
        multipart::Boundary::new(text).map(|read| Self(Some(read)))
    }

    /// The boundary `content_type` names, a `Content-Type` read as a media
    /// type: `null` where it is not `multipart/form-data`, cannot be read,
    /// or names no boundary or more than one.
    pub fn of(content_type: &str) -> Option<Self> {
        multipart::Boundary::of(content_type).map(|read| Self(Some(read)))
    }

    /// The boundary, as it was given.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_text(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.as_str().to_owned())
    }
}

/// One part of a form: a field's value, or a file, its content held as a
/// `Secret`. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\FormPart")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct FormPart(Option<multipart::Part>);

#[php_impl]
impl FormPart {
    /// The field's name, as it was sent: text a stranger wrote.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_name(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.name().to_owned())
    }

    /// The file's name, as it was sent, or `null` where the part is no
    /// file: text a stranger wrote, which may hold a path's separators,
    /// `..` or a control character, and names no place to store it.
    ///
    /// # Errors
    ///
    /// As `name`.
    #[php(getter)]
    pub fn get_file_name(&self) -> Result<Option<String>, PhpException> {
        maybe_text_from(self.0.as_ref(), multipart::Part::file_name)
    }

    /// The file's name where it can be one segment of a path, whole and as
    /// it is, or `null`: where the part is no file, or its name is empty,
    /// holds a `/`, a `\` or a control character, or is made of dots alone.
    ///
    /// # Errors
    ///
    /// As `name`.
    #[php(getter)]
    pub fn get_safe_name(&self) -> Result<Option<String>, PhpException> {
        maybe_text_from(self.0.as_ref(), multipart::Part::safe_name)
    }

    /// What the part's one `Content-Type` says, as it is written, or `null`
    /// where it has none, or more than one. It is the sender's word alone
    /// for what the content is.
    ///
    /// # Errors
    ///
    /// As `name`.
    #[php(getter)]
    pub fn get_content_type(&self) -> Result<Option<String>, PhpException> {
        maybe_text_from(self.0.as_ref(), multipart::Part::content_type)
    }

    /// The byte of the body the part starts at, after the line of its
    /// boundary.
    ///
    /// # Errors
    ///
    /// As `name`.
    #[php(getter)]
    pub fn get_at(&self) -> Result<i64, PhpException> {
        Ok(number::whole(held(self.0.as_ref())?.at()))
    }

    /// Each header, its name in lower case and its value without the space
    /// around it, in order.
    ///
    /// # Errors
    ///
    /// As `name`, and memory for the list.
    pub fn headers(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        listed(
            held(self.0.as_ref())?
                .headers()
                .map(|(name, value)| (name.to_owned(), value.to_owned())),
        )
    }

    /// The part's content, every byte between its headers and the line of
    /// the boundary after it.
    ///
    /// # Errors
    ///
    /// As `name`.
    pub fn content(&self) -> Result<Secret, PhpException> {
        Ok(Secret::made(held(self.0.as_ref())?.content(), None))
    }

    /// What a dump shows of it: its name, its file's name and how many
    /// bytes its content is.
    ///
    /// # Errors
    ///
    /// As `name`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let part = held(self.0.as_ref())?;
        let mut shown = ZendHashTable::new();
        shown.insert("name", part.name())?;
        shown.insert("fileName", part.file_name())?;
        shown.insert("bytes", number::whole(part.content().len()))?;
        Ok(shown)
    }
}

/// The parts of a form posted as `multipart/form-data`, in the order they
/// were written. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Multipart")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Multipart(Option<multipart::Multipart>);

#[php_impl]
impl Multipart {
    /// The media type of a form posted in parts, without its boundary.
    const MEDIA: &str = multipart::MEDIA;

    /// The parts `body` holds between the lines of `boundary`, within
    /// `limits`, the reader's own where they are left out.
    ///
    /// # Errors
    ///
    /// A `MultipartError` of the first fault from the start of the body,
    /// with the byte of the body it is at and the part it is in.
    #[php(sensitive(body))]
    pub fn read(
        body: BinarySlice<u8>,
        boundary: &Boundary,
        limits: Option<&MultipartLimits>,
    ) -> Result<Self, PhpException> {
        let limits = limits.map_or_else(multipart::Limits::new, |limits| limits.0);
        multipart::Multipart::read(body.into(), held(boundary.0.as_ref())?, limits)
            .map(|read| Self(Some(read)))
            .map_err(MultipartError::thrown)
    }

    /// The first name, in the order written, that more than one part is
    /// named, or `null`.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_repeated(&self) -> Result<Option<String>, PhpException> {
        maybe_text_from(self.0.as_ref(), multipart::Multipart::repeated)
    }

    /// Each part, in the order written.
    ///
    /// # Errors
    ///
    /// As `repeated`.
    pub fn parts(&self) -> Result<Vec<FormPart>, PhpException> {
        let parts = held(self.0.as_ref())?.parts().iter();
        Ok(parts.map(|part| FormPart(Some(part.clone()))).collect())
    }

    /// Every part named `name`, as it is written, in order.
    ///
    /// # Errors
    ///
    /// As `repeated`.
    pub fn all(&self, name: &str) -> Result<Vec<FormPart>, PhpException> {
        let parts = held(self.0.as_ref())?.all(name);
        Ok(parts.map(|part| FormPart(Some(part.clone()))).collect())
    }

    /// The part named `name`, or `null` where none is.
    ///
    /// # Errors
    ///
    /// A `MultipartError` of `repeated` where more than one part is named
    /// `name`, at the second of them: which is meant cannot be told.
    pub fn get(&self, name: &str) -> Result<Option<FormPart>, PhpException> {
        held(self.0.as_ref())?
            .get(name)
            .map(|part| part.map(|part| FormPart(Some(part.clone()))))
            .map_err(MultipartError::thrown)
    }

    /// Whether `name` can be one segment of a path, whole and as it is: it
    /// is not empty, holds no `/`, no `\` and no control character, and is
    /// not made of dots alone. Nothing is taken out of a name to make it
    /// safe: one that is not is refused.
    pub fn is_safe_name(name: &str) -> bool {
        multipart::safe_name(name).is_some()
    }

    /// What a dump shows of it: the names of its parts, in order.
    ///
    /// # Errors
    ///
    /// As `repeated`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let parts = held(self.0.as_ref())?.parts().iter();
        let names: Vec<String> = parts.map(|part| part.name().to_owned()).collect();
        let mut shown = ZendHashTable::new();
        shown.insert("names", names)?;
        Ok(shown)
    }
}
