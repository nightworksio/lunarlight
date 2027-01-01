//! Where the credentials a request is signed with come from, asked again
//! before each signature.
//!
//! Keys that a platform hands out for a while expire: a role's on Amazon
//! ECS, Amazon EKS and App Runner last from one hour to twelve. A client
//! that holds the first ones for good is refused once they do, so what
//! signs asks a [`Provide`] each time, and what it answers says until when
//! it holds.
//!
//! What is here:
//!
//! - [`Provide`], the port, and [`Dated`], credentials and the time they
//!   expire at, where they do. [`Credentials`] are a `Provide` themselves,
//!   lasting, so a caller with long-lived keys hands them over as they are.
//! - [`Kept`], which holds what a provider last answered until a margin
//!   before it expires, so that the endpoint behind it is asked once an
//!   hour and not once a request.
//! - [`Environment`], the keys the variables the AWS SDKs read hold, as
//!   Lambda sets them; [`Container`], those the endpoint of an ECS task or
//!   an EKS pod answers; and [`WebIdentity`], those STS answers for a token
//!   of a web identity, as EKS and a CI's OIDC hand one out.
//!   [`Configured`] is the one of them the variables name, chosen as the
//!   SDKs choose.
//! - The requests the last two send and the readers of their answers, each
//!   held to the shared vectors in `vectors/aws/credentials/`.
//!
//! Nothing here reads a clock, the environment, a file or the network: the
//! variables are handed in, a token is read through `lunarlight_secret`'s
//! `Secrets`, which reads the file a variable `…_FILE` names, and each
//! request is sent through the [`Http`] the caller hands over. A container's
//! endpoint is at an address of the network the program runs in, which an
//! egress policy for the internet refuses: the client handed to a
//! [`Container`] is one whose policy lets that address through and no
//! other, and its request is held to the address where the URL names one.

use std::fmt;
use std::future::{Future, ready};

use jiff::Timestamp;
use lunarlight_http::{Http, Request, Response};
use lunarlight_json::{Document, Node, Options, parse_object};
use lunarlight_secret::{Secret, SecretError, Secrets};

use crate::credentials::{ACCESS_KEY_ID, Credentials};
use crate::json::member;

mod container;
mod kept;
mod web_identity;

pub use container::{
    CONTAINER_ADDRESSES, CONTAINER_AUTHORIZATION_TOKEN, CONTAINER_CREDENTIALS_FULL_URI,
    CONTAINER_CREDENTIALS_RELATIVE_URI, CONTAINER_ENDPOINT, Container, ContainerEndpoint,
    container_answer,
};
pub use kept::{Kept, MARGIN};
pub use web_identity::{
    AssumeRoleWithWebIdentity, ROLE_ARN, ROLE_SESSION_NAME, SESSION_NAME, STS, STS_ID,
    WEB_IDENTITY_TOKEN, WEB_IDENTITY_TOKEN_FILE, WebIdentity, web_identity_answer,
};

/// The most bytes of an answer that are read: credentials and a few names
/// beside them are a few kilobytes.
pub const MOST_ANSWER_BYTES: usize = 64 * 1024;

/// The longest error code a refusal is named by.
const MOST_CODE: usize = 64;

/// Credentials, and the instant they expire at, where they do.
///
/// Its `Debug` shows the instant and no credential.
#[derive(Clone, PartialEq, Eq)]
pub struct Dated {
    credentials: Credentials,
    until: Option<Timestamp>,
}

impl fmt::Debug for Dated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dated")
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

impl Dated {
    /// `credentials`, which hold until `until`, or for good where it is
    /// nothing.
    #[must_use]
    pub const fn new(credentials: Credentials, until: Option<Timestamp>) -> Self {
        Self { credentials, until }
    }

    /// `credentials`, which do not expire, as long-lived keys do not.
    #[must_use]
    pub const fn lasting(credentials: Credentials) -> Self {
        Self::new(credentials, None)
    }

