//! `Lunarlight\Mail\Recipients`, `Envelope`, `Message` and `Written`: whom
//! a message goes to, whom it is sent from and to as SMTP says it, the
//! message to write, and the message as written, over the crate's.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use super::{
    Address, Attachment, MailError, Mailbox, MessageId, addresses_of, ids_of, mailboxes_of,
};
use crate::number::count;
use crate::time::given;

/// Whom a message goes to: `to` and `cc` written in its header, `bcc` in
/// its envelope alone.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Recipients")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Recipients(pub(super) lunarlight_mail::Recipients);

#[php_impl]
impl Recipients {
    /// The most recipients a message is sent to: the fewest an SMTP server
    /// must take (RFC 5321 §4.5.3.1.8).
    const MOST_RECIPIENTS: usize = lunarlight_mail::MOST_RECIPIENTS;

    /// The recipients in `to`, `cc` and `bcc`, each a list of `Mailbox`es,
    /// none where it is left out.
    ///
    /// # Errors
    ///
    /// A `MailError` of `no_recipient` where they name none, of
    /// `too_many_recipients` where they name more than `MOST_RECIPIENTS`,
    /// and of `repeated_recipient` where they name one address twice, in
    /// any case of its domain; a `TypeError` where one is no `Mailbox`.
    pub fn __construct(
        to: &ZendHashTable,
        cc: Option<&ZendHashTable>,
        bcc: Option<&ZendHashTable>,
    ) -> Result<Self, PhpException> {
        let listed = |list: Option<&ZendHashTable>| list.map_or(Ok(Vec::new()), mailboxes_of);
        let made = lunarlight_mail::Recipients::new(mailboxes_of(to)?, listed(cc)?, listed(bcc)?);
        made.map(Self).map_err(MailError::thrown)
    }

    /// Those written in the `To` field.
    #[php(getter)]
    pub fn get_to(&self) -> Vec<Mailbox> {
        self.0.to().iter().cloned().map(Mailbox).collect()
    }

    /// Those written in the `Cc` field.
    #[php(getter)]
    pub fn get_cc(&self) -> Vec<Mailbox> {
        self.0.cc().iter().cloned().map(Mailbox).collect()
    }

    /// Those the message goes to unnamed in it.
    #[php(getter)]
    pub fn get_bcc(&self) -> Vec<Mailbox> {
        self.0.bcc().iter().cloned().map(Mailbox).collect()
    }

    /// The place of the recipient at `index` of the envelope, which a
    /// `MailError`'s `$recipient` names, such as `cc[1]`: `to`, then `cc`,
    /// then `bcc`. `null` where there is none.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `index` is below 0.
    pub fn position(&self, index: i64) -> Result<Option<String>, PhpException> {
        let index: usize = count(index, "a recipient's place")?;
        Ok(self.0.position(index).map(|position| position.to_string()))
    }
}

/// Whom a message is sent from and to, as SMTP's `MAIL FROM` and `RCPT TO`
/// say it, apart from what its header says.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Envelope")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Envelope(pub(super) lunarlight_mail::Envelope);

#[php_impl]
impl Envelope {
    /// A message sent from `from` to each of `to`, a list of `Address`es,
    /// in its order.
    ///
    /// # Errors
    ///
    /// As `Recipients`' constructor says of `to`; a `TypeError` where one
    /// is no `Address`.
    pub fn __construct(from: &Address, to: &ZendHashTable) -> Result<Self, PhpException> {
        let from = from.held()?.clone();
        let made = lunarlight_mail::Envelope::new(from, addresses_of(to)?);
        made.map(Self).map_err(MailError::thrown)
    }

    /// The address it is sent from.
    #[php(getter)]
    pub fn get_from(&self) -> Address {
        Address(Some(self.0.from().clone()))
    }

    /// Every address it goes to.
    #[php(getter)]
    pub fn get_to(&self) -> Vec<Address> {
        self.0
            .to()
            .iter()
            .cloned()
            .map(|to| Address(Some(to)))
            .collect()
    }

    /// Whether an address of it is beyond ASCII, which only a server that
    /// offers SMTPUTF8 takes.
    pub fn needs_utf8(&self) -> bool {
        self.0.needs_utf8()
    }
}

/// A message to write: who sends it, whom it goes to, what it says and how
/// it threads. Each setting answers a new message. What it says holds a
/// sign-in link or a code as often as anything, so it has no property and
/// no printing shows its subject, its bodies or its fields.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Message")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Message(pub(super) lunarlight_mail::Message);

#[php_impl]
impl Message {
    /// The boundary between a message's alternatives (RFC 2046 §5.1.1).
    const BOUNDARY: &'static str = lunarlight_mail::BOUNDARY;

