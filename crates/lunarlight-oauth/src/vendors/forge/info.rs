//! What GitLab says of an `OAuth` token it gave, asked with the token itself.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_http::{Credential, Method, Plain, Request, Response, media};
use lunarlight_json::{Node, Value};
use lunarlight_secret::{Secret, SecretText};

use crate::address::{Tail, secure};
use crate::answer::{self, member, seconds, strings, text};
use crate::error::{Error, Reason};
use crate::granted::instant;
use crate::token::MOST_ANSWER_BYTES;

/// The largest whole number every language holds exactly, 2^53 - 1, past
/// which an id is no id.
const MOST_ID: u64 = (1 << 53) - 1;

/// What GitLab's `/oauth/token/info` says of an access token
/// (<https://docs.gitlab.com/api/oauth2/#retrieve-the-token-information>):
/// whose it is, what it may do, how long it still lasts, and which
/// application it was given to.
///
/// It is asked with the token alone and no client's proof, so an
/// application learns with it what a token it holds is still good for. An
/// API that is handed tokens asks
/// [`TokenInfo::application`] whose they are too: a token given to another
/// application is as valid here as its own.
///
/// ```
/// use lunarlight_forges::Forge;
/// use lunarlight_oauth::vendors::forge::{Instance, TokenInfo};
/// use lunarlight_secret::Secret;
///
/// let gitlab = Instance::public(Forge::GitLab);
/// if let Some(endpoint) = gitlab.token_info_url() {
///     let token = Secret::new("a-token".to_owned());
///     let request = TokenInfo::request(&endpoint, &token)?;
///     assert_eq!(request.url.expose().as_str(), "https://gitlab.com/oauth/token/info");
/// }
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenInfo {
    owner: Option<u64>,
    scopes: Vec<String>,
    expires_in: Option<Duration>,
    application: Option<String>,
    created: Option<Timestamp>,
}

impl TokenInfo {
    /// The request that asks `endpoint`, an instance's
    /// [`token_info_url`](super::Instance::token_info_url), what `token` is,
    /// whose answer [`read`](Self::read) reads: a `GET` that carries the
    /// token in its `Authorization`, and never in its URL, which GitLab
    /// takes too and a log would keep.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where `endpoint` is not one a credential may be sent
    /// to, and [`Reason::Setting`] where a header cannot carry the token as
    /// it is.
    pub fn request(endpoint: &str, token: &Secret<String>) -> Result<Request, Error> {
        let endpoint = secure(endpoint, Tail::Query, Plain::Loopback)?;
        let token = Credential::new(token.clone()).map_err(|_| Error::new(Reason::Setting))?;
        Ok(Request::new(Method::Get, SecretText::plain(endpoint))
            .accepting(media::JSON)
            .bearer(&token)
            .at_most(MOST_ANSWER_BYTES))
    }

    /// What `response` says of the token.
    ///
    /// # Errors
    ///
    /// [`Reason::Refused`] where GitLab refuses it, named by its code:
    /// `invalid_token` for a token that expired, was revoked or is none;
    /// [`Reason::RateLimited`] for `429` and [`Reason::Busy`] for `503`;
    /// [`Reason::TooLarge`] where the answer is longer than is read; and [`Reason::Malformed`] where it is
    /// not what a token is described by, as where it names no scopes.
    pub fn read(response: &Response) -> Result<Self, Error> {
        let document = answer::object(answer::body(response)?)?;
        let root = document.root();
        let scope = member(&root, "scope").ok_or_else(|| Error::new(Reason::Malformed))?;
        let application = member(&root, "application");
        Ok(Self {
            owner: id(&root, "resource_owner_id")?,
            scopes: strings(&scope)?,
            expires_in: seconds(&root, "expires_in")?,
            application: match application {
                Some(application) if matches!(application.value(), Value::Object(_)) => {
                    text(&application, "uid")?.map(str::to_owned)
                }
                Some(_) => return Err(Error::new(Reason::Malformed)),
                None => None,
            },
            created: instant(&root, "created_at")?,
        })
    }

    /// The id on the instance of the account it was given for, which stays
    /// the same where its username is changed. None for a token an
    /// application was given for itself.
    #[must_use]
    pub const fn owner(&self) -> Option<u64> {
        self.owner
    }

    /// The scopes it was granted, which may be fewer than were asked for.
    #[must_use]
    pub fn scopes(&self) -> &[String] {
        &self.scopes
    }

    /// How long it still lasts from when it was asked, where it expires at
    /// all.
    #[must_use]
    pub const fn expires_in(&self) -> Option<Duration> {
        self.expires_in
    }

    /// The id of the application it was given to: its `client_id`.
    #[must_use]
    pub fn application(&self) -> Option<&str> {
        self.application.as_deref()
    }

    /// When it was given.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }
}

/// The member `name` of `root` as an id, where it has one.
///
/// # Errors
///
/// [`Reason::Malformed`] where it is there and is no whole number, or one
/// past [`MOST_ID`].
fn id(root: &Node<'_>, name: &str) -> Result<Option<u64>, Error> {
    let Some(node) = member(root, name) else {
        return Ok(None);
    };
    let read = match node.value() {
        Value::Number(written) => written.parse::<u64>().ok(),
        _ => None,
    };
    read.filter(|id| *id <= MOST_ID)
        .map(Some)
        .ok_or_else(|| Error::new(Reason::Malformed))
}
