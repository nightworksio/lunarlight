//! Postmark and Resend, which take a message's parts as JSON and write the
//! message themselves.
//!
//! The message they write is theirs: its `Date`, its `Message-ID` and its
//! MIME structure are the provider's, so the parts sent are whom it is from
//! and to, its subject, its bodies, its attachments, and the fields of the
//! caller's own with its threading fields among them.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_http::Request;
use lunarlight_json::New;

use super::{
    Api, Error, Extras, Kind, MOST_NAMED_TAG, MOST_POSTMARK_KEY, MOST_POSTMARK_METADATA,
    MOST_POSTMARK_RECIPIENTS, MOST_POSTMARK_TAG, MOST_POSTMARK_TAGS, MOST_POSTMARK_VALUE,
    MOST_RESEND_TO, Provider,
};
use crate::address::Mailbox;
use crate::attachment::Attachment;
use crate::message::Message;

/// The request sending `message` through Postmark's `POST /email`
/// (<https://postmarkapp.com/developer/api/email-api>): its addresses
/// comma-separated, a `Tag`, `Metadata`, the `MessageStream`, tracking as
/// asked, and each attachment with an inline part's `ContentID` written
/// `cid:` and its id, as Postmark's example writes it.
pub(super) fn postmark(api: &Api, message: &Message, extras: &Extras) -> Result<Request, Error> {
    let provider = Provider::Postmark;
    counted(
        provider,
        message.recipients.positioned().count(),
        MOST_POSTMARK_RECIPIENTS,
    )?;
    shown(provider, message)?;
    postmark_labels(extras)?;
    let listed =
        |mailboxes: &[Mailbox]| mailboxes.iter().map(written).collect::<Vec<_>>().join(", ");
    let from = written(&message.from);
    let (to, cc, bcc) = (
        listed(message.recipients.to()),
        listed(message.recipients.cc()),
        listed(message.recipients.bcc()),
    );
    let reply_to = message.reply_to.as_ref().map(written);
    let headers = fields(message);
    let body = |content: &dyn Fn(&Attachment) -> String| {
        let encoded: Vec<String> = message.attachments.iter().map(content).collect();
        let cids: Vec<Option<String>> = message
            .attachments
            .iter()
            .map(|part| part.content_id().map(|id| format!("cid:{id}")))
            .collect();
        let mut members = vec![("From", New::String(&from)), ("To", New::String(&to))];
        if !cc.is_empty() {
            members.push(("Cc", New::String(&cc)));
        }
        if !bcc.is_empty() {
            members.push(("Bcc", New::String(&bcc)));
        }
        members.push(("Subject", New::String(&message.subject)));
        if let Some(tag) = extras.tags.first() {
            members.push(("Tag", New::String(tag)));
        }
        if let Some(html) = &message.html {
            members.push(("HtmlBody", New::String(html)));
        }
        // Postmark takes either body alone; an empty text beside HTML is
        // no body of its own.
        if !(message.text.is_empty() && message.html.is_some()) {
            members.push(("TextBody", New::String(&message.text)));
        }
        if let Some(reply_to) = &reply_to {
            members.push(("ReplyTo", New::String(reply_to)));
        }
        if !headers.is_empty() {
            members.push(("Headers", postmark_headers(&headers)));
        }
        if let Some(on) = api.tracking {
            let links = if on { "HtmlAndText" } else { "None" };
            members.push(("TrackOpens", New::Bool(on)));
            members.push(("TrackLinks", New::String(links)));
        }
        if !message.attachments.is_empty() {
            let parts = postmark_attachments(&message.attachments, &encoded, &cids);
            members.push(("Attachments", parts));
        }
        if !extras.metadata.is_empty() {
            let entries = extras
                .metadata
                .iter()
                .map(|(key, value)| (key.as_str(), New::String(value)));
            members.push(("Metadata", New::Object(entries.collect())));
        }
        if let Some(stream) = &api.stream {
            members.push(("MessageStream", New::String(stream)));
        }
        New::Object(members).compact()
    };
    let body = within(api, message, body)?;
    Ok(api.post("/email", lunarlight_http::media::JSON).body(body))
}

/// Postmark's `Headers`: each field as an object of its `Name` and its
/// `Value`.
fn postmark_headers(headers: &[(String, String)]) -> New<'_> {
    let pairs = headers.iter().map(|(name, value)| {
        New::Object(vec![
            ("Name", New::String(name)),
            ("Value", New::String(value)),
        ])
    });
    New::Array(pairs.collect())
}