    /// The credentials.
    #[must_use]
    pub const fn credentials(&self) -> &Credentials {
        &self.credentials
    }

    /// The credentials, these being done with.
    #[must_use]
    pub fn into_credentials(self) -> Credentials {
        self.credentials
    }

    /// The instant they expire at, where they do.
    #[must_use]
    pub const fn until(&self) -> Option<Timestamp> {
        self.until
    }

    /// Whether they still hold at `now`.
    #[must_use]
    pub fn holds_at(&self, now: Timestamp) -> bool {
        self.until.is_none_or(|until| now < until)
    }

    /// Whether they hold from `now` for `margin` more: a request signed now
    /// and sent a little later is not refused for them.
    #[must_use]
    pub fn holds_for(&self, now: Timestamp, margin: std::time::Duration) -> bool {
        self.until.is_none_or(|until| {
            // An instant past the last one there is is after every expiry.
            now.checked_add(margin).is_ok_and(|then| then < until)
        })
    }
}

lunarlight_port::port! {
    /// Where the credentials a request is signed with come from.
    ///
    /// A plain trait whose method returns a `Send` future, with no runtime
    /// named, as every port is (ADR-0002). What signs asks before each
    /// signature, so an implementation that asks an endpoint is held in a
    /// [`Kept`], which asks it again only as what it answered nears its
    /// expiry.
    ///
    /// A reference to one, a `Box` of one and an `Arc` of one are each a
    /// `Provide`, and so is a `dyn DynProvide`.
    pub trait Provide: Sync {
        /// The credentials to sign with now, and until when they hold.
        ///
        /// # Errors
        ///
        /// Where they cannot be had, as [`CredentialsError`] tells.
        fn credentials(&self) -> impl Future<Output = Result<Dated, CredentialsError>> + Send => credentials_boxed;
    }

    /// [`Provide`] as a trait object: every `Provide` is one.
    pub trait DynProvide;
}

/// Long-lived keys are their own provider: they answer themselves, lasting.
impl Provide for Credentials {
    fn credentials(&self) -> impl Future<Output = Result<Dated, CredentialsError>> + Send {
        ready(Ok(Dated::lasting(self.clone())))
    }
}

/// Why credentials could not be had.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CredentialsKind {
    /// What the source is read from is not set: a variable it is named by,
    /// or a secret it is read from.
    Unset,
    /// A secret they are read from, or a token they are asked for with,
    /// cannot be read, or cannot be carried in a header as it is.
    Unreadable,
    /// The endpoint the variables name is not one credentials may be asked
    /// of: no URL of a host, or one over plain HTTP to a host that is not
    /// this machine's or a container's endpoint.
    NotAllowed,
    /// Nothing answered, or the answer was that it could not answer now:
    /// asking again later may pass.
    Unavailable,
    /// The source refused.
    Refused,
    /// The answer is not credentials as the source writes them.
    Malformed,
}

impl CredentialsKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unset => "unset",
            Self::Unreadable => "unreadable",
            Self::NotAllowed => "not_allowed",
            Self::Unavailable => "unavailable",
            Self::Refused => "refused",
            Self::Malformed => "malformed",
        }
    }
}

/// Why credentials could not be had: the kind, and a sentence that says
/// what of it is known.
///
/// It never holds a credential nor a token: a refusal is told by its status
/// and the code the source named, and never by what it said, which may
/// echo the request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialsError {
    kind: CredentialsKind,
    detail: String,
}

