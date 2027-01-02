//! A message's header fields, written whole: tokens joined by single
//! spaces, folded where a line would grow too long, and text that is not
//! plain ASCII written as RFC 2047 encoded-words.

use std::fmt::Write as _;

use crate::address::Mailbox;
use crate::error::{Error, Kind};

/// The most characters of a header line where the writer chooses where
/// lines end (RFC 5322 §2.1.1: at most 998, and no more than 78 should).
pub const MOST_HEADER_LINE: usize = 78;
/// The most characters of a header line holding an encoded-word
/// (RFC 2047 §2).
pub const MOST_ENCODED_LINE: usize = 76;
/// The most characters of one encoded-word (RFC 2047 §2).
pub const MOST_ENCODED_WORD: usize = 75;
/// The most bytes of a field's name: the name and its colon fill at most
/// one line of [`MOST_HEADER_LINE`].
pub const MOST_FIELD_NAME: usize = 77;
/// The most characters one character takes in Q-encoded text: four bytes of
/// UTF-8, each written `=XX`.
const MOST_ENCODED_CHARACTER: usize = 12;
/// The most characters an encoded-word of one character takes after its
/// space: an encoded-word is started only on a line with room for this.
const MOST_WIDTH: usize = 1 + OPEN.len() + MOST_ENCODED_CHARACTER + CLOSE.len();

const OPEN: &str = "=?UTF-8?Q?";
const CLOSE: &str = "?=";
/// The characters Q-encoded text holds as themselves: those RFC 2047 §5(3)
/// allows in a phrase, which §5(1) allows in unstructured text too, less `=`
/// and `_`, which Q encoding gives a meaning of their own (§4.2).
const AS_THEMSELVES: &[u8] = b"!*+-/";

/// The field `name` holding `text` as unstructured text (RFC 5322 §3.2.5),
/// ended by its CRLF: its words as they are where it is printable ASCII
/// that reads as nothing but itself and fits the lines, else as
/// encoded-words. A `Subject` is written so.
///
/// Every line break and control character in `text` is written encoded, so
/// no text adds a field; a caller that wants one line of a title makes it
/// one with [`one_line`](crate::one_line) first.
///
/// # Errors
///
/// [`Kind::BadFieldName`] where `name` is not printable ASCII without a
/// colon, of at most [`MOST_FIELD_NAME`] bytes.
pub fn unstructured_field(name: &str, text: &str) -> Result<String, Error> {
    let mut head = Head::default();
    head.field(named(name)?).unstructured(text);
    Ok(head.into_text())
}

/// The field `name` listing `mailboxes`, ended by its CRLF: each a
/// name-addr (RFC 5322 §3.4), joined by commas and folded after them. A
/// `To`, a `Cc` or a `Reply-To` is written so.
///
/// # Errors
///
/// [`Kind::BadFieldName`] as [`unstructured_field`] says, and
/// [`Kind::NoRecipient`] where `mailboxes` is empty, as a field lists at
/// least one.
pub fn address_field(name: &str, mailboxes: &[Mailbox]) -> Result<String, Error> {
    let name = named(name)?;
    if mailboxes.is_empty() {
        return Err(Error::new(Kind::NoRecipient));
    }
    let mut head = Head::default();
    head.listed(name, mailboxes);
    Ok(head.into_text())
}

/// `name`, where it is a field's name: printable ASCII but the colon
/// (RFC 5322 §2.2), of at most [`MOST_FIELD_NAME`] bytes.
pub(crate) fn named(name: &str) -> Result<&str, Error> {
    if (1..=MOST_FIELD_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|byte| (b'!'..=b'~').contains(&byte) && byte != b':')
    {
        Ok(name)
    } else {
        Err(Error::new(Kind::BadFieldName))
    }
}

/// A message's header block, each field written whole.
#[derive(Debug, Default)]
pub(crate) struct Head {
    text: String,
}

impl Head {
    /// A field named `name`, written until the field ends.
    pub(crate) fn field(&mut self, name: &str) -> Field<'_> {
        self.text.push_str(name);
        self.text.push(':');
        Field {
            width: name.len().saturating_add(1),
            encoded: false,
            text: &mut self.text,
        }
    }

    /// The field `name` listing `mailboxes`, where there are any.
    pub(crate) fn listed(&mut self, name: &str, mailboxes: &[Mailbox]) {
        if let Some((last, rest)) = mailboxes.split_last() {
            let mut field = self.field(name);
            for mailbox in rest {
                field.mailbox(mailbox, false);
            }
            field.mailbox(last, true);
        }
    }

    /// The header block, its last field ended.
    pub(crate) fn into_text(self) -> String {
        self.text
    }
}

/// One header field being written: tokens joined by single spaces, a line
/// folded before a token that would make it longer than RFC 5322 and
/// RFC 2047 allow.
#[derive(Debug)]
pub(crate) struct Field<'head> {
    text: &'head mut String,
    width: usize,
    encoded: bool,
}

