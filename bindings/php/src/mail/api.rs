//! `Lunarlight\Mail\Vendors\Api`, `Extras` and `Sent`: a mail provider's
//! HTTP API, what a request carries beside a message, and a message a
//! provider took, over the crate's `vendors`. Each request is `http`'s
//! `Request`, which the caller's own client sends, and each answer read is
//! `http`'s `Response`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_mail::vendors;

use super::{Message, MessageId, Provider, VendorError};
use crate::http::{IdempotencyKey, Request, Response, held};
use crate::number::count;
use crate::secret::Secret;
use crate::thrown::{made_by_factories, never_made};

/// A provider's API at its base, with the credential its requests carry
/// and what the caller sets for every message it sends. Each setting
/// answers a new API. It holds the credential, and shows none. Only its
/// static methods make one.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Vendors\\Api")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Api(pub(super) Option<vendors::Api>);

#[php_impl]
impl Api {
    /// Postmark's API.
    const POSTMARK_API: &'static str = vendors::POSTMARK_API;
    /// Resend's API.
    const RESEND_API: &'static str = vendors::RESEND_API;
    /// Mailgun's API in its US region.
    const MAILGUN_API: &'static str = vendors::MAILGUN_API;
    /// Mailgun's API in its EU region.
    const MAILGUN_EU_API: &'static str = vendors::MAILGUN_EU_API;
    /// Mailgun's API in its AU region.
    const MAILGUN_AU_API: &'static str = vendors::MAILGUN_AU_API;
    /// Microsoft Graph's global service.
    const GRAPH_API: &'static str = vendors::GRAPH_API;
    /// Gmail's API.
    const GMAIL_API: &'static str = vendors::GMAIL_API;
    /// The name of Amazon SES's endpoint in a region.
    const SES_ENDPOINT: &'static str = vendors::SES_ENDPOINT;
    /// The service an Amazon SES request is signed for.
    const SES_SERVICE: &'static str = vendors::SES_SERVICE;
    /// The boundary of the form Mailgun takes a message in, and of Gmail's
    /// upload with a thread.
    const FORM_BOUNDARY: &'static str = vendors::FORM_BOUNDARY;
    /// The most bytes of a request Postmark takes.
    const MOST_POSTMARK_BYTES: usize = vendors::MOST_POSTMARK_BYTES;
    /// The most recipients Postmark takes.
    const MOST_POSTMARK_RECIPIENTS: usize = vendors::MOST_POSTMARK_RECIPIENTS;
    /// The most bytes of a request Resend takes.
    const MOST_RESEND_BYTES: usize = vendors::MOST_RESEND_BYTES;
    /// The most addresses in Resend's `to`.
    const MOST_RESEND_TO: usize = vendors::MOST_RESEND_TO;
    /// The most bytes of a message Mailgun takes.
    const MOST_MAILGUN_BYTES: usize = vendors::MOST_MAILGUN_BYTES;
    /// The most bytes of a message Microsoft Graph takes.
    const MOST_GRAPH_BYTES: usize = vendors::MOST_GRAPH_BYTES;
    /// The most bytes of a message Gmail's upload takes.
    const MOST_GMAIL_BYTES: usize = vendors::MOST_GMAIL_BYTES;
    /// The most bytes of a message Amazon SES takes.
    const MOST_SES_BYTES: usize = vendors::MOST_SES_BYTES;
    /// The most recipients Amazon SES takes.
    const MOST_SES_RECIPIENTS: usize = vendors::MOST_SES_RECIPIENTS;
    /// The most tags Postmark takes.
    const MOST_POSTMARK_TAGS: usize = vendors::MOST_POSTMARK_TAGS;
    /// The most characters of a tag Postmark takes.
    const MOST_POSTMARK_TAG: usize = vendors::MOST_POSTMARK_TAG;
    /// The most metadata fields Postmark takes.
    const MOST_POSTMARK_METADATA: usize = vendors::MOST_POSTMARK_METADATA;
    /// The most characters of a metadata key Postmark takes.
    const MOST_POSTMARK_KEY: usize = vendors::MOST_POSTMARK_KEY;
    /// The most characters of a metadata value Postmark takes.
    const MOST_POSTMARK_VALUE: usize = vendors::MOST_POSTMARK_VALUE;
    /// The most characters of a tag's name or value Resend and Amazon SES
    /// take.
    const MOST_NAMED_TAG: usize = vendors::MOST_NAMED_TAG;
    /// The most tags Mailgun takes.
    const MOST_MAILGUN_TAGS: usize = vendors::MOST_MAILGUN_TAGS;
    /// The most characters of a tag Mailgun takes.
    const MOST_MAILGUN_TAG: usize = vendors::MOST_MAILGUN_TAG;
    /// The most bytes of Mailgun's options and variables.
    const MOST_MAILGUN_OPTIONS: usize = vendors::MOST_MAILGUN_OPTIONS;
    /// The most bytes of an answer that are read.
    const MOST_ANSWER_BYTES: usize = vendors::MOST_ANSWER_BYTES;
    /// The most bytes of a provider's id that is kept.
    const MOST_ID: usize = vendors::MOST_ID;
    /// The most bytes of a provider's own code for a refusal that is kept.
    const MOST_CODE: usize = vendors::MOST_CODE;