/// Postmark's `Attachments`: each part's name, its content as `encoded`
/// writes it, its media type, and an inline part's `ContentID` as `cids`
/// writes it.
fn postmark_attachments<'a>(
    attachments: &'a [Attachment],
    encoded: &'a [String],
    cids: &'a [Option<String>],
) -> New<'a> {
    let parts = attachments
        .iter()
        .zip(encoded)
        .zip(cids)
        .map(|((part, content), cid)| {
            let mut fields = vec![
                ("Name", New::String(part.filename())),
                ("Content", New::String(content)),
                ("ContentType", New::String(part.media_type())),
            ];
            if let Some(cid) = cid {
                fields.push(("ContentID", New::String(cid)));
            }
            New::Object(fields)
        });
    New::Array(parts.collect())
}

/// The request sending `message` through Resend's `POST /emails`
/// (<https://resend.com/docs/api-reference/emails/send-email>): its
/// addresses in lists, its metadata as `tags` of a name and a value, an
/// inline part's `content_id` as its id alone, as Resend's page on inline
/// images writes it
/// (<https://resend.com/docs/dashboard/emails/embed-inline-images>), and
/// the `Idempotency-Key` where the extras name one, which makes the
/// request one that may be sent again.
pub(super) fn resend(api: &Api, message: &Message, extras: &Extras) -> Result<Request, Error> {
    let provider = Provider::Resend;
    counted(provider, message.recipients.to().len(), MOST_RESEND_TO)?;
    shown(provider, message)?;
    named_tags(provider, extras)?;
    let listed = |mailboxes: &[Mailbox]| mailboxes.iter().map(written).collect::<Vec<_>>();
    let from = written(&message.from);
    let (to, cc, bcc) = (
        listed(message.recipients.to()),
        listed(message.recipients.cc()),
        listed(message.recipients.bcc()),
    );
    let reply_to = message.reply_to.as_ref().map(written);
    let headers = fields(message);
    let body = |content: &dyn Fn(&Attachment) -> String| {
        let encoded: Vec<String> = message.attachments.iter().map(content).collect();
        let mut members = vec![
            ("from", New::String(&from)),
            ("to", New::strings(&to)),
            ("subject", New::String(&message.subject)),
        ];
        if !bcc.is_empty() {
            members.push(("bcc", New::strings(&bcc)));
        }
        if !cc.is_empty() {
            members.push(("cc", New::strings(&cc)));
        }
        if let Some(reply_to) = &reply_to {
            members.push(("reply_to", New::String(reply_to)));
        }
        if let Some(html) = &message.html {
            members.push(("html", New::String(html)));
        }
        // Sent even where it is empty: Resend writes a text of its own from
        // the HTML where none is sent, which is not the message written.
        members.push(("text", New::String(&message.text)));
        if !headers.is_empty() {
            let pairs = headers
                .iter()
                .map(|(name, value)| (name.as_str(), New::String(value)));
            members.push(("headers", New::Object(pairs.collect())));
        }
        if !message.attachments.is_empty() {
            let parts = message
                .attachments
                .iter()
                .zip(&encoded)
                .map(|(part, content)| {
                    let mut fields = vec![
                        ("filename", New::String(part.filename())),
                        ("content", New::String(content)),
                        ("content_type", New::String(part.media_type())),
                    ];
                    if let Some(id) = part.content_id() {
                        fields.push(("content_id", New::String(id)));
                    }
                    New::Object(fields)
                });
            members.push(("attachments", New::Array(parts.collect())));
        }
        if !extras.metadata.is_empty() {
            let tags = extras.metadata.iter().map(|(name, value)| {
                New::Object(vec![
                    ("name", New::String(name)),
                    ("value", New::String(value)),
                ])
            });
            members.push(("tags", New::Array(tags.collect())));
        }
        New::Object(members).compact()
    };
    let body = within(api, message, body)?;
    let request = api.post("/emails", lunarlight_http::media::JSON).body(body);
    Ok(match &extras.key {
        Some(key) => request.idempotent(key),
        None => request,
    })
}

/// The body `write` writes, where it is at most the bytes `api` allows.
///
/// It is written first with every attachment's content empty, and the
/// length of each in base64 added to it, which is what the content adds,
/// since base64 holds nothing JSON escapes: a message over its bound is
/// refused before its attachments are encoded.
fn within(
    api: &Api,
    message: &Message,
    write: impl Fn(&dyn Fn(&Attachment) -> String) -> String,
) -> Result<String, Error> {
    let bare = write(&|_| String::new());
    let length = message
        .attachments
        .iter()
        .map(|part| part.content().len().div_ceil(3).saturating_mul(4))
        .fold(bare.len(), usize::saturating_add);
    if length > api.most {
        return Err(Error::new(Kind::TooLarge, api.provider).sized(length, api.most));
    }
    Ok(write(&|part| STANDARD.encode(part.content())))
}

