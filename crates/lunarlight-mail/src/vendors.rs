//! A message handed to a mail provider's HTTP API, and the provider's
//! answer read.
//!
//! A Worker cannot open the connection SMTP needs, and many hosts block its
//! ports, so mail goes out through a provider's API as often as through a
//! server. Each provider takes the message its own way: Postmark and Resend
//! take its parts as JSON and write the message themselves, Mailgun takes
//! the message whole as a file of a form, Microsoft Graph takes it whole in
//! base64, Gmail takes it whole as an upload, and Amazon SES takes it whole
//! inside a JSON request that the caller signs. Each caps its recipients and its size its own way, names
//! its refusals its own way, and answers with an id of its own or none.
//! That is written here once, from each provider's own documentation, which
//! each item cites, so the message a caller writes once with
//! [`Message`] is sent through any of them.
//!
//! - [`Api`], a [`Provider`]'s API at its base, with the credential its
//!   requests carry, each a [`Secret`] that no `Debug` shows, and what the
//!   caller sets for every message: a sending stream, a configuration set,
//!   TLS required, tracking, and the most bytes a message may be.
//! - [`Api::request`] writes the request for one message, with the
//!   [`Extras`] a provider takes beside it: tags, metadata and an
//!   idempotency key. What the provider cannot carry is refused, named by
//!   its [`Kind`], before anything is sent: an address beyond ASCII where
//!   the provider does not say it takes one, more recipients or bytes than
//!   it takes, blind copies that a provider reading the message's fields
//!   alone would never see, a tag it does not take.
//! - [`Api::read`] reads the answer into [`Sent`], with the provider's id
//!   for the message where it gives one, or into an [`Error`] whose kind
//!   tells a rejected recipient, a rate limit with the wait asked for, a
//!   message too large, a credential refused, a provider that is down and
//!   any other refusal apart, with the provider's own code for it and an
//!   excerpt of what it said, every credential withheld.
//! - [`Api::message_id_request`] asks Resend, which writes each message's
//!   `Message-ID` field itself, for the one it wrote into a message it
//!   sent, and [`Api::read_message_id`] reads it from the answer as a
//!   [`MessageId`](crate::MessageId), so the next message replies to it.
//! - [`InTurn`] sends a message through a list of APIs in turn, the next
//!   asked where one refuses it for a reason another may not share, each
//!   step handing out the request to send and taking what came of it.
//!
//! Nothing here sends a request, reads a clock or holds an AWS key: an
//! Amazon SES request is signed by its caller, with `lunarlight_aws`'s
//! `Signer` for the service [`SES_SERVICE`] in the region of the base, and
//! a Microsoft Graph or a Gmail token is the caller's, asked for as
//! `lunarlight_oauth` asks for one.

mod answer;
pub(crate) mod error;
mod json;
mod raw;
mod turn;

use lunarlight_http::{
    Authorization, Base, Credential, IdempotencyKey, Method, Plain, Request, encode_segment,
    is_segment_value,
};
use lunarlight_idna::host::is_host_name;
use lunarlight_secret::{Secret, SecretText};

pub use error::{Error, Kind};
pub use raw::FORM_BOUNDARY;
pub use turn::{InTurn, Next, Outcome, Waiting};

use crate::message::Message;