    /// Postmark's Email API, sending through the server whose server token
    /// is `token`.
    ///
    /// # Errors
    ///
    /// A `VendorError` of `bad_credentials` where a header cannot carry
    /// `token` as it is written, and a `ValueError` where it is not UTF-8.
    #[php(sensitive(token))]
    pub fn postmark(token: &Secret) -> Result<Self, PhpException> {
        made(vendors::Api::postmark(token.text()?))
    }

    /// Resend's API, sending with the API key `key`. Resend refuses a
    /// request that names no `User-Agent`, so a caller whose client sends
    /// none says who it is with `identified()`.
    ///
    /// # Errors
    ///
    /// As `postmark()`.
    #[php(sensitive(key))]
    pub fn resend(key: &Secret) -> Result<Self, PhpException> {
        made(vendors::Api::resend(key.text()?))
    }

    /// Mailgun's API, sending as `domain` with the API key `key`. A domain
    /// made in another region is reached at its base with `at()`.
    ///
    /// # Errors
    ///
    /// A `VendorError` of `bad_domain` where `domain` is not a host name,
    /// and of `bad_credentials` where `key` holds a control character; a
    /// `ValueError` where it is not UTF-8.
    #[php(sensitive(key))]
    pub fn mailgun(domain: &str, key: &Secret) -> Result<Self, PhpException> {
        made(vendors::Api::mailgun(domain, &key.text()?))
    }

    /// Microsoft Graph, sending from the mailbox of `user`, its id or its
    /// user principal name, with an app's access token `token` granted
    /// `Mail.Send`.
    ///
    /// # Errors
    ///
    /// A `VendorError` of `bad_user` where `user` is empty, `.` or `..`,
    /// and as `postmark()` says of `token`.
    #[php(sensitive(token))]
    pub fn graph(user: &str, token: &Secret) -> Result<Self, PhpException> {
        made(vendors::Api::graph(user, token.text()?))
    }

    /// Microsoft Graph, sending from the mailbox of the user who signed in,
    /// `/me`, with that user's access token `token`.
    ///
    /// # Errors
    ///
    /// As `postmark()`.
    #[php(sensitive(token))]
    pub fn graph_me(token: &Secret) -> Result<Self, PhpException> {
        made(vendors::Api::graph_me(token.text()?))
    }

    /// Gmail, sending from the mailbox of `user`, its address, with an
    /// access token `token` for that user.
    ///
    /// # Errors
    ///
    /// As `graph()`.
    #[php(sensitive(token))]
    pub fn gmail(user: &str, token: &Secret) -> Result<Self, PhpException> {
        made(vendors::Api::gmail(user, token.text()?))
    }

    /// Gmail, sending from the mailbox of the user the access token `token`
    /// is for, which Gmail names `me`.
    ///
    /// # Errors
    ///
    /// As `postmark()`.
    #[php(sensitive(token))]
    pub fn gmail_me(token: &Secret) -> Result<Self, PhpException> {
        made(vendors::Api::gmail_me(token.text()?))
    }

    /// Amazon SES's API version 2 at `base`, the endpoint of a region, such
    /// as `https://email.eu-west-1.amazonaws.com`. Its requests carry no
    /// credential: the caller signs each for `SES_SERVICE` before it sends
    /// it.
    ///
    /// # Errors
    ///
    /// A `VendorError` of `bad_url` where `base` is not `https`, or plain
    /// `http` to this machine.
    pub fn ses(base: &str) -> Result<Self, PhpException> {
        made(vendors::Api::ses(base))
    }

