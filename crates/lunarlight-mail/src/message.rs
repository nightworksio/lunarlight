//! A message, written as RFC 5322 and RFC 2045 to 2047 say, and the
//! envelope it is sent in.

use std::fmt;

use jiff::Timestamp;
use lunarlight_idna::host::is_host_name;

use crate::address::{Address, Characters, Mailbox, dot_atom};
use crate::attachment::{Attachment, MIXED_BOUNDARY, MOST_ATTACHMENTS, RELATED_BOUNDARY};
use crate::body::quoted_printable;
use crate::error::{Error, Kind};
use crate::header::{Head, named};

/// The most recipients a message is sent to: the fewest an SMTP server must
/// take (RFC 5321 §4.5.3.1.8).
pub const MOST_RECIPIENTS: usize = 100;
/// The boundary between a message's alternatives (RFC 2046 §5.1.1). It holds
/// `=_`, which no quoted-printable body holds (RFC 2045 §6.7), so no body
/// holds the boundary, whatever it says.
pub const BOUNDARY: &str = "=_alternative";
/// The most bytes of a message id between its angle brackets: what a line
/// holds with its field's name, so the id is written on one line.
pub const MOST_MESSAGE_ID: usize = 960;

/// The fields a message writes itself from its own parts, which
/// [`Message::field`] refuses so that each stands once. A field whose name
/// starts with `Content-` is refused too: a part's fields are the writer's.
const RESERVED: &[&str] = &[
    "Bcc",
    "Cc",
    "Date",
    "From",
    "In-Reply-To",
    "MIME-Version",
    "Message-ID",
    "References",
    "Reply-To",
    "Sender",
    "Subject",
    "To",
];

/// One of a message's lists of recipients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum List {
    /// `To`.
    To,
    /// `Cc`.
    Cc,
    /// `Bcc`, written in the envelope alone unless the message says so.
    Bcc,
}

impl List {
    /// The list's name, in lower case, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::To => "to",
            Self::Cc => "cc",
            Self::Bcc => "bcc",
        }
    }
}

/// A recipient by its place in a message's lists, such as `cc[1]`; never by
/// its address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Position {
    list: List,
    at: usize,
}

impl Position {
    /// Its list.
    #[must_use]
    pub const fn list(self) -> List {
        self.list
    }

    /// Its place in the list, from 0.
    #[must_use]
    pub const fn at(self) -> usize {
        self.at
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}[{}]", self.list.name(), self.at)
    }
}

/// Whom a message goes to: `to` and `cc` written in its header, `bcc` in its
/// envelope alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipients {
    to: Vec<Mailbox>,
    cc: Vec<Mailbox>,
    bcc: Vec<Mailbox>,
}

impl Recipients {
    /// The recipients in `to`, `cc` and `bcc`.
    ///
    /// # Errors
    ///
    /// [`Kind::NoRecipient`] where they name none,
    /// [`Kind::TooManyRecipients`] where they name more than
    /// [`MOST_RECIPIENTS`], and [`Kind::RepeatedRecipient`] where they name
    /// one address twice, in any case of its domain.
    pub fn new(to: Vec<Mailbox>, cc: Vec<Mailbox>, bcc: Vec<Mailbox>) -> Result<Self, Error> {
        let recipients = Self { to, cc, bcc };
        let addresses: Vec<&Address> = recipients.envelope().collect();
        counted(&addresses)?;
        Ok(recipients)
    }

    /// Those written in the `To` field.
    #[must_use]
    pub fn to(&self) -> &[Mailbox] {
        &self.to
    }

    /// Those written in the `Cc` field.
    #[must_use]
    pub fn cc(&self) -> &[Mailbox] {
        &self.cc
    }

    /// Those the message goes to unnamed in it.
    #[must_use]
    pub fn bcc(&self) -> &[Mailbox] {
        &self.bcc
    }

    /// Each recipient, `to`, then `cc`, then `bcc`, by its place.
    pub fn positioned(&self) -> impl Iterator<Item = (Position, &Mailbox)> {
        [
            (List::To, &self.to),
            (List::Cc, &self.cc),
            (List::Bcc, &self.bcc),
        ]
        .into_iter()
        .flat_map(|(list, mailboxes)| {
            mailboxes
                .iter()
                .enumerate()
                .map(move |(at, mailbox)| (Position { list, at }, mailbox))
        })
    }

    /// The place of the recipient at `index` of the envelope, which an
    /// [`Error::recipient`] names.
    #[must_use]
    pub fn position(&self, index: usize) -> Option<Position> {
        self.positioned().nth(index).map(|(position, _)| position)
    }

