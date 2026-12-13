//! Mailgun, Microsoft Graph, Gmail and Amazon SES, which take the message whole,
//! as [`Message::written`] writes it, so that what is delivered is the
//! message the caller wrote, with its own date, id and structure.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_http::{Request, encode_segment};
use lunarlight_json::New;

use super::json::{counted, named_tags, once, shown};
use super::{
    Api, Error, Extras, Kind, MOST_MAILGUN_OPTIONS, MOST_MAILGUN_TAG, MOST_MAILGUN_TAGS,
    MOST_SES_RECIPIENTS, Provider,
};
use crate::message::{Message, Written};

/// The delimiter of the form a message is sent to Mailgun in, and of the
/// upload it is sent to Gmail in with a thread.
///
/// Every part of the form starts a line, and no line may be read as the
/// delimiter. It holds `=_`, which no quoted-printable body and no base64
/// holds, and no boundary of a message's own starts with this one. It
/// holds `:`, which no address holds: an [`Address`](crate::Address)'s
/// local part is a dot-atom of RFC 5322's `atext`, never the quoted form,
/// so no recipient's line starts with `--` and this either. A tag or a
/// metadata value may hold anything printable, so one that starts with
/// `--` or holds this is refused, and so is a thread that holds it; and so
/// is a message that holds it, which a field of the caller's own, its name
/// or its value, may: a field named `--=_form` with nothing in it is a
/// line that is the delimiter.
pub const FORM_BOUNDARY: &str = "=_form:";
/// `message` written within `api`'s bound, refused where it would be
/// larger: the only way [`Message::written`] fails once the inline parts
/// are known to be shown.
fn whole(api: &Api, message: &Message) -> Result<Written, Error> {
    shown(api.provider, message)?;
    message.written(api.most).map_err(|refused| {
        let (bytes, most) = refused.sizes().unwrap_or((0, api.most));
        Error::new(Kind::TooLarge, api.provider).sized(bytes, most)
    })
}

/// The request sending `message` through Mailgun's
/// `POST /v3/{domain}/messages.mime`, as a form: each address of its
/// envelope, its blind copies among them, as a `to`, each tag as an
/// `o:tag`, each metadata entry as a `v:` variable, tracking and TLS as
/// asked, and the message whole as the file `message`.
pub(super) fn mailgun(api: &Api, message: &Message, extras: &Extras) -> Result<Request, Error> {
    let mut options: Vec<(String, String)> = Vec::new();
    for tag in &extras.tags {
        options.push(("o:tag".to_owned(), tag.clone()));
    }
    for (key, value) in &extras.metadata {
        options.push((format!("v:{key}"), value.clone()));
    }
    if let Some(on) = api.tracking {
        let said = if on { "yes" } else { "no" };
        options.push(("o:tracking-clicks".to_owned(), said.to_owned()));
        options.push(("o:tracking-opens".to_owned(), said.to_owned()));
    }
    if api.require_tls {
        options.push(("o:require-tls".to_owned(), "yes".to_owned()));
    }
    mailgun_labels(extras, &options)?;
    let written = whole(api, message)?;
    if written.text().contains(FORM_BOUNDARY) {
        return Err(Error::new(Kind::HoldsBoundary, Provider::Mailgun));
    }
    let addresses = written.envelope().to().iter().map(ToString::to_string);
    let fields: String = addresses
        .map(|address| ("to".to_owned(), address))
        .chain(options)
        .map(|(name, value)| {
            let disposition = "\r\nContent-Disposition: form-data; name=\"";
            [
                "--",
                FORM_BOUNDARY,
                disposition,
                &name,
                "\"\r\n\r\n",
                &value,
                "\r\n",
            ]
            .concat()
        })
        .collect();
    let form = format!(
        "{fields}--{FORM_BOUNDARY}\r\nContent-Disposition: form-data; name=\"message\"; \
         filename=\"message.mime\"\r\nContent-Type: message/rfc822\r\n\r\n{}\r\n--{FORM_BOUNDARY}--\r\n",
        written.text()
    );
    let path = format!("/v3/{}/messages.mime", api.domain);
    let kind = format!("multipart/form-data; boundary=\"{FORM_BOUNDARY}\"");
    Ok(api.post(&path, &kind).body(form))
}

