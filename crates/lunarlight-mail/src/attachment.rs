//! A file a message carries beside its text: its media type, its name as
//! RFC 2231 and RFC 2047 write one, and its bytes in base64.

use std::fmt::{self, Write as _};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::address::hides;
use crate::error::{Error, Kind};
use crate::header::{Head, MOST_HEADER_LINE, plain};

/// The most bytes of an attachment's name: what a file's name holds on the
/// file systems a reader saves it to.
pub const MOST_FILENAME: usize = 255;
/// The most bytes of an attachment's media type: a type and a subtype of at
/// most 127 characters each and the slash between them (RFC 6838 §4.2).
pub const MOST_MEDIA_TYPE: usize = 255;
/// The most attachments one message carries.
pub const MOST_ATTACHMENTS: usize = 100;
/// The most characters of a line of base64 (RFC 2045 §6.8).
pub const MOST_BASE64_LINE: usize = 76;
/// The boundary between a message's text and its attachments (RFC 2046
/// §5.1.3). It holds `=_`, which neither base64 nor the quoted-printable
/// encoding holds, and is no beginning of [`BOUNDARY`](crate::BOUNDARY)'s
/// nor it of this, so no part holds either boundary.
pub const MIXED_BOUNDARY: &str = "=_mixed";

/// The bytes of one line of base64: [`MOST_BASE64_LINE`] characters, four
/// for each three bytes.
const LINE_BYTES: usize = MOST_BASE64_LINE / 4 * 3;
/// The most bytes of one part of a type: the restricted name RFC 6838 §4.2
/// allows.
const MOST_NAME_PART: usize = 127;
/// The characters RFC 6838 §4.2 allows in a type's or a subtype's name
/// besides letters and digits, none of which starts one.
const NAME_CHARACTERS: &[u8] = b"!#$&-^_.+";
/// The characters an RFC 2231 value holds as themselves: the `attr-char`
/// of RFC 5987 §3.2.1, which every reader of RFC 2231 takes.
const ATTRIBUTE_CHARACTERS: &[u8] = b"!#$&+-.^_`|~";
/// What starts a name in RFC 2231's extended form: its charset and an empty
/// language.
const EXTENDED: &str = "UTF-8''";

/// A file a message carries, written as a part of its own after the text
/// (RFC 2183): its media type, its name, and its bytes in base64.
///
/// Its name and its type are checked when it is made, so no name or type
/// ends a line, closes a parameter or names a boundary: no attachment adds
/// a field or a part.
#[derive(Clone, PartialEq, Eq)]
pub struct Attachment {
    filename: String,
    media_type: String,
    content: Vec<u8>,
}

impl Attachment {
    /// `content`, named `filename`, of the media type `media_type`, such as
    /// `application/pdf`, which is written in lower case.
    ///
    /// # Errors
    ///
    /// [`Kind::BadFilename`] where `filename` is empty, `.` or `..`, longer
    /// than [`MOST_FILENAME`] bytes, or holds a control character, a line
    /// separator, a quote, a slash, a backslash or a character that hides
    /// or reorders text; [`Kind::BadMediaType`] where `media_type` is not a
    /// type and a subtype of letters, digits and `!#$&-^_.+`, each started by
    /// a letter or a digit, of at most [`MOST_MEDIA_TYPE`] bytes, or is a
    /// `multipart` or `message` type, which a part in base64 is not
    /// (RFC 2045 §6.4).
    pub fn new(filename: &str, media_type: &str, content: Vec<u8>) -> Result<Self, Error> {
        if !named(filename) {
            return Err(Error::new(Kind::BadFilename));
        }
        let media_type = typed(media_type).ok_or(Error::new(Kind::BadMediaType))?;
        Ok(Self {
            filename: filename.to_owned(),
            media_type,
            content,
        })
    }

    /// The name it is saved by.
    #[must_use]
    pub fn filename(&self) -> &str {
        &self.filename
    }

    /// Its media type, in lower case.
    #[must_use]
    pub fn media_type(&self) -> &str {
        &self.media_type
    }

    /// Its bytes.
    #[must_use]
    pub fn content(&self) -> &[u8] {
        &self.content
    }

    /// The part it is written as: its `Content-Type` naming it as RFC 2047
    /// writes a name, for the readers that read a name nowhere else, its
    /// `Content-Disposition` naming it as RFC 2231 writes one, its
    /// `Content-Transfer-Encoding`, a blank line, and its bytes in base64
    /// in lines of [`MOST_BASE64_LINE`] characters, each ended by CRLF.
    #[must_use]
    pub fn part(&self) -> String {
        let mut part = self.fields();
        part.push_str(&base64(&self.content));
        part
    }

    /// The part's length in bytes, worked out before its base64 is.
    pub(crate) fn length(&self) -> usize {
        self.fields()
            .len()
            .saturating_add(base64_length(self.content.len()))
    }