    /// Every address the message goes to: `to`, then `cc`, then `bcc`.
    pub fn envelope(&self) -> impl Iterator<Item = &Address> {
        self.to
            .iter()
            .chain(&self.cc)
            .chain(&self.bcc)
            .map(Mailbox::address)
    }
}

/// Whether `addresses` are recipients one message goes to: at least one,
/// at most [`MOST_RECIPIENTS`], each once.
fn counted(addresses: &[&Address]) -> Result<(), Error> {
    if addresses.is_empty() {
        return Err(Error::new(Kind::NoRecipient));
    }
    if addresses.len() > MOST_RECIPIENTS {
        return Err(Error::new(Kind::TooManyRecipients));
    }
    for (at, address) in addresses.iter().enumerate() {
        if addresses
            .iter()
            .skip(at.saturating_add(1))
            .any(|other| address.same(other))
        {
            return Err(Error::new(Kind::RepeatedRecipient));
        }
    }
    Ok(())
}

/// Whom a message is sent from and to, as SMTP's `MAIL FROM` and `RCPT TO`
/// say it, apart from what its header says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    from: Address,
    to: Vec<Address>,
}

impl Envelope {
    /// A message sent from `from` to each of `to`, in its order.
    ///
    /// # Errors
    ///
    /// As [`Recipients::new`] says of `to`.
    pub fn new(from: Address, to: Vec<Address>) -> Result<Self, Error> {
        counted(&to.iter().collect::<Vec<_>>())?;
        Ok(Self { from, to })
    }

    /// The address it is sent from.
    #[must_use]
    pub fn from(&self) -> &Address {
        &self.from
    }

    /// Every address it goes to.
    #[must_use]
    pub fn to(&self) -> &[Address] {
        &self.to
    }

    /// Whether an address of it is beyond ASCII, which only a server that
    /// offers SMTPUTF8 takes.
    #[must_use]
    pub fn needs_utf8(&self) -> bool {
        !self.from.is_ascii() || self.to.iter().any(|to| !to.is_ascii())
    }
}

/// A message's id (RFC 5322 §3.6.4), written between angle brackets.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MessageId(String);

impl MessageId {
    /// The id `left@domain`: `left` a dot-atom of ASCII and `domain` a host
    /// name, so the id is the `dot-atom-text` form every reader takes.
    ///
    /// Which `left` is unique is the caller's: a random value, or a key of
    /// what the message is about, at a domain the sender owns.
    ///
    /// # Errors
    ///
    /// [`Kind::BadMessageId`] where it is not such an id, or is longer than
    /// [`MOST_MESSAGE_ID`] bytes.
    pub fn new(left: &str, domain: &str) -> Result<Self, Error> {
        identity(left, domain)
            .map(Self)
            .ok_or(Error::new(Kind::BadMessageId))
    }

    /// The id `text` writes, with its angle brackets or without them.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn parse(text: &str) -> Result<Self, Error> {
        identified(text)
            .map(Self)
            .ok_or(Error::new(Kind::BadMessageId))
    }

    /// The id as written inside its angle brackets.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MessageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{}>", self.0)
    }
}

/// The id `left@domain`, where `left` is a dot-atom of ASCII, `domain` a
/// host name, and the two at most [`MOST_MESSAGE_ID`] bytes: a message id
/// and a content id alike.
fn identity(left: &str, domain: &str) -> Option<String> {
    let id = format!("{left}@{domain}");
    (dot_atom(left, Characters::Ascii) && is_host_name(domain) && id.len() <= MOST_MESSAGE_ID)
        .then_some(id)
}

/// The id `text` writes, with its angle brackets or without them, as
/// [`identity`] takes one.
pub(crate) fn identified(text: &str) -> Option<String> {
    let inside = text
        .strip_prefix('<')
        .and_then(|text| text.strip_suffix('>'))
        .unwrap_or(text);
    let (left, domain) = inside.rsplit_once('@')?;
    identity(left, domain)
}

/// Whether two content ids may be taken for one: the same in any case.
/// RFC 5322 holds an id's left part to its case, but a reader that finds
/// a `cid:` URL's part may not, and an id is ASCII, so no two ids a reader
/// could mix up stand in one message.
fn same_id(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other)
}

