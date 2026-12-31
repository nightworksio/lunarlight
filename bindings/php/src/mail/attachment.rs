//! `Lunarlight\Mail\Attachment`, a file a message carries beside its text
//! or inside its HTML, over the crate's.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::MailError;

/// A file a message carries, written as a part of its own: its media type,
/// its name, and its bytes in base64. An inline part is one the HTML shows
/// by its content id, as `<img src="cid:…">`. Its name, its type and its
/// content id are checked as it is made, so none adds a field or a part.
/// Its bytes may be anything the caller sends, an invoice or a key, so
/// they leave through methods alone and no printing shows them.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Attachment")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Attachment(pub(super) lunarlight_mail::Attachment);

#[php_impl]
impl Attachment {
    /// The most bytes of an attachment's name.
    const MOST_FILENAME: usize = lunarlight_mail::MOST_FILENAME;

    /// The most bytes of an attachment's media type.
    const MOST_MEDIA_TYPE: usize = lunarlight_mail::MOST_MEDIA_TYPE;

    /// The most attachments one message carries, its inline parts among
    /// them.
    const MOST_ATTACHMENTS: usize = lunarlight_mail::MOST_ATTACHMENTS;

    /// The most characters of a line of base64 (RFC 2045 §6.8). Named as
    /// it is, since ext-php-rs would part the `E` from the `6`.
    #[php(name = "MOST_BASE64_LINE")]
    const MOST_BASE64_LINE: usize = lunarlight_mail::MOST_BASE64_LINE;

    /// The boundary between a message's text and its attachments.
    const MIXED_BOUNDARY: &'static str = lunarlight_mail::MIXED_BOUNDARY;

    /// The boundary between a message's HTML and the inline parts it shows.
    const RELATED_BOUNDARY: &'static str = lunarlight_mail::RELATED_BOUNDARY;

    /// `content`, named `filename`, of the media type `media_type`, such as
    /// `application/pdf`, which is written in lower case.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_filename` where `filename` is not the name of
    /// a file a reader saves, and of `bad_media_type` where `media_type` is
    /// not a type and a subtype, or is a `multipart` or `message` type.
    #[php(sensitive(content))]
    pub fn __construct(
        filename: &str,
        media_type: &str,
        content: BinarySlice<u8>,
    ) -> Result<Self, PhpException> {
        let content: &[u8] = content.into();
        let made = lunarlight_mail::Attachment::new(filename, media_type, content.to_vec());
        made.map(Self).map_err(MailError::thrown)
    }

    /// The same file as an inline part the HTML shows by `content_id`,
    /// such as `logo@example.org`, with its angle brackets or without them.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_content_id` where `content_id` is not a
    /// dot-atom of ASCII, `@` and a host name, of at most
    /// `MessageId::MOST_MESSAGE_ID` bytes.
    pub fn inline(&self, content_id: &str) -> Result<Self, PhpException> {
        let inline = self.0.clone().inline(content_id);
        inline.map(Self).map_err(MailError::thrown)
    }

    /// The name it is saved by.
    #[php(getter)]
    pub fn get_filename(&self) -> String {
        self.0.filename().to_owned()
    }

    /// Its media type, in lower case.
    #[php(getter)]
    pub fn get_media_type(&self) -> String {
        self.0.media_type().to_owned()
    }

    /// Its content id, without its angle brackets, where it is an inline
    /// part.
    #[php(getter)]
    pub fn get_content_id(&self) -> Option<String> {
        self.0.content_id().map(str::to_owned)
    }

    /// Its bytes.
    pub fn content(&self) -> Binary<u8> {
        Binary::from(self.0.content().to_vec())
    }

    /// The `cid:` URL the HTML shows it by, such as
    /// `cid:logo@example.org`, where it is an inline part.
    pub fn url(&self) -> Option<String> {
        self.0.url()
    }

    /// The part it is written as: its fields, a blank line, and its bytes
    /// in base64 in lines of `MOST_BASE64_LINE` characters, each ended by
    /// CRLF.
    pub fn part(&self) -> String {
        self.0.part()
    }
}