/// Postmark's API (<https://postmarkapp.com/developer/api/overview>,
/// "Endpoint URL").
pub const POSTMARK_API: &str = "https://api.postmarkapp.com";
/// Resend's API (<https://resend.com/docs/api-reference/introduction>,
/// "Base URL").
pub const RESEND_API: &str = "https://api.resend.com";
/// Mailgun's API for a domain made in its US region
/// (<https://documentation.mailgun.com/docs/mailgun/api-reference/api-overview>,
/// "Base URL").
pub const MAILGUN_API: &str = "https://api.mailgun.net";
/// Mailgun's API for a domain made in its EU region (same page).
pub const MAILGUN_EU_API: &str = "https://api.eu.mailgun.net";
/// Mailgun's API for a domain made in its AU region (same page).
pub const MAILGUN_AU_API: &str = "https://api.au.mailgun.net";
/// Microsoft Graph in Microsoft's public cloud
/// (<https://learn.microsoft.com/en-us/graph/deployments>, which names the
/// host of each national cloud).
pub const GRAPH_API: &str = "https://graph.microsoft.com";
/// Gmail's API: the `rootUrl` of Gmail's discovery document
/// (<https://gmail.googleapis.com/$discovery/rest?version=v1>).
pub const GMAIL_API: &str = "https://gmail.googleapis.com";
/// What Amazon SES's endpoint in a region starts with, as
/// `lunarlight_aws::Endpoint::regional(SES_ENDPOINT, region)` writes it,
/// such as `https://email.eu-west-1.amazonaws.com`
/// (<https://docs.aws.amazon.com/general/latest/gr/ses.html>).
pub const SES_ENDPOINT: &str = "email";
/// The service an Amazon SES request is signed for with AWS Signature
/// Version 4 (<https://docs.aws.amazon.com/ses/latest/dg/smtp-credentials.html>
/// names it the `service` its keys are derived under).
pub const SES_SERVICE: &str = "ses";

/// The most bytes of a request Postmark's Email API takes: 10 MB, read as
/// 10,000,000 bytes, the smaller reading
/// (<https://postmarkapp.com/developer/api/overview>, the `413` answer).
pub const MOST_POSTMARK_BYTES: usize = 10_000_000;
/// The most recipients of one message Postmark takes, `To`, `Cc` and `Bcc`
/// together (<https://postmarkapp.com/developer/api/email-api>).
pub const MOST_POSTMARK_RECIPIENTS: usize = 50;
/// The most bytes of a request Resend takes: 40 MB, read as 40,000,000
/// bytes, which its page states of an email's attachments once in base64
/// (<https://resend.com/docs/api-reference/emails/send-email>); the rest of
/// the request is counted with them.
pub const MOST_RESEND_BYTES: usize = 40_000_000;
/// The most addresses of one message's `to` Resend takes (same page).
pub const MOST_RESEND_TO: usize = 50;
/// The most bytes of a message Mailgun takes: 25 MB, read as 25,000,000
/// bytes
/// (<https://documentation.mailgun.com/docs/mailgun/user-manual/sending-messages/send-http>).
pub const MOST_MAILGUN_BYTES: usize = 25_000_000;
/// The most bytes of a message sent through Microsoft Graph in one
/// request: a file under 3 MB is sent in a single request
/// (<https://learn.microsoft.com/en-us/graph/outlook-large-attachments>),
/// read as 3,000,000 bytes, whose base64 is within the 4 MB a request
/// carries.
pub const MOST_GRAPH_BYTES: usize = 3_000_000;
/// The most bytes of a message Gmail takes as an upload, 35 MiB: the
/// `maxSize` of `users.messages.send`'s upload in Gmail's discovery
/// document (<https://gmail.googleapis.com/$discovery/rest?version=v1>).
pub const MOST_GMAIL_BYTES: usize = 36_700_160;
/// The most bytes of a message Amazon SES takes through its API version 2:
/// 40 MB once in base64, read as 40,000,000 bytes, which is 30,000,000
/// bytes of the message (<https://docs.aws.amazon.com/ses/latest/dg/quotas.html>,
/// "Message quotas").
pub const MOST_SES_BYTES: usize = 30_000_000;
/// The most recipients of one message Amazon SES takes, `To`, `Cc` and
/// `Bcc` together (same page).
pub const MOST_SES_RECIPIENTS: usize = 50;
/// The most tags of one message Postmark takes: its `Tag` is one string
/// (<https://postmarkapp.com/developer/api/email-api>).
pub const MOST_POSTMARK_TAGS: usize = 1;
/// The most characters of Postmark's `Tag` (same page).
pub const MOST_POSTMARK_TAG: usize = 1000;
/// The most metadata entries of one message Postmark takes
/// (<https://postmarkapp.com/support/article/1125-custom-metadata-faq>).
pub const MOST_POSTMARK_METADATA: usize = 10;
/// The most characters of the key of a Postmark metadata entry (same page).
pub const MOST_POSTMARK_KEY: usize = 20;
/// The most characters of the value of a Postmark metadata entry (same
/// page).
pub const MOST_POSTMARK_VALUE: usize = 80;
/// The most characters of the name and of the value of a Resend tag
/// (<https://resend.com/docs/api-reference/emails/send-email>), and of an
/// Amazon SES message tag
/// (<https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_MessageTag.html>),
/// which is how each takes metadata.
pub const MOST_NAMED_TAG: usize = 256;
/// The most tags of one message Mailgun takes
/// (<https://documentation.mailgun.com/docs/mailgun/user-manual/tracking-messages/track-tagging>).
pub const MOST_MAILGUN_TAGS: usize = 3;
/// The most bytes of a Mailgun tag, which is ASCII (same page).
pub const MOST_MAILGUN_TAG: usize = 128;
/// The most bytes of the options a Mailgun request sends, `o:` and `v:`
/// among them, each counted by its name and its value
/// (<https://documentation.mailgun.com/docs/mailgun/api-reference/send/mailgun/messages/post-v3--domain-name--messages-mime>).
pub const MOST_MAILGUN_OPTIONS: usize = 16 * 1024;
/// The most bytes of an answer that are read: a provider's answer is an id
/// or a refusal, a few hundred bytes, and a longer one is read as one with
/// nothing in it.
pub const MOST_ANSWER_BYTES: usize = 64 * 1024;
/// The most bytes of a provider's id for a message that is kept: an id
/// longer than this, or with a byte that is not printable ASCII, is
/// dropped, and the message is still sent.
pub const MOST_ID: usize = 256;
/// The most bytes of a provider's code for a refusal that is kept.
pub const MOST_CODE: usize = 64;