/// A message to write: who sends it, whom it goes to, what it says and
/// how it threads.
///
/// Each field it writes stands once: its own from its parts, and those a
/// caller adds with [`field`](Self::field). Every address and name is a
/// [`Mailbox`], read and checked, and every text of a field is written so
/// that it ends no line: no text it is handed adds a field, a recipient or
/// a part.
#[derive(Clone)]
pub struct Message {
    pub(crate) from: Mailbox,
    pub(crate) reply_to: Option<Mailbox>,
    pub(crate) recipients: Recipients,
    pub(crate) subject: String,
    pub(crate) text: String,
    pub(crate) html: Option<String>,
    id: MessageId,
    pub(crate) in_reply_to: Option<MessageId>,
    pub(crate) references: Vec<MessageId>,
    date: Timestamp,
    pub(crate) blind: bool,
    pub(crate) fields: Vec<(String, String)>,
    pub(crate) attachments: Vec<Attachment>,
}

impl Message {
    /// A message from `from` to `recipients`, known by `id` and dated
    /// `date`, with no subject and an empty plain-text body.
    #[must_use]
    pub fn new(from: Mailbox, recipients: Recipients, id: MessageId, date: Timestamp) -> Self {
        Self {
            from,
            reply_to: None,
            recipients,
            subject: String::new(),
            text: String::new(),
            html: None,
            id,
            in_reply_to: None,
            references: Vec::new(),
            date,
            blind: false,
            fields: Vec::new(),
            attachments: Vec::new(),
        }
    }

    /// The same message, its replies going to `mailbox` rather than to its
    /// sender.
    #[must_use]
    pub fn reply_to(self, mailbox: Mailbox) -> Self {
        Self {
            reply_to: Some(mailbox),
            ..self
        }
    }

    /// The same message, its subject `subject` made [`one_line`]: a subject
    /// is one line of a list of messages.
    #[must_use]
    pub fn subject(self, subject: &str) -> Self {
        Self {
            subject: one_line(subject),
            ..self
        }
    }

    /// The same message, its plain-text body `text`.
    #[must_use]
    pub fn text(self, text: &str) -> Self {
        Self {
            text: text.to_owned(),
            ..self
        }
    }

    /// The same message, with `html` as the alternative to its plain text
    /// (RFC 2046 §5.1.4), written after it as the one a reader prefers.
    #[must_use]
    pub fn html(self, html: &str) -> Self {
        Self {
            html: Some(html.to_owned()),
            ..self
        }
    }

    /// The same message, replying to `parent`, whose own `References` were
    /// `earlier` (RFC 5322 §3.6.4): it is written `In-Reply-To` `parent`,
    /// and its `References` are `earlier` then `parent`.
    #[must_use]
    pub fn in_reply_to(self, parent: MessageId, earlier: Vec<MessageId>) -> Self {
        Self {
            in_reply_to: Some(parent),
            references: earlier,
            ..self
        }
    }

    /// The same message, its `bcc` written in a `Bcc` field, for a
    /// transport that reads a message's recipients from its fields alone.
    /// Otherwise a blind copy stands in the envelope alone.
    #[must_use]
    pub fn bcc_written(self) -> Self {
        Self {
            blind: true,
            ..self
        }
    }

    /// The same message, with the field `name` holding `value` made
    /// [`one_line`], written after its own fields as unstructured text,
    /// such as `Auto-Submitted: auto-generated` (RFC 3834 §5) or a
    /// `List-Unsubscribe`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadFieldName`] where `name` is not a field's name, and
    /// [`Kind::ReservedField`] where it is one the message writes itself,
    /// or one added already, in any case.
    pub fn field(mut self, name: &str, value: &str) -> Result<Self, Error> {
        let name = named(name)?;
        let reserved = RESERVED
            .iter()
            .any(|reserved| reserved.eq_ignore_ascii_case(name))
            || name
                .get(..8)
                .is_some_and(|start| start.eq_ignore_ascii_case("Content-"))
            || self
                .fields
                .iter()
                .any(|(added, _)| added.eq_ignore_ascii_case(name));
        if reserved {
            return Err(Error::new(Kind::ReservedField));
        }
        self.fields.push((name.to_owned(), one_line(value)));
        Ok(self)
    }