impl CredentialsError {
    /// The error of `kind`, saying `detail`.
    #[must_use]
    pub fn new(kind: CredentialsKind, detail: impl fmt::Display) -> Self {
        Self {
            kind,
            detail: detail.to_string(),
        }
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> CredentialsKind {
        self.kind
    }

    /// Why, in `snake_case`: the [`name`](CredentialsKind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// What of it is known, in a sentence.
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl fmt::Display for CredentialsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for CredentialsError {}

/// `error`, a secret that could not be read, as credentials that could not
/// be had: missing is unset, a store that did not answer is unavailable,
/// and anything else unreadable.
fn unread(error: &SecretError) -> CredentialsError {
    let kind = match error {
        SecretError::Missing { .. } => CredentialsKind::Unset,
        SecretError::Unavailable { .. } => CredentialsKind::Unavailable,
        _ => CredentialsKind::Unreadable,
    };
    CredentialsError::new(kind, error)
}

/// What `http` answers to `request`: a request the client refused before
/// sending it is refused, and one nothing answered is unavailable.
async fn asked<H: Http>(http: &H, request: Request) -> Result<Response, CredentialsError> {
    http.send(request).await.map_err(|error| {
        let kind = if error.unanswered().refused_before_sending() {
            CredentialsKind::Refused
        } else {
            CredentialsKind::Unavailable
        };
        CredentialsError::new(kind, error)
    })
}

/// The refusal of a source that answered `status`, naming `code` where it
/// named one: unavailable where the status is 429 or 500 and more, or the
/// code is one of `again`, and refused otherwise.
fn refusal(status: u16, code: Option<&str>, again: &[&str]) -> CredentialsError {
    let later = status == 429 || status >= 500 || code.is_some_and(|code| again.contains(&code));
    let kind = if later {
        CredentialsKind::Unavailable
    } else {
        CredentialsKind::Refused
    };
    match code {
        Some(code) => {
            CredentialsError::new(kind, format_args!("the source answered {status}, {code}"))
        }
        None => CredentialsError::new(kind, format_args!("the source answered {status}")),
    }
}

/// `code`, where it is a code a refusal is named by: 1 to [`MOST_CODE`]
/// ASCII letters and digits.
fn coded(code: &str) -> Option<&str> {
    let named = (1..=MOST_CODE).contains(&code.len());
    (named && code.bytes().all(|byte| byte.is_ascii_alphanumeric())).then_some(code)
}

/// `body`, read as one JSON object in which no member, at any depth, is
/// named twice, within [`MOST_ANSWER_BYTES`]; nothing where it is not one.
fn object(body: &[u8]) -> Option<Document<'_>> {
    let limits = lunarlight_json::Limits::default().bytes(MOST_ANSWER_BYTES);
    parse_object(body, &Options::new().limits(limits)).ok()
}

/// The text of the member `name` of `root`, where it has one: nothing where
/// it has none, and an error where it is there and is no string.
fn text<'a>(
    root: &Node<'a>,
    name: &str,
    malformed: &CredentialsError,
) -> Result<Option<&'a str>, CredentialsError> {
    member(root, name)
        .map(|node| node.as_str().ok_or_else(|| malformed.clone()))
        .transpose()
}

/// Credentials of `id`, `secret` and `token`, where the first two are not
/// empty: what a source that answered with them signs with.
fn answered(id: &str, secret: &str, token: Option<&str>) -> Option<Credentials> {
    if id.is_empty() || secret.is_empty() {
        return None;
    }
    let credentials = Credentials::new(Secret::new(id), Secret::new(secret));
    Some(match token {
        Some(token) => credentials.with_session_token(Secret::new(token)),
        None => credentials,
    })
}

/// The keys the variables the AWS SDKs read hold, read through `S`, each
/// time they are asked for: [`ACCESS_KEY_ID`], the secret access key and,
/// where they are temporary, the session token, as
/// [`Credentials::read`] reads them.
///
/// They are lasting: Lambda sets them for as long as the function's
/// process runs, and a program given long-lived keys is given no expiry.
/// Through `lunarlight_secret`'s `EnvSecrets`, a secret is the variable or
/// the file its `…_FILE` variable names.
///
/// Its `Debug` shows its name alone.
#[derive(Clone)]
pub struct Environment<S> {
    secrets: S,
}