/// A mail provider whose HTTP API a message is sent through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Provider {
    /// Postmark, which takes the message's parts as JSON.
    Postmark,
    /// Resend, which takes the message's parts as JSON.
    Resend,
    /// Mailgun, which takes the message whole as a file of a form.
    Mailgun,
    /// Microsoft Graph's `sendMail`, which takes the message whole in
    /// base64.
    Graph,
    /// Gmail's `users.messages.send`, which takes the message whole as an
    /// upload.
    Gmail,
    /// Amazon SES's API version 2, which takes the message whole in a JSON
    /// request the caller signs.
    Ses,
}

impl Provider {
    /// The provider's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Postmark => "postmark",
            Self::Resend => "resend",
            Self::Mailgun => "mailgun",
            Self::Graph => "graph",
            Self::Gmail => "gmail",
            Self::Ses => "ses",
        }
    }

    /// Whether the provider takes an address beyond ASCII: Mailgun says it
    /// does (<https://documentation.mailgun.com/docs/mailgun/user-manual/sending-messages/send-http>,
    /// RFC 6531 among the syntaxes it checks), Amazon SES says it does not
    /// (<https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_Destination.html>),
    /// and the references of Postmark, Resend and Graph say nothing of one,
    /// so none is sent through them.
    ///
    /// Gmail is among those that say nothing. Its mail takes such addresses
    /// (<https://blog.google/products/gmail/a-first-step-toward-more-global-email/>)
    /// and its SMTP server offers SMTPUTF8, but the API is a door of its
    /// own, reading the message itself before it sends it, and its guide asks
    /// for a message "compliant with RFC 2822"
    /// (<https://developers.google.com/workspace/gmail/api/guides/sending>),
    /// whose addresses are ASCII, with no word of RFC 6532 there, in the
    /// upload guide or in the reference of `messages.send`. Nothing Google
    /// publishes says the API sends one, so it is refused here, where the
    /// caller hears why, rather than sent to an answer nobody has pinned.
    const fn takes_utf8(self) -> bool {
        matches!(self, Self::Mailgun)
    }
}

/// The provider as its own documentation names it.
impl std::fmt::Display for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Postmark => "Postmark",
            Self::Resend => "Resend",
            Self::Mailgun => "Mailgun",
            Self::Graph => "Microsoft Graph",
            Self::Gmail => "Gmail",
            Self::Ses => "Amazon SES",
        })
    }
}

