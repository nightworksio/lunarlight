//! What an `OpenID` provider's `UserInfo` endpoint says of the person an ID
//! token is about (`OpenID` Connect Core 1.0, sections 5.3 and 5.4).
//!
//! A provider may give a claim there alone, as some give the address only
//! to the endpoint and none in the ID token, so a sign-in that needs it asks
//! the endpoint with the access token it was given. The answer is another
//! system's words: it is read within the bound `lunarlight-oauth` reads
//! every answer within, and taken only where its `sub` is the ID token's,
//! since an answer of another subject may be a token substituted for
//! another person's (section 5.3.4).

use std::fmt;

use lunarlight_http::{Base, Credential, Http, Method, Plain, Request, Response, media};
use lunarlight_json::{Limits, Node, Options, Step, Value, parse_object};
use lunarlight_oauth as oauth;
use lunarlight_openid::IdToken;
use lunarlight_secret::{REDACTED, Secret, SecretText};

use crate::refused::SignInRefusal;

/// How deep an answer may nest, as `lunarlight-oauth` reads every answer:
/// an `address` claim nests one level, and a member a provider adds a few
/// more.
const MOST_DEPTH: usize = 16;

/// The refusal of an endpoint no access token can be sent to.
const UNADDRESSED: SignInRefusal = SignInRefusal::Setting {
    what: "provider's UserInfo endpoint",
};

/// Where a provider's `UserInfo` endpoint is, and the claims a sign-in asks
/// it for where the ID token lacks one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    /// The endpoint.
    pub(crate) endpoint: String,
    /// The claims, by their names.
    pub(crate) claims: Vec<String>,
}

impl Asked {
    /// Whether `id_token` lacks a claim that is asked for, so the endpoint
    /// is asked.
    pub(crate) fn lacked_by(&self, id_token: &IdToken) -> bool {
        self.claims
            .iter()
            .any(|claim| id_token.claim(claim).is_none())
    }

    /// What the endpoint says of the subject of `id_token`, asked through
    /// `http` with `access_token`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where the endpoint is not one an access
    /// token is sent to; [`SignInRefusal::Unreachable`] where nothing
    /// answered; [`SignInRefusal::UserInfo`] where the answer is no
    /// success, too long, no JSON object or names no subject; and
    /// [`SignInRefusal::UserInfoSubject`] where it names another subject.
    pub(crate) async fn ask<H: Http + ?Sized>(
        &self,
        http: &H,
        access_token: &Secret<String>,
        id_token: &IdToken,
    ) -> Result<UserInfo, SignInRefusal> {
        let subject = id_token.subject().ok_or(SignInRefusal::UserInfoSubject)?;
        let request = request(&self.endpoint, access_token)?;
        let response = http
            .send(request)
            .await
            .map_err(|_| SignInRefusal::Unreachable)?;
        read(&response, subject)
    }
}

/// The request that asks `endpoint` with `access_token` as its bearer token,
/// for JSON, its answer read within [`oauth::MOST_ANSWER_BYTES`].
///
/// It is a `GET`, which every provider answers (section 5.3.1); the token
/// rides in its `Authorization`, never in the URL.
///
/// # Errors
///
/// [`SignInRefusal::Setting`] where `endpoint` is not `https`, nor `http` to
/// this machine, as `lunarlight-oauth` sends a credential nowhere else; and
/// [`SignInRefusal::UserInfo`] where the access token cannot be written as a
/// header's value.
pub(crate) fn request(
    endpoint: &str,
    access_token: &Secret<String>,
) -> Result<Request, SignInRefusal> {
    Base::endpoint(endpoint, Plain::Loopback).map_err(|_| UNADDRESSED)?;
    let bearer = Credential::new(access_token.clone()).map_err(|_| SignInRefusal::UserInfo {
        reason: oauth::Reason::Malformed,
    })?;
    Ok(Request::new(Method::Get, SecretText::plain(endpoint))
        .bearer(&bearer)
        .accepting(media::JSON)
        .at_most(oauth::MOST_ANSWER_BYTES))
}

/// What `response` says of `subject`.
///
/// # Errors
///
/// [`SignInRefusal::UserInfo`] with
/// [`Reason::RateLimited`](oauth::Reason::RateLimited) for `429`,
/// [`Reason::Busy`](oauth::Reason::Busy) for `503`, [`Reason::Refused`](oauth::Reason::Refused) for any
/// other status outside `2xx`, [`Reason::TooLarge`](oauth::Reason::TooLarge)
/// for a body that was dropped or is longer than
/// [`oauth::MOST_ANSWER_BYTES`], and
/// [`Reason::Malformed`](oauth::Reason::Malformed) for one that is no JSON
/// object, names a member twice, nests too deep, or has no `sub` that is a
/// string, as a signed answer, a JWT, has none; and
/// [`SignInRefusal::UserInfoSubject`] where its `sub` is another.
pub(crate) fn read(response: &Response, subject: &str) -> Result<UserInfo, SignInRefusal> {
    let unread = |reason| SignInRefusal::UserInfo { reason };
    match response.status {
        200..300 => {}
        429 => return Err(unread(oauth::Reason::RateLimited)),
        503 => return Err(unread(oauth::Reason::Busy)),
        _ => return Err(unread(oauth::Reason::Refused)),
    }
    let body = response
        .body
        .as_deref()
        .filter(|body| body.len() <= oauth::MOST_ANSWER_BYTES)
        .ok_or_else(|| unread(oauth::Reason::TooLarge))?;
    let limits = Limits::default()
        .bytes(oauth::MOST_ANSWER_BYTES)
        .depth(MOST_DEPTH);
    let document = parse_object(body, &Options::new().limits(limits))
        .map_err(|_| unread(oauth::Reason::Malformed))?;
    // A document `parse_object` answers holds an object, and nothing else.
    let object = document.root();
    let said = object
        .get(Step::Key("sub"))
        .and_then(|sub| sub.as_str())
        .ok_or_else(|| unread(oauth::Reason::Malformed))?;
    if said != subject {
        return Err(SignInRefusal::UserInfoSubject);
    }
    let claims = object
        .children()
        .filter_map(|member| Some((member.name().to_owned(), scalar(&member)?)))
        .collect();
    Ok(UserInfo { claims })
}

/// `node` as text the way an ID token's claim is read: a string as it is, a
/// whole number in decimal, and `true` or `false`. None for any other value.
fn scalar(node: &Node<'_>) -> Option<String> {
    match node.value() {
        Value::String(text) => Some(text.to_owned()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(_) => node.as_u64().map(|number| number.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

/// What an `OpenID` provider's `UserInfo` endpoint said of the person an ID
/// token is about, its `sub` the ID token's.
///
/// Its claims are personal: its `Debug` shows how many it holds and none of
/// them.
#[derive(Clone, PartialEq, Eq)]
pub struct UserInfo {
    claims: Vec<(String, String)>,
}

impl UserInfo {
    /// Its claim `name`, as text the way an ID token's claim is read: a
    /// string as it is, a whole number in decimal, and `true` or `false`.
    /// Nothing where it carries none, or one of any other value, as an
    /// `address`, which is an object.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<&str> {
        self.claims
            .iter()
            .find(|(claim, _)| claim == name)
            .map(|(_, value)| value.as_str())
    }
}

impl fmt::Debug for UserInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserInfo")
            .field("claims", &self.claims.len())
            .field("values", &format_args!("{REDACTED}"))
            .finish()
    }
}

#[cfg(test)]
mod tests;
