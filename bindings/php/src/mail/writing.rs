//! `Lunarlight\Mail\Mail`, of static members alone: each part of a message
//! written alone, as a message writes it, over the crate's functions.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use super::{MailError, mailboxes_of};
use crate::thrown::made_by_factories;
use crate::time::given;

/// Each part of a message written alone: a field, a body in the
/// quoted-printable encoding, a date, a text made one line, and a message
/// as `DATA` carries it. Only its static methods are called.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Mail")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Mail;

#[php_impl]
impl Mail {
    /// The most characters of a line of a header, its CRLF aside (RFC 5322
    /// §2.1.1).
    const MOST_HEADER_LINE: usize = lunarlight_mail::MOST_HEADER_LINE;

    /// The most characters of a line that holds an encoded-word.
    const MOST_ENCODED_LINE: usize = lunarlight_mail::MOST_ENCODED_LINE;

    /// The most characters of one encoded-word (RFC 2047 §2).
    const MOST_ENCODED_WORD: usize = lunarlight_mail::MOST_ENCODED_WORD;

    /// The most bytes of a field's name.
    const MOST_FIELD_NAME: usize = lunarlight_mail::MOST_FIELD_NAME;

    /// The most characters of a line in the quoted-printable encoding (RFC
    /// 2045 §6.7).
    const MOST_QUOTED_LINE: usize = lunarlight_mail::MOST_QUOTED_LINE;

    /// The most bytes of a line of a message, its CRLF aside.
    const MOST_LINE: usize = lunarlight_mail::MOST_LINE;

    /// The field `name` holding `text` as unstructured text: encoded as RFC
    /// 2047 writes a word beyond ASCII, folded within `MOST_HEADER_LINE`
    /// characters, and ended by its CRLF.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_field_name` where `name` is no field's name.
    #[php(sensitive(text))]
    pub fn unstructured_field(name: &str, text: &str) -> Result<String, PhpException> {
        lunarlight_mail::unstructured_field(name, text).map_err(MailError::thrown)
    }

    /// The field `name` holding `mailboxes`, a list of `Mailbox`es, each
    /// name quoted or encoded as it needs, folded and ended by its CRLF.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_field_name` where `name` is no field's name,
    /// and of `no_recipient` where `mailboxes` is empty, as a field lists
    /// at least one; a `TypeError` where one of them is no `Mailbox`.
    pub fn address_field(name: &str, mailboxes: &ZendHashTable) -> Result<String, PhpException> {
        let mailboxes = mailboxes_of(mailboxes)?;
        lunarlight_mail::address_field(name, &mailboxes).map_err(MailError::thrown)
    }

    /// `text` in the quoted-printable encoding (RFC 2045 §6.7): each of its
    /// lines, ended by CR LF, LF or CR, a line ended by CRLF, and a line
    /// longer than `MOST_QUOTED_LINE` characters broken by soft line
    /// breaks.
    #[php(sensitive(text))]
    pub fn quoted_printable(text: &str) -> String {
        lunarlight_mail::quoted_printable(text)
    }

    /// `at` as RFC 5322 §3.3 writes a date, in UTC as `+0000`, such as
    /// `Fri, 21 Nov 1997 15:55:06 +0000`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no `DateTimeInterface`.
    pub fn date(at: &Zval) -> Result<String, PhpException> {
        Ok(lunarlight_mail::date(given(at)?))
    }

    /// `text` as one line: every run of whitespace one space, every other
    /// control character removed, no space at either end.
    #[php(sensitive(text))]
    pub fn one_line(text: &str) -> String {
        lunarlight_mail::one_line(text)
    }

    /// `message` as `DATA` carries it: each line that starts with a dot
    /// given one more, its last line ended, and the line of a dot that
    /// ends it.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bare_line_end` where it holds a CR or an LF
    /// outside a CRLF pair, and of `line_too_long` where a line is longer
    /// than `MOST_LINE` bytes.
    #[php(sensitive(message))]
    pub fn stuffed(message: &str) -> Result<String, PhpException> {
        lunarlight_mail::stuffed(message).map_err(MailError::thrown)
    }
}