/// What a request carries beside the message, where its provider takes it:
/// tags, metadata, an idempotency key, and the thread it goes into.
///
/// Each provider takes them its own way, and a request that asks one for
/// what it does not take is refused rather than sent without it:
///
/// | | tags | metadata | idempotency key | thread |
/// |---|---|---|---|---|
/// | Postmark | one, `Tag` | `Metadata`, 10 at most | no | no |
/// | Resend | no | `tags`, name and value | `Idempotency-Key` | no |
/// | Mailgun | `o:tag`, 3 at most | `v:` variables | no | no |
/// | Microsoft Graph | no | no | no | no |
/// | Gmail | no | no | no | `threadId` |
/// | Amazon SES | no | `EmailTags`, name and value | no | no |
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extras {
    tags: Vec<String>,
    metadata: Vec<(String, String)>,
    key: Option<IdempotencyKey>,
    thread: Option<String>,
}

impl Extras {
    /// Nothing beside the message.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same, with the tag `tag`, a label the provider counts the message
    /// under.
    #[must_use]
    pub fn tag(mut self, tag: &str) -> Self {
        self.tags.push(tag.to_owned());
        self
    }

    /// The same, with `value` under `key`, data the provider keeps with the
    /// message and hands back with its events.
    #[must_use]
    pub fn metadata(mut self, key: &str, value: &str) -> Self {
        self.metadata.push((key.to_owned(), value.to_owned()));
        self
    }

    /// The same, sent once by a provider that receives it twice under `key`.
    #[must_use]
    pub fn idempotent(self, key: &IdempotencyKey) -> Self {
        Self {
            key: Some(key.clone()),
            ..self
        }
    }

    /// The same, sent into the thread of the sender's mailbox that the
    /// provider names `thread`: the [`Sent::thread`] of a message sent
    /// before. Gmail adds it to the thread only where the message also
    /// answers one of the thread's, in its `In-Reply-To` and `References`
    /// fields ([`Message::in_reply_to`]), and has the same subject
    /// (<https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages>,
    /// `threadId`). A thread that is not at most [`MOST_ID`] bytes of
    /// printable ASCII, or that holds [`FORM_BOUNDARY`], is refused.
    #[must_use]
    pub fn thread(self, thread: &str) -> Self {
        Self {
            thread: Some(thread.to_owned()),
            ..self
        }
    }
}

/// A message a provider took: the provider, and its id for the message
/// where it gave one that is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    provider: Provider,
    id: Option<String>,
    thread: Option<String>,
}

impl Sent {
    /// The provider that took it.
    #[must_use]
    pub const fn provider(&self) -> Provider {
        self.provider
    }

    /// The provider's id for the message, at most [`MOST_ID`] bytes of
    /// printable ASCII, where it gave one: Microsoft Graph gives none, and
    /// an id that is not such text is dropped, since the message was taken
    /// all the same.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The thread of the sender's mailbox the provider filed the message
    /// in, kept as [`id`](Self::id) is, where it gave one: Gmail's
    /// `threadId`, which a reply is sent into with [`Extras::thread`]. No
    /// other provider gives one.
    #[must_use]
    pub fn thread(&self) -> Option<&str> {
        self.thread.as_deref()
    }
}

/// Whether `id` is a provider's id that is kept: at most [`MOST_ID`] bytes
/// of printable ASCII, none of them a space, which a log line and a header
/// carry as it is.
fn kept_id(id: &str) -> bool {
    (1..=MOST_ID).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_graphic())
}

/// A provider's API at its base, with the credential its requests carry and
/// what the caller sets for every message it sends.
///
/// Its `Debug` shows no credential: each is a [`Secret`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Api {
    provider: Provider,
    base: String,
    /// The header every request carries the credential in, and its value,
    /// written when the credential is given, so that one it cannot carry is
    /// refused there and never sent without.
    credential: Option<(&'static str, SecretText)>,
    domain: String,
    user: Option<String>,
    agent: Option<String>,
    most: usize,
    stream: Option<String>,
    configuration_set: Option<String>,
    require_tls: bool,
    tracking: Option<bool>,
}