    /// The same API at `base`: another region, another cloud, or a server
    /// on this machine that stands in for the provider in a test.
    ///
    /// # Errors
    ///
    /// A `VendorError` of `bad_url` where `base` is not `https`, or plain
    /// `http` to this machine, or has a query, a fragment or a login.
    pub fn at(&self, base: &str) -> Result<Self, PhpException> {
        made(self.held()?.clone().at(base))
    }

    /// The same, each request saying it is sent by `agent` in its
    /// `User-Agent`. An agent no header carries as it is written is a
    /// fault each request names in its headers' `unsendable()`, which no
    /// client sends.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    pub fn identified(&self, agent: &str) -> Result<Self, PhpException> {
        Ok(Self(Some(self.held()?.clone().identified(agent))))
    }

    /// The same, refusing a message of more than `bytes`, in place of the
    /// provider's own bound: the request's bytes for Postmark and Resend,
    /// and the message's own for the others, before any base64.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn most(&self, bytes: i64) -> Result<Self, PhpException> {
        let bytes = count(bytes, "the most bytes of a message")?;
        Ok(Self(Some(self.held()?.clone().most(bytes))))
    }

    /// The same, sending through Postmark's message stream `stream` rather
    /// than its default, `outbound`.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    pub fn stream(&self, stream: &str) -> Result<Self, PhpException> {
        Ok(Self(Some(self.held()?.clone().stream(stream))))
    }

    /// The same, sending each message through Amazon SES's configuration
    /// set `name`.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    pub fn configuration_set(&self, name: &str) -> Result<Self, PhpException> {
        Ok(Self(Some(self.held()?.clone().configuration_set(name))))
    }

    /// The same, Mailgun delivering each message over TLS alone, or not at
    /// all.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    pub fn requiring_tls(&self) -> Result<Self, PhpException> {
        Ok(Self(Some(self.held()?.clone().requiring_tls())))
    }

    /// The same, asking the provider to track each message's opens and the
    /// clicks on its links where `on`, and not to where not, whatever its
    /// account says.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    pub fn tracking(&self, on: bool) -> Result<Self, PhpException> {
        Ok(Self(Some(self.held()?.clone().tracking(on))))
    }

    /// The provider.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension, and as
    /// `Provider` is named.
    #[php(getter)]
    pub fn get_provider(&self) -> Result<Provider, PhpException> {
        Provider::of(self.held()?.provider())
    }

    /// The base its requests are sent below, and no other URL.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    #[php(getter)]
    pub fn get_base(&self) -> Result<String, PhpException> {
        Ok(self.held()?.base().to_owned())
    }

    /// The request sending `message`, with `extras` where it carries any.
    /// It holds the credential, and an Amazon SES request is signed before
    /// it is sent.
    ///
    /// # Errors
    ///
    /// A `VendorError` of what the provider cannot carry, each before
    /// anything is written in base64: `ascii_only`, `too_many_recipients`,
    /// `blind_unwritten`, `inline_without_html`, `too_large`, `bad_tag`,
    /// `bad_thread`, `holds_boundary` and `unsupported`.
    pub fn request(
        &self,
        message: &Message,
        extras: Option<&Extras>,
    ) -> Result<Request, PhpException> {
        let extras = extras.map(|extras| extras.0.clone()).unwrap_or_default();
        let request = self.held()?.request(&message.0, &extras);
        let request = request.map_err(VendorError::thrown)?;
        Ok(Request(Some(request)))
    }

    /// The request asking Resend for the message it sent as `id`, the
    /// `$id` its answer gave, whose answer `readMessageId()` reads: Resend
    /// writes each message's `Message-ID` itself.
    ///
    /// # Errors
    ///
    /// A `VendorError` of `unsupported` where the provider is not Resend,
    /// and of `bad_id` where `id` is not one it gives.
    pub fn message_id_request(&self, id: &str) -> Result<Request, PhpException> {
        let request = self.held()?.message_id_request(id);
        let request = request.map_err(VendorError::thrown)?;
        Ok(Request(Some(request)))
    }

    /// What `response`, the answer to a request it wrote, says: the message
    /// sent, with the provider's id for it where it gave one.
    ///
    /// # Errors
    ///
    /// A `VendorError` for any status but a success, with the status, the
    /// provider's own code and the wait it asked for: `rejected_recipient`,
    /// `rate_limited`, `too_large`, `auth_failed`, `provider_down`,
    /// `transient` or `refused`.
    pub fn read(&self, response: &Response) -> Result<Sent, PhpException> {
        let read = self.held()?.read(held(response.0.as_ref())?);
        Sent::of(read.map_err(VendorError::thrown)?)
    }

    /// The `Message-ID` Resend wrote into the message it sent, as
    /// `response`, the answer to `messageIdRequest()`, names it, and `null`
    /// where it names none.
    ///
    /// # Errors
    ///
    /// A `VendorError` whose `$readBack` is true: `unsupported` where the
    /// provider is not Resend, `bad_answer` where a success is not what
    /// Resend writes, and any other refusal as `read()` names one.
    pub fn read_message_id(&self, response: &Response) -> Result<Option<MessageId>, PhpException> {
        let read = self.held()?.read_message_id(held(response.0.as_ref())?);
        Ok(read.map_err(VendorError::thrown)?.map(MessageId))
    }
}

