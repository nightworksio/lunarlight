//! What a mail says, written once as the application starts, with a mark
//! where a link or a name goes.

use lunarlight_secret::Secret;
use lunarlight_xml::HtmlEscape;

use crate::error::{MailError, MailErrorKind};
use crate::mail::Mail;

/// Where the link goes in a wording's text and in its HTML part.
pub const LINK_MARK: &str = "{link}";

/// Where the name of what a mail is about goes, in the text and in the HTML
/// part of a wording that is given one.
pub const NAME_MARK: &str = "{name}";

/// What a mail says: its subject, its text and, where it has one, its
/// HTML part, each of the two with [`LINK_MARK`] where a link goes, in a
/// wording that carries one.
///
/// The subject is sent as it is written, and holds no link: a subject is
/// shown in a list of mails and kept in the logs a mail passes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    subject: String,
    text: String,
    html: Option<String>,
}

impl Template {
    /// A wording of the subject `subject` that says `text`, a plain text.
    #[must_use]
    pub fn new(subject: &str, text: &str) -> Self {
        Self {
            subject: subject.to_owned(),
            text: text.to_owned(),
            html: None,
        }
    }

    /// It, with the HTML part `html` beside its text.
    ///
    /// A link is written where [`LINK_MARK`] stands with `&`, `<`, `>`,
    /// `"` and `'` escaped, so it is put between the quotes of an `href`
    /// and in the words of the part alike. Everything else in `html` is
    /// the application's own, and is sent as it is written.
    #[must_use]
    pub fn html(self, html: &str) -> Self {
        Self {
            html: Some(html.to_owned()),
            ..self
        }
    }

    /// Its text and its HTML part, each where it has one.
    fn parts(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.text.as_str()).chain(self.html.as_deref())
    }

    /// Whether it carries a link: each of its parts has a place for one.
    /// A mail whose text shows the link and whose HTML part does not, or
    /// the other way, leaves some readers with nothing to follow.
    #[must_use]
    pub fn links(&self) -> bool {
        self.parts().all(|part| part.contains(LINK_MARK))
    }

    /// Whether it carries no link: none of its parts has a place for one.
    #[must_use]
    pub fn plain(&self) -> bool {
        !self.parts().any(|part| part.contains(LINK_MARK))
    }

    /// The mail to `to` that carries `link`: the link as it is in the
    /// text, and escaped in the HTML part.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unmarked`] where a part has no place for the link,
    /// and [`MailErrorKind::BadMail`] where `to` is no mailbox.
    pub fn linked(&self, to: &str, link: &Secret<String>) -> Result<Mail, MailError> {
        if !self.links() {
            return Err(MailError::new(MailErrorKind::Unmarked));
        }
        let link = link.expose().as_str();
        let escaped = HtmlEscape::new().escape(link);
        let text = self.text.replace(LINK_MARK, link);
        let html = self.html.as_ref();
        let html = html.map(|html| html.replace(LINK_MARK, &escaped));
        self.written(to, &text, html.as_deref())
    }

    /// The mail to `to` that says it as it is written, with no link.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Marked`] where a part has a place for a link,
    /// which would be sent as the mark itself, and
    /// [`MailErrorKind::BadMail`] where `to` is no mailbox.
    pub fn mail(&self, to: &str) -> Result<Mail, MailError> {
        if !self.plain() {
            return Err(MailError::new(MailErrorKind::Marked));
        }
        self.written(to, &self.text, self.html.as_deref())
    }

    /// The mail to `to` that says it with `name` wherever [`NAME_MARK`]
    /// stands: as it is in the text, and escaped in the HTML part. A part
    /// that has no place for it says nothing of the name.
    ///
    /// # Errors
    ///
    /// As [`mail`](Self::mail) says.
    pub fn named(&self, to: &str, name: &str) -> Result<Mail, MailError> {
        if !self.plain() {
            return Err(MailError::new(MailErrorKind::Marked));
        }
        let escaped = HtmlEscape::new().escape(name);
        let text = self.text.replace(NAME_MARK, name);
        let html = self.html.as_ref();
        let html = html.map(|html| html.replace(NAME_MARK, &escaped));
        self.written(to, &text, html.as_deref())
    }

    /// The mail to `to` of its subject, saying `text` and `html`.
    fn written(&self, to: &str, text: &str, html: Option<&str>) -> Result<Mail, MailError> {
        let mail = Mail::new(to, &self.subject, text)?;
        Ok(match html {
            Some(html) => mail.html(html),
            None => mail,
        })
    }
}

#[cfg(test)]
mod tests;