/// Whether the extras are tags and variables Mailgun takes, sent as
/// `options`: three tags at most, each of printable ASCII and at most 128
/// characters, no tag twice in any case, since Mailgun reads a tag in any
/// case as one; each variable's name of ASCII letters, digits, `_` and
/// `-`, which a form's field is named by unquoted, and its value with no
/// control character, no name twice; no tag and no value that the form
/// would read as its boundary ([`bounding`]); and the options within the
/// bytes Mailgun takes.
fn mailgun_labels(extras: &Extras, options: &[(String, String)]) -> Result<(), Error> {
    let tags = extras.tags.len() <= MOST_MAILGUN_TAGS
        && extras.tags.iter().enumerate().all(|(at, tag)| {
            (1..=MOST_MAILGUN_TAG).contains(&tag.len())
                && tag.bytes().all(|byte| matches!(byte, b' '..=b'~'))
                && !bounding(tag)
                && !extras
                    .tags
                    .iter()
                    .skip(at.saturating_add(1))
                    .any(|other| other.eq_ignore_ascii_case(tag))
        });
    let variables = extras.metadata.iter().all(|(key, value)| {
        !key.is_empty()
            && key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
            && !value.chars().any(char::is_control)
            && !bounding(value)
    });
    let bytes = options
        .iter()
        .map(|(name, value)| name.len().saturating_add(value.len()))
        .fold(0, usize::saturating_add);
    if !(tags && variables && once(extras, false) && bytes <= MOST_MAILGUN_OPTIONS) {
        return Err(Error::new(Kind::BadTag, Provider::Mailgun));
    }
    Ok(())
}

/// Whether `value`, written at the start of a line of the form, could be
/// read as the form's boundary, which a line that starts with `--` and the
/// boundary is: where it starts with `--` at all, or holds the boundary
/// anywhere, since a reader that is lax about where a boundary may stand
/// would find it there too.
fn bounding(value: &str) -> bool {
    value.starts_with("--") || value.contains(FORM_BOUNDARY)
}

/// The request sending `message` through Microsoft Graph's `sendMail`, of
/// its user or of `/me`: the message whole in base64, sent as
/// `text/plain`, as Graph's page says a message in MIME is sent.
///
/// Graph reads the recipients from the message alone, so a message with
/// blind copies is sent only where it writes them in its `Bcc` field,
/// which Exchange takes out before it delivers.
pub(super) fn graph(api: &Api, message: &Message) -> Result<Request, Error> {
    let written = blind(api, message)?;
    let path = match &api.user {
        Some(user) => format!("/v1.0/users/{}/sendMail", encode_segment(user)),
        None => "/v1.0/me/sendMail".to_owned(),
    };
    Ok(api
        .post(&path, "text/plain")
        .body(STANDARD.encode(written.text())))
}

/// The request sending `message` through Gmail's `users.messages.send`, of
/// its user or of `me`: the message whole, sent as `message/rfc822`, the
/// media type the upload takes, with no base64
/// (<https://developers.google.com/workspace/gmail/api/guides/uploads>).
///
/// Without a thread it is a simple upload, the message alone. With one it
/// is a multipart upload: a `multipart/related` body of the message's
/// metadata, `{"threadId": …}` as JSON, and then the message, each part
/// started by [`FORM_BOUNDARY`], as the same page's "Multipart upload"
/// writes it.
///
/// Gmail sends to the recipients the message's `To`, `Cc` and `Bcc`
/// fields name, so a message with blind copies is sent only where it
/// writes them in its `Bcc` field.
pub(super) fn gmail(api: &Api, message: &Message, extras: &Extras) -> Result<Request, Error> {
    let provider = Provider::Gmail;
    let thread = extras.thread.as_deref();
    if thread.is_some_and(|thread| !named_thread(thread)) {
        return Err(Error::new(Kind::BadThread, provider));
    }
    let written = blind(api, message)?;
    let user = api.user.as_deref().map_or("me".into(), encode_segment);
    let path = format!("/upload/gmail/v1/users/{user}/messages/send");
    let Some(thread) = thread else {
        return Ok(api
            .post(&format!("{path}?uploadType=media"), "message/rfc822")
            .body(written.into_parts().0));
    };
    if written.text().contains(FORM_BOUNDARY) {
        return Err(Error::new(Kind::HoldsBoundary, provider));
    }
    let metadata = New::Object(vec![("threadId", New::String(thread))]).compact();
    let upload = format!(
        "--{FORM_BOUNDARY}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n\
         --{FORM_BOUNDARY}\r\nContent-Type: message/rfc822\r\n\r\n{}\r\n--{FORM_BOUNDARY}--\r\n",
        written.text()
    );
    let kind = format!("multipart/related; boundary=\"{FORM_BOUNDARY}\"");
    Ok(api
        .post(&format!("{path}?uploadType=multipart"), &kind)
        .body(upload))
}