impl Api {
    /// The crate's API.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    pub(super) fn held(&self) -> Result<&vendors::Api, PhpException> {
        held(self.0.as_ref())
    }
}

/// `made`, as PHP holds it.
///
/// # Errors
///
/// Its refusal, as a `VendorError`.
fn made(made: Result<vendors::Api, vendors::Error>) -> Result<Api, PhpException> {
    made.map(|api| Api(Some(api))).map_err(VendorError::thrown)
}

/// What a request carries beside the message, where its provider takes
/// it: tags, metadata, an idempotency key, and the thread it goes into. A
/// provider asked for what it does not take refuses the request rather
/// than send it without. Each setting answers new extras.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Vendors\\Extras")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Extras(pub(super) vendors::Extras);

#[php_impl]
impl Extras {
    /// Nothing beside the message.
    pub fn __construct() -> Self {
        Self(vendors::Extras::new())
    }

    /// The same, with the tag `tag`, a label the provider counts the
    /// message under.
    pub fn tag(&self, tag: &str) -> Self {
        Self(self.0.clone().tag(tag))
    }

    /// The same, with `value` under `key`, data the provider keeps with the
    /// message and hands back with its events.
    pub fn metadata(&self, key: &str, value: &str) -> Self {
        Self(self.0.clone().metadata(key, value))
    }

    /// The same, sent once by a provider that receives it twice under
    /// `key`.
    ///
    /// # Errors
    ///
    /// An `Error` where the key was not made by the extension.
    pub fn idempotent(&self, key: &IdempotencyKey) -> Result<Self, PhpException> {
        Ok(Self(self.0.clone().idempotent(held(key.0.as_ref())?)))
    }

    /// The same, sent into the thread of the sender's mailbox the provider
    /// names `thread`: the `$thread` of a message sent before. Gmail adds
    /// it to the thread only where the message also answers one of the
    /// thread's and has the same subject.
    pub fn thread(&self, thread: &str) -> Self {
        Self(self.0.clone().thread(thread))
    }
}

/// A message a provider took: the provider, and its id for the message and
/// the thread it filed it in, where it gave them.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Vendors\\Sent")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Sent {
    provider: Provider,
    sent: vendors::Sent,
}

#[php_impl]
impl Sent {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The provider that took it.
    #[php(getter)]
    pub fn get_provider(&self) -> Provider {
        self.provider
    }

    /// The provider's id for the message, at most `Api::MOST_ID` bytes of
    /// printable ASCII, where it gave one: Microsoft Graph gives none.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.sent.id().map(str::to_owned)
    }

    /// The thread of the sender's mailbox the provider filed it in, where
    /// it gave one: Gmail's `threadId`, which a reply is sent into with
    /// `Extras::thread()`.
    #[php(getter)]
    pub fn get_thread(&self) -> Option<String> {
        self.sent.thread().map(str::to_owned)
    }
}

impl Sent {
    /// `sent`, as PHP holds it.
    ///
    /// # Errors
    ///
    /// As `Provider` is named.
    pub(super) fn of(sent: vendors::Sent) -> Result<Self, PhpException> {
        let provider = Provider::of(sent.provider())?;
        Ok(Self { provider, sent })
    }
}
