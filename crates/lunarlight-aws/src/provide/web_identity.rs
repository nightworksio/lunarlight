//! The credentials STS answers for a token of a web identity: what EKS
//! hands a pod's service account, and a CI's OIDC a job.

use std::fmt;

use jiff::Timestamp;
use lunarlight_http::{Http, Method, Request, Response};
use lunarlight_secret::{Secret, SecretText, Secrets};
use zeroize::Zeroize;

use super::{
    CredentialsError, CredentialsKind, Dated, MOST_ANSWER_BYTES, Provide, answered, asked, coded,
    refusal, unread,
};
use crate::canonical::encoded;
use crate::endpoint::{Endpoint, configured, configured_region};

/// The variable naming the file the token is in, which the platform
/// writes and rotates.
pub const WEB_IDENTITY_TOKEN_FILE: &str = "AWS_WEB_IDENTITY_TOKEN_FILE";

/// The secret the token is read as: through `lunarlight_secret`'s
/// `EnvSecrets`, the file [`WEB_IDENTITY_TOKEN_FILE`] names, read each time
/// it is asked for.
pub const WEB_IDENTITY_TOKEN: &str = "AWS_WEB_IDENTITY_TOKEN";

/// The variable naming the role that is assumed, by its ARN.
pub const ROLE_ARN: &str = "AWS_ROLE_ARN";

/// The variable naming the session, which `CloudTrail` tells the role's
/// requests by.
pub const ROLE_SESSION_NAME: &str = "AWS_ROLE_SESSION_NAME";

/// The session's name where [`ROLE_SESSION_NAME`] names none.
pub const SESSION_NAME: &str = "web-identity-token";

/// The first label of STS's host.
pub const STS: &str = "sts";

/// STS's identifier, by which [`configured`](crate::configured) reads the
/// variable naming its endpoint, `AWS_ENDPOINT_URL_STS`.
pub const STS_ID: &str = "STS";

/// The region STS is asked in where no variable names one: its global
/// endpoint's.
const GLOBAL_REGION: &str = "us-east-1";

/// STS's codes for a refusal that asking again later may pass: the
/// provider of the identity did not answer STS.
const AGAIN: [&str; 1] = ["IDPCommunicationError"];

/// A request for the credentials of a role, for a token of a web identity:
/// the role, by its ARN, and the session's name. Neither is a secret: the
/// token, which is, is handed to [`request`](Self::request).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssumeRoleWithWebIdentity {
    role_arn: String,
    session_name: String,
}

impl AssumeRoleWithWebIdentity {
    /// The credentials of the role `role_arn`, in the session
    /// `session_name`. STS checks both, and refuses a request with either
    /// written as no role or no session is.
    #[must_use]
    pub fn new(role_arn: &str, session_name: &str) -> Self {
        Self {
            role_arn: role_arn.to_owned(),
            session_name: session_name.to_owned(),
        }
    }

    /// The role's ARN.
    #[must_use]
    pub fn role_arn(&self) -> &str {
        &self.role_arn
    }

    /// The session's name.
    #[must_use]
    pub fn session_name(&self) -> &str {
        &self.session_name
    }

    /// The request to STS at `endpoint`, with `token`.
    ///
    /// It is a `POST` to the endpoint's root of a form, `Action`,
    /// `RoleArn`, `RoleSessionName`, `Version` and `WebIdentityToken`, each
    /// value written as a signature escapes one, with no signature: the
    /// token is what STS checks. The body holds the token, so it is sealed,
    /// and held to the hosts the token is bound to where it is. It reads at
    /// most [`MOST_ANSWER_BYTES`] of the answer, and may be sent again
    /// where it went unanswered: what it answers is new credentials, and
    /// nothing else changes.
    #[must_use]
    pub fn request(&self, endpoint: &Endpoint, token: &Secret<String>) -> Request {
        let form = SecretText::plain(format!(
            "Action=AssumeRoleWithWebIdentity&RoleArn={}&RoleSessionName={}&Version=2011-06-15&WebIdentityToken=",
            encoded(self.role_arn.as_bytes()),
            encoded(self.session_name.as_bytes()),
        ))
        .and_secret(token.derived(encoded(token.expose().as_bytes())));
        Request::new(Method::Post, SecretText::plain(endpoint.at("/")))
            .header(
                "Content-Type",
                SecretText::plain("application/x-www-form-urlencoded; charset=utf-8"),
            )
            .sealed_from(&form)
            .at_most(MOST_ANSWER_BYTES)
            .repeatable()
    }
}

/// The credentials `response`, STS's answer to an
/// [`AssumeRoleWithWebIdentity`], holds: the `AccessKeyId`,
/// `SecretAccessKey`, `SessionToken` and `Expiration` of the `Credentials`
/// of its `AssumeRoleWithWebIdentityResult`. The body it came in is wiped
/// once it is read, whatever is read from it.
///
/// # Errors
///
/// [`CredentialsKind::Unavailable`] where the status is 429 or 500 and
/// more, or STS's error document names `IDPCommunicationError`;
/// [`CredentialsKind::Refused`] where it is any other that is no success,
/// named by the code of STS's error document where it names one; and
/// [`CredentialsKind::Malformed`] where the body is not UTF-8, holds no
/// such result, or one of the four is missing, empty, holds a `&` or a
/// `<`, or the `Expiration` is no instant in RFC 3339.
pub fn web_identity_answer(mut response: Response) -> Result<Dated, CredentialsError> {
    let read = read(&response);
    if let Some(body) = response.body.as_mut() {
        body.zeroize();
    }
    read
}