/// `mailbox` as a provider takes it in a list of addresses: its name,
/// where it has one, as an RFC 5322 quoted-string, so that a comma in it
/// separates nothing. The string needs no escape and cannot be closed early:
/// [`Mailbox::new`] refuses a name that holds a quote, a backslash, `<`,
/// `>`, a control character or a line separator, so no name adds a
/// recipient or changes the address it stands before.
pub(super) fn written(mailbox: &Mailbox) -> String {
    match mailbox.name() {
        Some(name) => format!("\"{name}\" <{}>", mailbox.address()),
        None => mailbox.address().to_string(),
    }
}

/// The fields of the caller's own `message` carries, after its threading
/// fields where it replies: the provider writes the message, so these are
/// handed over as its headers.
fn fields(message: &Message) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    if let Some(parent) = &message.in_reply_to {
        let references: Vec<String> = message
            .references
            .iter()
            .chain([parent])
            .map(ToString::to_string)
            .collect();
        fields.push(("In-Reply-To".to_owned(), parent.to_string()));
        fields.push(("References".to_owned(), references.join(" ")));
    }
    fields.extend(message.fields.iter().cloned());
    fields
}

/// Whether `count` recipients are at most the `most` that `provider` takes.
pub(super) fn counted(provider: Provider, count: usize, most: usize) -> Result<(), Error> {
    if count > most {
        return Err(Error::new(Kind::TooManyRecipients, provider).sized(count, most));
    }
    Ok(())
}

/// Whether `message` shows each inline part it carries: it has HTML.
pub(super) fn shown(provider: Provider, message: &Message) -> Result<(), Error> {
    let inline = message
        .attachments
        .iter()
        .any(|part| part.content_id().is_some());
    if inline && message.html.is_none() {
        return Err(Error::new(Kind::InlineWithoutHtml, provider));
    }
    Ok(())
}

/// Whether `text` is one Postmark takes as a tag, a key or a value: no
/// control character, and at most `most` characters, at least one where it
/// must not be `empty`.
fn plain(text: &str, most: usize, empty: bool) -> bool {
    let characters = text.chars().count();
    (empty || characters > 0) && characters <= most && !text.chars().any(char::is_control)
}

/// Whether the extras are tags and metadata Postmark takes: one tag at
/// most, and at most ten entries of metadata, no key given twice in any
/// case, each within its length.
fn postmark_labels(extras: &Extras) -> Result<(), Error> {
    let tags = extras.tags.len() <= MOST_POSTMARK_TAGS
        && extras
            .tags
            .iter()
            .all(|tag| plain(tag, MOST_POSTMARK_TAG, false));
    let metadata = extras.metadata.len() <= MOST_POSTMARK_METADATA
        && extras.metadata.iter().all(|(key, value)| {
            plain(key, MOST_POSTMARK_KEY, false) && plain(value, MOST_POSTMARK_VALUE, true)
        });
    if !(tags && metadata && once(extras, true)) {
        return Err(Error::new(Kind::BadTag, Provider::Postmark));
    }
    Ok(())
}

/// Whether no key of the extras' metadata is given twice, in any case of
/// ASCII where `any_case`.
pub(super) fn once(extras: &Extras, any_case: bool) -> bool {
    let same = |one: &str, other: &str| {
        if any_case {
            one.eq_ignore_ascii_case(other)
        } else {
            one == other
        }
    };
    extras.metadata.iter().enumerate().all(|(at, (key, _))| {
        !extras
            .metadata
            .iter()
            .skip(at.saturating_add(1))
            .any(|(other, _)| same(key, other))
    })
}

/// Whether the extras' metadata is what `provider`, Resend or Amazon SES,
/// takes as tags of a name and a value: each of ASCII letters, digits, `_`
/// and `-`, of at most [`MOST_NAMED_TAG`] characters, a name of one at
/// least, and no name given twice.
pub(super) fn named_tags(provider: Provider, extras: &Extras) -> Result<(), Error> {
    let worded = |text: &str| {
        text.len() <= MOST_NAMED_TAG
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    };
    let taken = extras
        .metadata
        .iter()
        .all(|(name, value)| !name.is_empty() && worded(name) && worded(value));
    if !(taken && once(extras, false)) {
        return Err(Error::new(Kind::BadTag, provider));
    }
    Ok(())
}