impl Field<'_> {
    /// `token` whole, after a space or a fold.
    pub(crate) fn token(&mut self, token: &str) {
        let most = if self.encoded {
            MOST_ENCODED_LINE
        } else {
            MOST_HEADER_LINE
        };
        if self.width.saturating_add(1).saturating_add(token.len()) > most {
            self.fold();
        }
        self.text.push(' ');
        self.text.push_str(token);
        self.width = self.width.saturating_add(1).saturating_add(token.len());
    }

    /// `text` as encoded-words, each sized to the line it starts on.
    pub(crate) fn encoded(&mut self, text: &str) {
        self.encoded_between(text, "", "");
    }

    /// `text` as encoded-words, `before` written ahead of the first of them
    /// and `after` behind the last, each word sized so that the line it
    /// stands on holds it with both.
    pub(crate) fn encoded_between(&mut self, text: &str, before: &str, after: &str) {
        let mut characters = text.chars().peekable();
        let mut ahead = before;
        while let Some(first) = characters.next() {
            let beside = ahead.len().saturating_add(after.len());
            if self.width.saturating_add(MOST_WIDTH).saturating_add(beside) > MOST_ENCODED_LINE {
                self.fold();
            }
            let room = MOST_ENCODED_WORD.min(
                MOST_ENCODED_LINE
                    .saturating_sub(self.width)
                    .saturating_sub(1)
                    .saturating_sub(beside),
            );
            let mut word = String::from(ahead);
            word.push_str(OPEN);
            word.push_str(&q_encoded(first));
            while let Some(&character) = characters.peek() {
                let written = q_encoded(character);
                if word
                    .len()
                    .saturating_sub(ahead.len())
                    .saturating_add(written.len())
                    .saturating_add(CLOSE.len())
                    > room
                {
                    break;
                }
                word.push_str(&written);
                characters.next();
            }
            word.push_str(CLOSE);
            if characters.peek().is_none() {
                word.push_str(after);
            }
            ahead = "";
            self.encoded = true;
            self.token(&word);
        }
    }

    /// `text` as unstructured text (RFC 5322 §3.2.5): its words as they are
    /// where it is printable ASCII that reads as nothing but itself and fits
    /// the lines, else as encoded-words.
    pub(crate) fn unstructured(&mut self, text: &str) {
        let words: Vec<&str> = text.split(' ').collect();
        if plain(text)
            && words
                .iter()
                .all(|word| !word.is_empty() && word.len() < MOST_HEADER_LINE)
        {
            for word in words {
                self.token(word);
            }
        } else {
            self.encoded(text);
        }
    }

    /// `mailbox` as a name-addr (RFC 5322 §3.4), its display name where it
    /// has one and its address always between angle brackets, so no reader
    /// takes an address for an encoded-word.
    pub(crate) fn mailbox(&mut self, mailbox: &Mailbox, last: bool) {
        if let Some(name) = mailbox.name() {
            self.phrase(name);
        }
        let comma = if last { "" } else { "," };
        self.token(&format!("<{}>{comma}", mailbox.address()));
    }

    /// `name` as a phrase: a quoted string where it is printable ASCII that
    /// reads as nothing but itself and fits a line, else encoded-words
    /// (RFC 2047 §5(3)). A name holds no quote or backslash
    /// ([`Mailbox::new`]), so the quoted string needs no escape.
    fn phrase(&mut self, name: &str) {
        let quoted = format!("\"{name}\"");
        if plain(name) && quoted.len() < MOST_HEADER_LINE {
            self.token(&quoted);
        } else {
            self.encoded(name);
        }
    }

    fn fold(&mut self) {
        self.text.push_str("\r\n");
        self.width = 0;
        self.encoded = false;
    }
}

/// A field ends where it is dropped, so no field is left without its line
/// end.
impl Drop for Field<'_> {
    fn drop(&mut self) {
        self.text.push_str("\r\n");
    }
}

/// Whether `text` is printable ASCII holding nothing a reader decodes as an
/// encoded-word (RFC 2047 §5: "it may be necessary to encode ordinary text
/// that looks like an encoded-word").
pub(crate) fn plain(text: &str) -> bool {
    text.bytes().all(|byte| (b' '..=b'~').contains(&byte)) && !text.contains("=?")
}

/// `character` as Q-encoded text (RFC 2047 §4.2).
fn q_encoded(character: char) -> String {
    let mut written = String::new();
    let mut bytes = [0; 4];
    for &byte in character.encode_utf8(&mut bytes).as_bytes() {
        if byte.is_ascii_alphanumeric() || AS_THEMSELVES.contains(&byte) {
            written.push(char::from(byte));
        } else if byte == b' ' {
            written.push('_');
        } else {
            // Writing to a `String` does not fail.
            let _ = write!(written, "={byte:02X}");
        }
    }
    written
}

#[cfg(test)]
mod tests;