impl Api {
    /// The API of `provider` at `base`, a URL this crate names, with
    /// `credential`, a header and its value, and `most` the bound on a
    /// message.
    fn named(
        provider: Provider,
        base: &str,
        credential: Option<(&'static str, SecretText)>,
        most: usize,
    ) -> Self {
        Self {
            provider,
            base: base.to_owned(),
            credential,
            domain: String::new(),
            user: None,
            agent: None,
            most,
            stream: None,
            configuration_set: None,
            require_tls: false,
            tracking: None,
        }
    }

    /// Postmark's Email API at [`POSTMARK_API`], sending through the server
    /// whose server token is `token`
    /// (<https://postmarkapp.com/developer/api/email-api>).
    ///
    /// # Errors
    ///
    /// [`Kind::BadCredentials`] where `token` is no [`Credential`] a header
    /// carries as it is written.
    pub fn postmark(token: Secret<String>) -> Result<Self, Error> {
        let token = carried(token, Provider::Postmark)?;
        Ok(Self::named(
            Provider::Postmark,
            POSTMARK_API,
            Some(("X-Postmark-Server-Token", token.value())),
            MOST_POSTMARK_BYTES,
        ))
    }

    /// Resend's API at [`RESEND_API`], sending with the API key `key`
    /// (<https://resend.com/docs/api-reference/emails/send-email>). Resend
    /// refuses a request that names no `User-Agent`, so a caller whose
    /// client sends none says who it is with [`identified`](Self::identified).
    ///
    /// # Errors
    ///
    /// [`Kind::BadCredentials`] where `key` is no [`Credential`] a header
    /// carries as it is written.
    pub fn resend(key: Secret<String>) -> Result<Self, Error> {
        let key = carried(key, Provider::Resend)?;
        Ok(Self::named(
            Provider::Resend,
            RESEND_API,
            Some(bearer(&key)),
            MOST_RESEND_BYTES,
        ))
    }

    /// Mailgun's API at [`MAILGUN_API`], sending as `domain` with the API key
    /// `key`
    /// (<https://documentation.mailgun.com/docs/mailgun/api-reference/send/mailgun/messages/post-v3--domain-name--messages-mime>).
    /// A domain made in another region is reached at its base,
    /// [`MAILGUN_EU_API`] or [`MAILGUN_AU_API`], with [`at`](Self::at).
    ///
    /// # Errors
    ///
    /// [`Kind::BadDomain`] where `domain` is not a host name, which is
    /// written into the request's path, and [`Kind::BadCredentials`] where
    /// `key` holds a control character, which HTTP Basic cannot carry.
    pub fn mailgun(domain: &str, key: &Secret<String>) -> Result<Self, Error> {
        if !is_host_name(domain) {
            return Err(Error::new(Kind::BadDomain, Provider::Mailgun));
        }
        // Mailgun's user is `api` and its password the key
        // (<https://documentation.mailgun.com/docs/mailgun/api-reference/authentication>).
        let basic = Authorization::basic_header("api", key)
            .ok_or(Error::new(Kind::BadCredentials, Provider::Mailgun))?;
        Ok(Self {
            domain: domain.to_owned(),
            ..Self::named(
                Provider::Mailgun,
                MAILGUN_API,
                Some(("Authorization", basic)),
                MOST_MAILGUN_BYTES,
            )
        })
    }

    /// Microsoft Graph at [`GRAPH_API`], sending from the mailbox of `user`,
    /// its id or its user principal name, with an app's access token
    /// `token` granted `Mail.Send`
    /// (<https://learn.microsoft.com/en-us/graph/api/user-sendmail>). A
    /// national cloud is reached at its own Graph host with
    /// [`at`](Self::at).
    ///
    /// # Errors
    ///
    /// [`Kind::BadUser`] where `user` is empty, `.` or `..`, which no path
    /// segment names; any other user is written into the path
    /// percent-encoded. [`Kind::BadCredentials`] where `token` is no
    /// [`Credential`] a header carries as it is written.
    pub fn graph(user: &str, token: Secret<String>) -> Result<Self, Error> {
        if !is_segment_value(user) {
            return Err(Error::new(Kind::BadUser, Provider::Graph));
        }
        Ok(Self {
            user: Some(user.to_owned()),
            ..Self::graph_me(token)?
        })
    }

    /// Microsoft Graph at [`GRAPH_API`], sending from the mailbox of the
    /// user who signed in, `/me`, with that user's access token `token`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadCredentials`] where `token` is no [`Credential`] a header
    /// carries as it is written.
    pub fn graph_me(token: Secret<String>) -> Result<Self, Error> {
        let token = carried(token, Provider::Graph)?;
        Ok(Self::named(
            Provider::Graph,
            GRAPH_API,
            Some(bearer(&token)),
            MOST_GRAPH_BYTES,
        ))
    }

    /// Gmail at [`GMAIL_API`], sending from the mailbox of `user`, its
    /// address, with an access token `token` for that user granted one of
    /// the scopes `users.messages.send` takes, such as
    /// `https://www.googleapis.com/auth/gmail.send`
    /// (<https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages/send>).
    /// A service account acting for the user by domain-wide delegation
    /// asks for that user's token with an assertion, which
    /// `lunarlight_oauth` writes.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUser`] where `user` is empty, `.` or `..`, which no path
    /// segment names; any other user is written into the path
    /// percent-encoded. [`Kind::BadCredentials`] where `token` is no
    /// [`Credential`] a header carries as it is written.
    pub fn gmail(user: &str, token: Secret<String>) -> Result<Self, Error> {
        if !is_segment_value(user) {
            return Err(Error::new(Kind::BadUser, Provider::Gmail));
        }
        Ok(Self {
            user: Some(user.to_owned()),
            ..Self::gmail_me(token)?
        })
    }

    /// Gmail at [`GMAIL_API`], sending from the mailbox of the user the
    /// access token `token` is for, which Gmail names `me`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadCredentials`] where `token` is no [`Credential`] a header
    /// carries as it is written.
    pub fn gmail_me(token: Secret<String>) -> Result<Self, Error> {
        let token = carried(token, Provider::Gmail)?;
        Ok(Self::named(
            Provider::Gmail,
            GMAIL_API,
            Some(bearer(&token)),
            MOST_GMAIL_BYTES,
        ))
    }

    /// Amazon SES's API version 2 at `base`, the endpoint of a region, such
    /// as `https://email.eu-west-1.amazonaws.com`, which
    /// `lunarlight_aws::Endpoint::regional(SES_ENDPOINT, region)` writes for
    /// a region in any partition
    /// (<https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_SendEmail.html>).
    ///
    /// Its requests carry no credential: the caller signs each with
    /// `lunarlight_aws::Signer::new(credentials, region, SES_SERVICE)`
    /// before it sends it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is not `https`, or plain `http` to this
    /// machine.
    pub fn ses(base: &str) -> Result<Self, Error> {
        Self::named(Provider::Ses, "", None, MOST_SES_BYTES).at(base)
    }

    /// The same API at `base`: another region, another cloud, or a server on
    /// this machine that stands in for the provider in a test.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is not `https`, or plain `http` to this
    /// machine, or has a query, a fragment or a login.
    pub fn at(self, base: &str) -> Result<Self, Error> {
        let base = Base::new(base, Plain::Loopback)
            .map_err(|_| Error::new(Kind::BadUrl, self.provider))?;
        Ok(Self {
            base: base.as_str().trim_end_matches('/').to_owned(),
            ..self
        })
    }

    /// The same, each request saying it is sent by `agent` in its
    /// `User-Agent`.
    #[must_use]
    pub fn identified(self, agent: &str) -> Self {
        Self {
            agent: Some(agent.to_owned()),
            ..self
        }
    }

    /// The same, refusing a message of more than `bytes`, in place of the
    /// provider's own bound: the request's bytes for Postmark and Resend,
    /// and the message's own for the others, before any base64.
    #[must_use]
    pub const fn most(mut self, bytes: usize) -> Self {
        self.most = bytes;
        self
    }

    /// The same, sending through Postmark's message stream `stream` rather
    /// than its default, `outbound`.
    #[must_use]
    pub fn stream(self, stream: &str) -> Self {
        Self {
            stream: Some(stream.to_owned()),
            ..self
        }
    }

    /// The same, sending each message through Amazon SES's configuration set
    /// `name`.
    #[must_use]
    pub fn configuration_set(self, name: &str) -> Self {
        Self {
            configuration_set: Some(name.to_owned()),
            ..self
        }
    }

    /// The same, Mailgun delivering each message over TLS alone, or not at
    /// all (`o:require-tls`).
    #[must_use]
    pub const fn requiring_tls(mut self) -> Self {
        self.require_tls = true;
        self
    }

    /// The same, asking the provider to track each message's opens and the
    /// clicks on its links where `on`, and not to where not, whatever its
    /// account says. Without it, the account's setting holds.
    #[must_use]
    pub const fn tracking(mut self, on: bool) -> Self {
        self.tracking = Some(on);
        self
    }

    /// The provider.
    #[must_use]
    pub const fn provider(&self) -> Provider {
        self.provider
    }

    /// The base its requests are sent below, and no other URL.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// The request sending `message` with `extras`.
    ///
    /// # Errors
    ///
    /// As [`Kind`] says, each before anything is written in base64:
    /// [`Kind::AsciiOnly`], [`Kind::TooManyRecipients`],
    /// [`Kind::BlindUnwritten`], [`Kind::InlineWithoutHtml`],
    /// [`Kind::TooLarge`], [`Kind::BadTag`], [`Kind::BadThread`],
    /// [`Kind::HoldsBoundary`] and [`Kind::Unsupported`].
    pub fn request(&self, message: &Message, extras: &Extras) -> Result<Request, Error> {
        let refused = |kind| Error::new(kind, self.provider);
        let mut addresses = std::iter::once(message.from.address())
            .chain(message.reply_to.iter().map(crate::Mailbox::address))
            .chain(message.recipients.envelope());
        if !self.provider.takes_utf8() && addresses.any(|address| !address.is_ascii()) {
            return Err(refused(Kind::AsciiOnly));
        }
        self.unsupported(extras)?;
        match self.provider {
            Provider::Postmark => json::postmark(self, message, extras),
            Provider::Resend => json::resend(self, message, extras),
            Provider::Mailgun => raw::mailgun(self, message, extras),
            Provider::Graph => raw::graph(self, message),
            Provider::Gmail => raw::gmail(self, message, extras),
            Provider::Ses => raw::ses(self, message, extras),
        }
    }

    /// The request asking Resend for the message it sent as `id`, the
    /// [`Sent::id`] its answer to [`request`](Self::request) gave: its
    /// `GET /emails/{id}`
    /// (<https://resend.com/docs/api-reference/emails/retrieve-email>),
    /// whose answer [`read_message_id`](Self::read_message_id) reads.
    ///
    /// Resend writes each message's `Message-ID` field itself, so the
    /// [`MessageId`](crate::MessageId) a message was written with is not
    /// the one its recipients hold, and the next message is threaded on
    /// the one this asks for with [`Message::in_reply_to`]. A key made to
    /// send alone may not ask: Resend refuses it as `restricted_api_key`.
    ///
    /// The answer repeats the message's HTML and text, so it is read up to
    /// the bytes a message may be, [`most`](Self::most), and
    /// [`MOST_ANSWER_BYTES`] more for the rest of it.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the provider is not Resend, the one
    /// whose answer names the field it wrote, and [`Kind::BadId`] where
    /// `id` is not one it gives: empty, `.` or `..`, longer than
    /// [`MOST_ID`] bytes, or holding a byte that is not printable ASCII.
    /// Any other id is written into the path percent-encoded.
    ///
    /// ```
    /// use lunarlight_http::{Headers, Response};
    /// use lunarlight_mail::vendors::Api;
    /// use lunarlight_secret::Secret;
    ///
    /// let api = Api::resend(Secret::named("RESEND_KEY", "re_123".to_owned()))?;
    /// // The id Resend's answer to the message sent gave.
    /// let request = api.message_id_request("4ef9a417-02e9-4d39-ad75-9611e0fcc33c")?;
    /// // Send it, and read what comes back.
    /// let body = br#"{"object":"email","message_id":"<111-222-333@email.example.com>"}"#;
    /// let headers = Headers::received([("Content-Type", "application/json")]);
    /// let parent = api.read_message_id(&Response::new(200, headers, body.to_vec()))?;
    /// assert_eq!(
    ///     request.url.expose().as_str(),
    ///     "https://api.resend.com/emails/4ef9a417-02e9-4d39-ad75-9611e0fcc33c"
    /// );
    /// assert_eq!(
    ///     parent.map(|id| id.to_string()).as_deref(),
    ///     Some("<111-222-333@email.example.com>")
    /// );
    /// // The next message replies to it with `Message::in_reply_to`.
    /// # Ok::<(), lunarlight_mail::vendors::Error>(())
    /// ```
    pub fn message_id_request(&self, id: &str) -> Result<Request, Error> {
        if self.provider != Provider::Resend {
            return Err(Error::new(Kind::Unsupported, self.provider).reading_back());
        }
        if !kept_id(id) || !is_segment_value(id) {
            return Err(Error::new(Kind::BadId, self.provider).reading_back());
        }
        let path = format!("/emails/{}", encode_segment(id));
        Ok(self.asked(Method::Get, &path, None, self.most_read_back()))
    }

    /// The most bytes of an answer to a
    /// [`message_id_request`](Self::message_id_request) that are read.
    pub(crate) const fn most_read_back(&self) -> usize {
        self.most.saturating_add(MOST_ANSWER_BYTES)
    }

    /// Whether every option it holds and every extra is one its provider
    /// takes.
    fn unsupported(&self, extras: &Extras) -> Result<(), Error> {
        let provider = self.provider;
        let asks = [
            (
                !extras.tags.is_empty(),
                matches!(provider, Provider::Postmark | Provider::Mailgun),
            ),
            (
                !extras.metadata.is_empty(),
                !matches!(provider, Provider::Graph | Provider::Gmail),
            ),
            (extras.key.is_some(), matches!(provider, Provider::Resend)),
            (extras.thread.is_some(), matches!(provider, Provider::Gmail)),
            (
                self.stream.is_some(),
                matches!(provider, Provider::Postmark),
            ),
            (
                self.configuration_set.is_some(),
                matches!(provider, Provider::Ses),
            ),
            (self.require_tls, matches!(provider, Provider::Mailgun)),
            // Microsoft Graph and Gmail track nothing, so tracking off is
            // what they do already; Resend tracks as its sending domain
            // says, which no message changes.
            (
                self.tracking.is_some(),
                match provider {
                    Provider::Resend => false,
                    Provider::Graph | Provider::Gmail => self.tracking == Some(false),
                    _ => true,
                },
            ),
        ];
        if asks.iter().any(|&(asked, taken)| asked && !taken) {
            return Err(Error::new(Kind::Unsupported, provider));
        }
        Ok(())
    }

    /// The `POST` of a body of the media type `kind` to `path` below its
    /// base, with the credential and the agent every request of it carries,
    /// reading at most [`MOST_ANSWER_BYTES`] bytes of the answer.
    fn post(&self, path: &str, kind: &str) -> Request {
        self.asked(Method::Post, path, Some(kind), MOST_ANSWER_BYTES)
    }

    /// The request of `method` to `path` below its base, with a body of the
    /// media type `kind` where it has one, asking for JSON, with the
    /// credential and the agent every request of it carries, reading at
    /// most `most` bytes of the answer.
    fn asked(&self, method: Method, path: &str, kind: Option<&str>, most: usize) -> Request {
        let request = Request::new(method, SecretText::plain(format!("{}{path}", self.base)));
        let request = match kind {
            Some(kind) => request.header("Content-Type", SecretText::plain(kind)),
            None => request,
        }
        .accepting(lunarlight_http::media::JSON)
        .at_most(most);
        let request = match &self.credential {
            Some((name, value)) => request.header(*name, value.clone()),
            None => request,
        };
        match &self.agent {
            Some(agent) => request.identified(agent),
            None => request,
        }
    }
}

/// `credential` checked as one a header carries as it is written, which
/// `provider` takes it in.
///
/// # Errors
///
/// [`Kind::BadCredentials`] where it is not.
fn carried(credential: Secret<String>, provider: Provider) -> Result<Credential, Error> {
    Credential::new(credential).map_err(|_| Error::new(Kind::BadCredentials, provider))
}

/// `token` as the `Authorization` of a bearer token.
fn bearer(token: &Credential) -> (&'static str, SecretText) {
    ("Authorization", token.under("Bearer"))
}

#[cfg(test)]
mod tests;