    /// The same message, carrying `attachment` after its text and the
    /// attachments it carries already (RFC 2046 §5.1.3), or, where it is
    /// an [inline](Attachment::inline) part, after its HTML and the inline
    /// parts it carries already (RFC 2387).
    ///
    /// # Errors
    ///
    /// [`Kind::TooManyAttachments`] where it carries [`MOST_ATTACHMENTS`]
    /// already, inline parts among them, and
    /// [`Kind::RepeatedContentId`] where `attachment` is an inline part of
    /// a content id one it carries has, in any case, as no reader could
    /// tell which of the two the HTML shows.
    pub fn attach(mut self, attachment: Attachment) -> Result<Self, Error> {
        if self.attachments.len() >= MOST_ATTACHMENTS {
            return Err(Error::new(Kind::TooManyAttachments));
        }
        if let Some(id) = attachment.content_id()
            && self
                .attachments
                .iter()
                .filter_map(Attachment::content_id)
                .any(|carried| same_id(carried, id))
        {
            return Err(Error::new(Kind::RepeatedContentId));
        }
        self.attachments.push(attachment);
        Ok(self)
    }

    /// The message as it is sent, at most `most` bytes, and its envelope:
    /// CRLF lines of printable ASCII, a space or a tab, none longer than
    /// 998 bytes; an address beyond ASCII is written in UTF-8 (RFC 6532),
    /// which only a server that offers SMTPUTF8 takes.
    ///
    /// Its body is the one each part is read in by every reader, as the
    /// mail clients that write HTML with images write it:
    ///
    /// ```text
    /// multipart/mixed                  where it carries attachments
    ///   multipart/alternative          where it has HTML
    ///     text/plain
    ///     multipart/related            where it carries inline parts
    ///       text/html                  the root, which shows them
    ///       each inline part
    ///   each attachment
    /// ```
    ///
    /// The inline parts stand beside the HTML alone: a reader that shows the
    /// plain text lists none of them, and one that shows the HTML finds
    /// each by its content id in the part the HTML stands in (RFC 2387 §3:
    /// the root is the first part, of the type the `type` parameter names).
    ///
    /// # Errors
    ///
    /// [`Kind::InlineWithoutHtml`] where it carries an inline part and has
    /// no HTML to show it, and [`Kind::TooLarge`] where the message would
    /// be longer than `most` bytes; nothing of it is kept.
    pub fn written(&self, most: usize) -> Result<Written, Error> {
        if self.html.is_none()
            && self
                .attachments
                .iter()
                .any(|part| part.content_id().is_some())
        {
            return Err(Error::new(Kind::InlineWithoutHtml));
        }
        let mut head = Head::default();
        head.field("Date").token(&date(self.date));
        head.field("From").mailbox(&self.from, true);
        if let Some(reply_to) = &self.reply_to {
            head.field("Reply-To").mailbox(reply_to, true);
        }
        head.listed("To", self.recipients.to());
        head.listed("Cc", self.recipients.cc());
        if self.blind {
            head.listed("Bcc", self.recipients.bcc());
        }
        if !self.subject.is_empty() {
            head.field("Subject").unstructured(&self.subject);
        }
        head.field("Message-ID").token(&self.id.to_string());
        if let Some(parent) = &self.in_reply_to {
            head.field("In-Reply-To").token(&parent.to_string());
            let mut references = head.field("References");
            for earlier in self.references.iter().chain([parent]) {
                references.token(&earlier.to_string());
            }
        }
        for (name, value) in &self.fields {
            head.field(name).unstructured(value);
        }
        head.field("MIME-Version").token("1.0");
        let mut message = head.into_text();
        let attached: Vec<Vec<Piece<'_>>> = self
            .attachments
            .iter()
            .filter(|part| part.content_id().is_none())
            .map(|part| vec![Piece::Part(part)])
            .collect();
        let body = if attached.is_empty() {
            self.body()
        } else {
            multipart(
                "multipart/mixed",
                MIXED_BOUNDARY,
                [self.body()].into_iter().chain(attached),
            )
        };
        // The length is worked out first, so a message over its bound is
        // refused before its attachments are written in base64.
        let length = body
            .iter()
            .map(Piece::length)
            .fold(message.len(), usize::saturating_add);
        if length > most {
            return Err(Error::too_large(length, most));
        }
        message.reserve(length.saturating_sub(message.len()));
        for piece in &body {
            piece.write(&mut message);
        }
        Ok(Written {
            text: message,
            envelope: Envelope {
                from: self.from.address().clone(),
                to: self.recipients.envelope().cloned().collect(),
            },
        })
    }