impl<S> Environment<S> {
    /// The keys `secrets` holds under the names the SDKs read.
    #[must_use]
    pub const fn new(secrets: S) -> Self {
        Self { secrets }
    }
}

impl<S> fmt::Debug for Environment<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Environment").finish_non_exhaustive()
    }
}

impl<S: Secrets> Provide for Environment<S> {
    async fn credentials(&self) -> Result<Dated, CredentialsError> {
        let read = Credentials::read(&self.secrets).await;
        read.map(Dated::lasting).map_err(|error| unread(&error))
    }
}

/// The provider the variables name, chosen as the AWS SDKs choose one: the
/// keys of the [`Environment`] where [`ACCESS_KEY_ID`] or the variable that
/// names its file is set, then a [`WebIdentity`] where
/// [`WEB_IDENTITY_TOKEN_FILE`] is, then a [`Container`] where either of its
/// variables is.
///
/// A program that runs on Lambda, on ECS, on EKS or with a CI's token is so
/// given the credentials of its role with no setting of its own. Each of
/// the last two asks an endpoint, so it is held in a [`Kept`]. The
/// instance metadata of EC2 is not among them: a program there is handed
/// the keys it reads, or runs in a container.
pub enum Configured<S, H> {
    /// The keys the variables hold.
    Environment(Environment<S>),
    /// The keys STS answers for a token of a web identity.
    WebIdentity(WebIdentity<S, H>),
    /// The keys a container's endpoint answers.
    Container(Container<S, H>),
}

impl<S, H> Configured<S, H> {
    /// The provider `var`, the process's variables, name, with its secrets
    /// read through `secrets` and its requests sent through `http`.
    ///
    /// `var` is handed in, so this reads no environment of its own: pass
    /// `|name| std::env::var(name).ok()` for the process's.
    ///
    /// # Errors
    ///
    /// [`CredentialsKind::Unset`] where none of the variables is set, and
    /// what [`WebIdentity::configured`] or [`Container::configured`] refuses
    /// of the one chosen.
    pub fn read(
        var: impl Fn(&str) -> Option<String>,
        secrets: S,
        http: H,
    ) -> Result<Self, CredentialsError> {
        let set = |name: &str| var(name).is_some_and(|value| !value.is_empty());
        if set(ACCESS_KEY_ID) || set(&format!("{ACCESS_KEY_ID}_FILE")) {
            return Ok(Self::Environment(Environment::new(secrets)));
        }
        if set(WEB_IDENTITY_TOKEN_FILE) {
            return WebIdentity::configured(var, secrets, http).map(Self::WebIdentity);
        }
        if set(CONTAINER_CREDENTIALS_RELATIVE_URI) || set(CONTAINER_CREDENTIALS_FULL_URI) {
            return Container::configured(var, secrets, http).map(Self::Container);
        }
        Err(CredentialsError::new(
            CredentialsKind::Unset,
            format_args!(
                "none of {ACCESS_KEY_ID}, {WEB_IDENTITY_TOKEN_FILE}, {CONTAINER_CREDENTIALS_RELATIVE_URI} and {CONTAINER_CREDENTIALS_FULL_URI} is set"
            ),
        ))
    }
}

/// The provider chosen, as its own `Debug` shows it; never a credential.
impl<S, H> fmt::Debug for Configured<S, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Environment(chosen) => fmt::Debug::fmt(chosen, f),
            Self::WebIdentity(chosen) => fmt::Debug::fmt(chosen, f),
            Self::Container(chosen) => fmt::Debug::fmt(chosen, f),
        }
    }
}

impl<S: Secrets, H: Http> Provide for Configured<S, H> {
    async fn credentials(&self) -> Result<Dated, CredentialsError> {
        match self {
            Self::Environment(chosen) => chosen.credentials().await,
            Self::WebIdentity(chosen) => chosen.credentials().await,
            Self::Container(chosen) => chosen.credentials().await,
        }
    }
}

#[cfg(test)]
mod tests;