    /// A message from `from` to `recipients`, known by `id` and dated
    /// `date`, with no subject and an empty plain-text body.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `date` is no `DateTimeInterface`.
    pub fn __construct(
        from: &Mailbox,
        recipients: &Recipients,
        id: &MessageId,
        date: &Zval,
    ) -> Result<Self, PhpException> {
        let date = given(date)?;
        let (from, recipients, id) = (from.0.clone(), recipients.0.clone(), id.0.clone());
        Ok(Self(lunarlight_mail::Message::new(
            from, recipients, id, date,
        )))
    }

    /// The same message, its replies going to `mailbox` rather than to its
    /// sender.
    pub fn reply_to(&self, mailbox: &Mailbox) -> Self {
        Self(self.0.clone().reply_to(mailbox.0.clone()))
    }

    /// The same message, its subject `subject` made one line: every run of
    /// whitespace one space.
    #[php(sensitive(subject))]
    pub fn subject(&self, subject: &str) -> Self {
        Self(self.0.clone().subject(subject))
    }

    /// The same message, its plain-text body `text`.
    #[php(sensitive(text))]
    pub fn text(&self, text: &str) -> Self {
        Self(self.0.clone().text(text))
    }

    /// The same message, with `html` as the alternative to its plain text,
    /// written after it as the one a reader prefers.
    #[php(sensitive(html))]
    pub fn html(&self, html: &str) -> Self {
        Self(self.0.clone().html(html))
    }

    /// The same message, replying to `parent`, whose own `References` were
    /// `earlier`, a list of `MessageId`s: it is written `In-Reply-To`
    /// `parent`, and its `References` are `earlier` then `parent`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of `earlier` is no `MessageId`.
    pub fn in_reply_to(
        &self,
        parent: &MessageId,
        earlier: Option<&ZendHashTable>,
    ) -> Result<Self, PhpException> {
        let earlier = earlier.map_or(Ok(Vec::new()), ids_of)?;
        Ok(Self(self.0.clone().in_reply_to(parent.0.clone(), earlier)))
    }

    /// The same message, its `bcc` written in a `Bcc` field, for a
    /// transport that reads a message's recipients from its fields alone.
    pub fn bcc_written(&self) -> Self {
        Self(self.0.clone().bcc_written())
    }

    /// The same message, with the field `name` holding `value` made one
    /// line, written after its own fields, such as `Auto-Submitted:
    /// auto-generated` or a `List-Unsubscribe`.
    ///
    /// # Errors
    ///
    /// A `MailError` of `bad_field_name` where `name` is not a field's
    /// name, and of `reserved_field` where it is one the message writes
    /// itself, or one added already, in any case.
    #[php(sensitive(value))]
    pub fn field(&self, name: &str, value: &str) -> Result<Self, PhpException> {
        let added = self.0.clone().field(name, value);
        added.map(Self).map_err(MailError::thrown)
    }

    /// The same message, carrying `attachment` after its text, or, where it
    /// is an inline part, after its HTML.
    ///
    /// # Errors
    ///
    /// A `MailError` of `too_many_attachments` where it carries
    /// `Attachment::MOST_ATTACHMENTS` already, and of `repeated_content_id`
    /// where `attachment` is an inline part of a content id one it carries
    /// has, in any case.
    pub fn attach(&self, attachment: &Attachment) -> Result<Self, PhpException> {
        let attached = self.0.clone().attach(attachment.0.clone());
        attached.map(Self).map_err(MailError::thrown)
    }

    /// The message as it is sent, at most `most` bytes, and its envelope:
    /// CRLF lines none longer than 998 bytes, every part in the encoding
    /// every reader reads.
    ///
    /// # Errors
    ///
    /// A `MailError` of `inline_without_html` where it carries an inline
    /// part and has no HTML to show it, and of `too_large` where it would
    /// be longer than `most` bytes, refused before its attachments are
    /// written in base64; a `ValueError` where `most` is below 0.
    pub fn written(&self, most: i64) -> Result<Written, PhpException> {
        let most = count(most, "the most bytes of a message")?;
        let written = self.0.written(most).map_err(MailError::thrown)?;
        Ok(Written(written))
    }
}

/// A message as written, and the envelope it is sent in. The message is
/// what it says, so it leaves through `text()` alone.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Written")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Written(pub(super) lunarlight_mail::Written);

#[php_impl]
impl Written {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        crate::thrown::never_made()
    }

    /// Its envelope: its sender's address, and every recipient's, `bcc`
    /// among them.
    #[php(getter)]
    pub fn get_envelope(&self) -> Envelope {
        Envelope(self.0.envelope().clone())
    }

    /// The message.
    pub fn text(&self) -> String {
        self.0.text().to_owned()
    }
}