/// What [`web_identity_answer`] reads, the body left as it is.
fn read(response: &Response) -> Result<Dated, CredentialsError> {
    let body = response.body.as_deref().unwrap_or_default();
    let body = std::str::from_utf8(body).ok();
    if !response.succeeded() {
        let code = body
            .and_then(|body| element(body, "Error"))
            .and_then(|error| element(error, "Code"))
            .and_then(coded);
        return Err(refusal(response.status, code, &AGAIN));
    }
    let malformed = || {
        CredentialsError::new(
            CredentialsKind::Malformed,
            "the answer is not credentials as STS writes them",
        )
    };
    let credentials = body
        .and_then(|body| element(body, "AssumeRoleWithWebIdentityResult"))
        .and_then(|result| element(result, "Credentials"))
        .ok_or_else(malformed)?;
    // A value with a reference in it is not read: none of the four has one.
    let value = |name: &str| {
        element(credentials, name)
            .filter(|value| !value.is_empty() && !value.contains(['&', '<']))
            .ok_or_else(malformed)
    };
    let until = value("Expiration")?.parse::<Timestamp>();
    let until = until.map_err(|_| malformed())?;
    let id = value("AccessKeyId")?;
    let secret = value("SecretAccessKey")?;
    let token = value("SessionToken")?;
    let credentials = answered(id, secret, Some(token)).ok_or_else(malformed)?;
    Ok(Dated::new(credentials, Some(until)))
}

/// The text between the first `<name>` of `text` and the `</name>` after
/// it, as STS writes each element of its answer: with no attribute.
fn element<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let (_, after) = text.split_once(&format!("<{name}>"))?;
    let (inside, _) = after.split_once(&format!("</{name}>"))?;
    Some(inside)
}

/// The credentials STS answers for the token `S` holds under
/// [`WEB_IDENTITY_TOKEN`], read again each time, asked through `H`.
///
/// Its `Debug` shows the role and the endpoint, and neither the token nor
/// the client.
pub struct WebIdentity<S, H> {
    pub(super) asked: AssumeRoleWithWebIdentity,
    pub(super) endpoint: Endpoint,
    secrets: S,
    http: H,
}

impl<S, H> WebIdentity<S, H> {
    /// The credentials `asked` names, of STS at `endpoint`, for the token
    /// `secrets` holds, through `http`.
    #[must_use]
    pub const fn new(
        asked: AssumeRoleWithWebIdentity,
        endpoint: Endpoint,
        secrets: S,
        http: H,
    ) -> Self {
        Self {
            asked,
            endpoint,
            secrets,
            http,
        }
    }

    /// The credentials the variables `var` reads name, as the AWS SDKs
    /// read them: the role [`ROLE_ARN`] names, in the session
    /// [`ROLE_SESSION_NAME`] names or else [`SESSION_NAME`], of STS in the
    /// region [`configured_region`](crate::configured_region) reads, or at
    /// its global endpoint's where none is set, or at the endpoint
    /// [`configured`](crate::configured) reads for [`STS_ID`]. A variable
    /// that is set and empty names none.
    ///
    /// # Errors
    ///
    /// [`CredentialsKind::Unset`] where [`WEB_IDENTITY_TOKEN_FILE`] or
    /// [`ROLE_ARN`] is not set, and [`CredentialsKind::NotAllowed`] where
    /// the region or the endpoint is not one STS is reached at, as
    /// [`Endpoint::resolved`] reads them.
    pub fn configured(
        var: impl Fn(&str) -> Option<String>,
        secrets: S,
        http: H,
    ) -> Result<Self, CredentialsError> {
        let set = |name: &str| var(name).filter(|value| !value.is_empty());
        let unset = |name: &str| {
            CredentialsError::new(CredentialsKind::Unset, format_args!("{name} is not set"))
        };
        set(WEB_IDENTITY_TOKEN_FILE).ok_or_else(|| unset(WEB_IDENTITY_TOKEN_FILE))?;
        let role = set(ROLE_ARN).ok_or_else(|| unset(ROLE_ARN))?;
        let session = set(ROLE_SESSION_NAME).unwrap_or_else(|| SESSION_NAME.to_owned());
        let region = configured_region(&var).unwrap_or_else(|_| GLOBAL_REGION.to_owned());
        let given = configured(STS_ID, &var);
        let endpoint = Endpoint::resolved(STS, &region, given.as_deref());
        let endpoint =
            endpoint.map_err(|error| CredentialsError::new(CredentialsKind::NotAllowed, error))?;
        let asked = AssumeRoleWithWebIdentity::new(&role, &session);
        Ok(Self::new(asked, endpoint, secrets, http))
    }
}

impl<S, H> fmt::Debug for WebIdentity<S, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebIdentity")
            .field("role_arn", &self.asked.role_arn)
            .field("endpoint", &self.endpoint.url())
            .finish_non_exhaustive()
    }
}

impl<S: Secrets, H: Http> Provide for WebIdentity<S, H> {
    async fn credentials(&self) -> Result<Dated, CredentialsError> {
        let token = self.secrets.get(WEB_IDENTITY_TOKEN).await;
        let token = token.map_err(|error| unread(&error))?;
        let request = self.asked.request(&self.endpoint, &token);
        web_identity_answer(asked(&self.http, request).await?)
    }
}
