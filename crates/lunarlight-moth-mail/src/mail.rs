//! A mail as an application composes it: whom it goes to, its subject,
//! its text and its HTML part.

use std::fmt;

use lunarlight_mail::Mailbox;

use crate::error::{MailError, MailErrorKind};

/// The most bytes a message is written in, its fields and both of its
/// parts in their encodings, unless the mailer says another: a megabyte,
/// which a mail of words is far below and every provider takes.
pub const MOST_MESSAGE_BYTES: usize = 1024 * 1024;

/// A mail an application composed: whom it goes to, its subject, its
/// plain text and, where it has one, its HTML part.
///
/// Each address is read as `lunarlight-mail` reads a mailbox, so none
/// holds a line break, a comma or a second address, and no text handed
/// here adds a field or a recipient. The subject is written as one line.
/// How many recipients it names, and how long it may be, are judged as
/// it is sent.
///
/// Its `Debug` shows how many it goes to, whether it names where replies
/// go and how long its parts are, and neither an address nor a word of
/// it: a mail holds a sign-in link as often as anything.
#[derive(Clone, PartialEq, Eq)]
pub struct Mail {
    pub(crate) to: Vec<Mailbox>,
    pub(crate) reply_to: Option<Mailbox>,
    pub(crate) subject: String,
    pub(crate) text: String,
    pub(crate) html: Option<String>,
}

impl Mail {
    /// A mail to `to`, `local@domain` or `Name <local@domain>`, of the
    /// subject `subject`, that says `text`.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::BadMail`] where `to` is no mailbox, with
    /// `lunarlight-mail`'s reason, which repeats nothing of it.
    pub fn new(to: &str, subject: &str, text: &str) -> Result<Self, MailError> {
        Ok(Self {
            to: vec![mailbox(to)?],
            reply_to: None,
            subject: subject.to_owned(),
            text: text.to_owned(),
            html: None,
        })
    }

    /// The same mail, going to `to` as well.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new) refuses an address.
    pub fn also(mut self, to: &str) -> Result<Self, MailError> {
        self.to.push(mailbox(to)?);
        Ok(self)
    }

    /// The same mail, its replies going to `to` rather than where the
    /// mailer sends them.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new) refuses an address.
    pub fn reply_to(self, to: &str) -> Result<Self, MailError> {
        Ok(Self {
            reply_to: Some(mailbox(to)?),
            ..self
        })
    }

    /// The same mail, with `html` beside its text, as the part a reader
    /// that shows HTML prefers. It is sent as it is written: what an
    /// application puts into it from elsewhere, it escapes.
    #[must_use]
    pub fn html(self, html: &str) -> Self {
        Self {
            html: Some(html.to_owned()),
            ..self
        }
    }
}

/// The mailbox `text` writes, an address beyond ASCII among them, which a
/// transport that cannot carry one refuses.
fn mailbox(text: &str) -> Result<Mailbox, MailError> {
    Mailbox::parse_utf8(text).map_err(|refused| MailError::said(MailErrorKind::BadMail, refused))
}

impl fmt::Debug for Mail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mail")
            .field("recipients", &self.to.len())
            .field("reply_to", &self.reply_to.is_some())
            .field("subject_bytes", &self.subject.len())
            .field("text_bytes", &self.text.len())
            .field("html_bytes", &self.html.as_ref().map(String::len))
            .finish()
    }
}

#[cfg(test)]
mod tests;