/// Whether `thread` is an id Gmail could have given, kept as a
/// [`Sent::thread`](super::Sent::thread) is: at most
/// [`MOST_ID`](super::MOST_ID) bytes of printable ASCII, none of them a
/// space; and one that does not hold [`FORM_BOUNDARY`], which a reader
/// lax about where a boundary stands would find in its part.
fn named_thread(thread: &str) -> bool {
    super::kept_id(thread) && !thread.contains(FORM_BOUNDARY)
}

/// `message` written whole for a provider that reads its recipients from
/// its fields alone, where its blind copies are among them: where it has
/// any, its `Bcc` field writes them.
fn blind(api: &Api, message: &Message) -> Result<Written, Error> {
    if !message.recipients.bcc().is_empty() && !message.blind {
        return Err(Error::new(Kind::BlindUnwritten, api.provider));
    }
    whole(api, message)
}

/// The request sending `message` through Amazon SES's `SendEmail`,
/// unsigned: the message whole in base64 as `Content.Raw.Data`, its sender's
/// address as `FromEmailAddress`, each recipient in the list it stands in,
/// its blind copies outside the message, the configuration set, the
/// metadata as `EmailTags`, and tracking as asked.
pub(super) fn ses(api: &Api, message: &Message, extras: &Extras) -> Result<Request, Error> {
    let provider = Provider::Ses;
    counted(
        provider,
        message.recipients.positioned().count(),
        MOST_SES_RECIPIENTS,
    )?;
    named_tags(provider, extras)?;
    let written = whole(api, message)?;
    let data = STANDARD.encode(written.text());
    let from = message.from.address().to_string();
    let lists = [
        ("ToAddresses", message.recipients.to()),
        ("CcAddresses", message.recipients.cc()),
        ("BccAddresses", message.recipients.bcc()),
    ]
    .map(|(name, mailboxes)| {
        let addresses: Vec<String> = mailboxes
            .iter()
            .map(|mailbox| mailbox.address().to_string())
            .collect();
        (name, addresses)
    });
    let destination = lists
        .iter()
        .filter(|(_, addresses)| !addresses.is_empty())
        .map(|(name, addresses)| {
            let listed = addresses.iter().map(|address| New::String(address));
            (*name, New::Array(listed.collect()))
        });
    let mut members = vec![
        ("FromEmailAddress", New::String(&from)),
        ("Destination", New::Object(destination.collect())),
        (
            "Content",
            New::Object(vec![(
                "Raw",
                New::Object(vec![("Data", New::String(&data))]),
            )]),
        ),
    ];
    if let Some(set) = &api.configuration_set {
        members.push(("ConfigurationSetName", New::String(set)));
    }
    if !extras.metadata.is_empty() {
        let tags = extras.metadata.iter().map(|(name, value)| {
            New::Object(vec![
                ("Name", New::String(name)),
                ("Value", New::String(value)),
            ])
        });
        members.push(("EmailTags", New::Array(tags.collect())));
    }
    if let Some(on) = api.tracking {
        let said = if on { "ENABLED" } else { "DISABLED" };
        let tracking = New::Object(vec![
            ("ClickTrackingEnabled", New::String(said)),
            ("OpenTrackingEnabled", New::String(said)),
        ]);
        members.push((
            "ConfigurationOverrides",
            New::Object(vec![("Tracking", tracking)]),
        ));
    }
    Ok(api
        .post("/v2/email/outbound-emails", lunarlight_http::media::JSON)
        .body(New::Object(members).compact()))
}