    /// The part's fields and the blank line after them.
    fn fields(&self) -> String {
        let mut head = Head::default();
        {
            let mut field = head.field("Content-Type");
            field.token(&format!("{};", self.media_type));
            let quoted = format!("name=\"{}\"", self.filename);
            if plain(&self.filename) && quoted.len() < MOST_HEADER_LINE {
                field.token(&quoted);
            } else {
                // RFC 2047 §5 keeps encoded-words out of a quoted string,
                // and the readers that name a file by this parameter
                // alone decode them there all the same.
                field.encoded_between(&self.filename, "name=\"", "\"");
            }
        }
        {
            let mut field = head.field("Content-Disposition");
            field.token("attachment;");
            let quoted = format!("filename=\"{}\"", self.filename);
            if plain(&self.filename) && quoted.len() < MOST_HEADER_LINE {
                field.token(&quoted);
            } else {
                for segment in extended(&self.filename) {
                    field.token(&segment);
                }
            }
        }
        head.field("Content-Transfer-Encoding").token("base64");
        let mut fields = head.into_text();
        fields.push_str("\r\n");
        fields
    }
}

/// Its name, its type and its length; never its bytes, which may be large.
impl fmt::Debug for Attachment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attachment")
            .field("filename", &self.filename)
            .field("media_type", &self.media_type)
            .field("length", &self.content.len())
            .finish()
    }
}

/// Whether `filename` is the name of a file a reader saves: not empty, `.`
/// or `..`, at most [`MOST_FILENAME`] bytes, and no character that ends a
/// line, closes a quoted string, names a directory, or hides or reorders
/// text.
fn named(filename: &str) -> bool {
    (1..=MOST_FILENAME).contains(&filename.len())
        && filename != "."
        && filename != ".."
        && !filename.chars().any(|character| {
            character.is_control()
                || hides(character)
                || matches!(character, '\u{2028}' | '\u{2029}' | '"' | '/' | '\\')
        })
}

/// `media_type` in lower case, where it is a type and a subtype as
/// RFC 6838 §4.2 names them, and not a composite type.
fn typed(media_type: &str) -> Option<String> {
    let (kind, subtype) = media_type.split_once('/')?;
    let restricted = |name: &str| {
        (1..=MOST_NAME_PART).contains(&name.len())
            && name.bytes().enumerate().all(|(at, byte)| {
                byte.is_ascii_alphanumeric() || (at > 0 && NAME_CHARACTERS.contains(&byte))
            })
    };
    let composite = kind.eq_ignore_ascii_case("multipart") || kind.eq_ignore_ascii_case("message");
    (restricted(kind) && restricted(subtype) && !composite).then(|| media_type.to_ascii_lowercase())
}

/// `filename` as the `filename*` parameter of RFC 2231 §3 and §4: its
/// bytes in UTF-8, each but an `attr-char` written `%XX`, in one segment
/// where it fits a line and in numbered ones where it does not, each
/// holding whole characters and all but the last ended by `;`.
fn extended(filename: &str) -> Vec<String> {
    let encoded: Vec<String> = filename.chars().map(percent_encoded).collect();
    let whole = format!("filename*={EXTENDED}{}", encoded.concat());
    if whole.len() < MOST_HEADER_LINE {
        return vec![whole];
    }
    let mut segments: Vec<String> = Vec::new();
    let mut segment = format!("filename*0*={EXTENDED}");
    for character in encoded {
        // A segment, its `;` and the space before it fill at most a line.
        if segment
            .len()
            .saturating_add(character.len())
            .saturating_add(2)
            > MOST_HEADER_LINE
        {
            segment.push(';');
            segments.push(std::mem::take(&mut segment));
            segment = format!("filename*{}*=", segments.len());
        }
        segment.push_str(&character);
    }
    segments.push(segment);
    segments
}

/// `character` in UTF-8, each byte but an `attr-char` written `%XX`.
fn percent_encoded(character: char) -> String {
    let mut written = String::new();
    let mut bytes = [0; 4];
    for &byte in character.encode_utf8(&mut bytes).as_bytes() {
        if byte.is_ascii_alphanumeric() || ATTRIBUTE_CHARACTERS.contains(&byte) {
            written.push(char::from(byte));
        } else {
            // Writing to a `String` does not fail.
            let _ = write!(written, "%{byte:02X}");
        }
    }
    written
}

/// `bytes` in base64 (RFC 2045 §6.8), in lines of [`MOST_BASE64_LINE`]
/// characters, each ended by CRLF.
fn base64(bytes: &[u8]) -> String {
    let mut written = String::with_capacity(base64_length(bytes.len()));
    for line in bytes.chunks(LINE_BYTES) {
        STANDARD.encode_string(line, &mut written);
        written.push_str("\r\n");
    }
    written
}

/// How many characters `length` bytes take in base64 folded into lines,
/// their CRLFs counted.
const fn base64_length(length: usize) -> usize {
    let characters = length.div_ceil(3).saturating_mul(4);
    let lines = characters.div_ceil(MOST_BASE64_LINE);
    characters.saturating_add(lines.saturating_mul(2))
}

#[cfg(test)]
mod tests;