    /// The message's text as a part: its plain text alone, or the plain
    /// text and the HTML as alternatives, the HTML beside the inline parts
    /// it shows where it carries any.
    fn body(&self) -> Vec<Piece<'_>> {
        let plain = Piece::Text(part("text/plain", &self.text));
        let Some(html) = &self.html else {
            return vec![plain];
        };
        let html = Piece::Text(part("text/html", html));
        let inline: Vec<Vec<Piece<'_>>> = self
            .attachments
            .iter()
            .filter(|part| part.content_id().is_some())
            .map(|part| vec![Piece::Part(part)])
            .collect();
        let shown = if inline.is_empty() {
            vec![html]
        } else {
            multipart(
                "multipart/related; type=\"text/html\"",
                RELATED_BOUNDARY,
                [vec![html]].into_iter().chain(inline),
            )
        };
        multipart(
            "multipart/alternative",
            BOUNDARY,
            [vec![plain], shown].into_iter(),
        )
    }
}

/// A stretch of a message's body: text as it is written, or an
/// attachment, whose length is known before its base64 is written.
enum Piece<'message> {
    Text(String),
    Part(&'message Attachment),
}

impl Piece<'_> {
    /// How many bytes it is written in.
    fn length(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Part(attachment) => attachment.length(),
        }
    }

    /// It, written at the end of `message`.
    fn write(&self, message: &mut String) {
        match self {
            Self::Text(text) => message.push_str(text),
            Self::Part(attachment) => message.push_str(&attachment.part()),
        }
    }
}

/// `parts` as one multipart entity of `media` (RFC 2046 §5.1.1): its
/// `Content-Type` naming `boundary`, a blank line, each part after its
/// delimiter and followed by the CRLF the next delimiter starts with, and
/// the close delimiter.
fn multipart<'message>(
    media: &str,
    boundary: &str,
    parts: impl Iterator<Item = Vec<Piece<'message>>>,
) -> Vec<Piece<'message>> {
    let mut pieces = vec![Piece::Text(format!(
        "Content-Type: {media}; boundary=\"{boundary}\"\r\n\r\n"
    ))];
    for part in parts {
        pieces.push(Piece::Text(format!("--{boundary}\r\n")));
        pieces.extend(part);
        pieces.push(Piece::Text("\r\n".to_owned()));
    }
    pieces.push(Piece::Text(format!("--{boundary}--\r\n")));
    pieces
}

impl fmt::Debug for Message {
    /// Whom it is from and to, how it threads and what it attaches, and
    /// how long its subject, its bodies and how many its own fields are,
    /// and not what they say: a message holds a sign-in link or a code as
    /// often as anything.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Message")
            .field("from", &self.from)
            .field("reply_to", &self.reply_to)
            .field("recipients", &self.recipients)
            .field("subject_bytes", &self.subject.len())
            .field("text_bytes", &self.text.len())
            .field("html_bytes", &self.html.as_ref().map(String::len))
            .field("id", &self.id)
            .field("in_reply_to", &self.in_reply_to)
            .field("references", &self.references)
            .field("date", &self.date)
            .field("blind", &self.blind)
            .field("fields", &self.fields.len())
            .field("attachments", &self.attachments)
            .finish()
    }
}

/// A message as written, and the envelope it is sent in.
#[derive(Clone, PartialEq, Eq)]
pub struct Written {
    text: String,
    envelope: Envelope,
}

impl Written {
    /// The message.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Its envelope: its sender's address, and every recipient's, `bcc`
    /// among them.
    #[must_use]
    pub fn envelope(&self) -> &Envelope {
        &self.envelope
    }

    /// The message and its envelope, apart.
    #[must_use]
    pub fn into_parts(self) -> (String, Envelope) {
        (self.text, self.envelope)
    }
}

impl fmt::Debug for Written {
    /// How long the message is and its envelope, and not what it says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Written")
            .field("bytes", &self.text.len())
            .field("envelope", &self.envelope)
            .finish()
    }
}

/// A body part's fields and its body in the quoted-printable encoding.
fn part(media: &str, body: &str) -> String {
    format!(
        "Content-Type: {media}; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n{}",
        quoted_printable(body)
    )
}

/// `at` as RFC 5322 §3.3 writes a date, in UTC as `+0000`, such as
/// `Fri, 21 Nov 1997 15:55:06 +0000`.
#[must_use]
pub fn date(at: Timestamp) -> String {
    at.strftime("%a, %d %b %Y %H:%M:%S +0000").to_string()
}

/// `text` as one line: every run of whitespace one space, every other
/// control character removed, no space at either end.
#[must_use]
pub fn one_line(text: &str) -> String {
    text.split_whitespace()
        .map(|word| word.chars().filter(|c| !c.is_control()).collect::<String>())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests;
