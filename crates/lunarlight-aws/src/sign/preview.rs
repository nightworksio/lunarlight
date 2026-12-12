//! A request as a signer would write it, with every credential left empty,
//! for a caller that shows what it would send.

use std::fmt;

use jiff::Timestamp;
use lunarlight_http::{Method, Request};
use lunarlight_secret::{Secret, SecretText, Segment};

use super::{Keys, Presign, Rules, Signer};
use crate::credentials::Credentials;
use crate::error::{Error, named};

/// What signs nothing: a [`Signer`] with no keys, which writes a request as
/// a signer for the same service, region and rules writes it, with every
/// credential left empty, as a [`Preview`].
///
/// It is for a caller that shows what it would send, as a dry run does,
/// holding no keys or not showing them: [`Signer::new`] refuses an empty
/// key's id, and this needs none. A signer that holds keys hands over the
/// same with [`Signer::unkeyed`], so its preview is written in the form its
/// requests are.
///
/// Its credentials are temporary where it says
/// [`with_session_token`](Self::with_session_token), as a role's are: a
/// request then carries an `X-Amz-Security-Token`, signed or added after
/// as the rules say, and written empty.
///
/// ```
/// use lunarlight_aws::Unkeyed;
/// use lunarlight_http::{Method, Request};
///
/// let unkeyed = Unkeyed::new("us-east-1", "iam")?;
/// let request = Request::new(Method::Get, "https://iam.amazonaws.com/?Action=ListUsers".into());
/// let preview = unkeyed.preview(&request, "2015-08-30T12:36:00Z".parse()?)?;
/// assert_eq!(
///     preview.headers(),
///     [
///         ("X-Amz-Date".to_owned(), "20150830T123600Z".to_owned()),
///         (
///             "Authorization".to_owned(),
///             "AWS4-HMAC-SHA256 Credential=/20150830/us-east-1/iam/aws4_request, \
///              SignedHeaders=host;x-amz-date, Signature="
///                 .to_owned()
///         ),
///     ]
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Unkeyed(Signer);

impl Unkeyed {
    /// What writes a request for `service` in `region` as a signer would,
    /// with every credential left empty, under the [`Rules::STANDARD`].
    ///
    /// # Errors
    ///
    /// [`Error::Name`] when the region or the service is not named as AWS
    /// names one, as [`Signer::new`] refuses it.
    pub fn new(region: &str, service: &str) -> Result<Self, Error> {
        let region = named(region)?.to_owned();
        Ok(keyless(region, named(service)?.to_owned()))
    }

    /// The same, under `rules`.
    #[must_use]
    pub fn with_rules(self, rules: Rules) -> Self {
        Self(self.0.with_rules(rules))
    }

    /// The same, writing the session token temporary credentials carry,
    /// empty, where the rules put it.
    #[must_use]
    pub fn with_session_token(mut self) -> Self {
        self.0.keys.session_token = Some(Secret::new(String::new()));
        self
    }

    /// The region it writes for.
    #[must_use]
    pub fn region(&self) -> &str {
        self.0.region()
    }

    /// The service it writes for.
    #[must_use]
    pub fn service(&self) -> &str {
        self.0.service()
    }

    /// The rules it writes under.
    #[must_use]
    pub const fn rules(&self) -> Rules {
        self.0.rules()
    }

    /// Whether it writes a session token, as temporary credentials carry
    /// one.
    #[must_use]
    pub const fn has_session_token(&self) -> bool {
        self.0.keys.session_token.is_some()
    }

    /// `request` as [`Signer::sign`] writes it at `now`, with every
    /// credential left empty.
    ///
    /// The headers are those a signer writes, each in its place: the time,
    /// the hash of the body where the rules send it, the session token
    /// where there is one, empty, and the `Authorization`, whose key's id
    /// and signature are empty and whose scope and signed headers are as
    /// they would be.
    ///
    /// # Errors
    ///
    /// As [`Signer::sign`].
    pub fn preview(&self, request: &Request, now: Timestamp) -> Result<Preview, Error> {
        let written = self.0.signed(request.clone(), now, Keys::Emptied)?;
        Ok(Preview::of(&written))
    }

    /// `request`'s URL as [`Signer::presign`] writes it at `now`, with
    /// every credential left empty: the key's id in `X-Amz-Credential`,
    /// the session token where there is one, and `X-Amz-Signature`, each
    /// with nothing after its `=`.
    ///
    /// # Errors
    ///
    /// As [`Signer::presign`].
    pub fn presigned_preview(
        &self,
        request: &Request,
        now: Timestamp,
        presign: Presign,
    ) -> Result<Preview, Error> {
        let written = self
            .0
            .presigned(request.clone(), now, presign, Keys::Emptied)?;
        Ok(Preview::of(&written))
    }
}

/// What it writes for, and nothing of a credential, as it holds none.
impl fmt::Debug for Unkeyed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unkeyed")
            .field("region", &self.0.region)
            .field("service", &self.0.service)
            .field("rules", &self.0.rules)
            .field("session_token", &self.has_session_token())
            .finish()
    }
}

impl Signer {
    /// The same signer with no keys, which writes its requests with every
    /// credential left empty: for a preview of what it sends, in the form
    /// it sends it, a session token among it where its credentials carry
    /// one.
    #[must_use]
    pub fn unkeyed(&self) -> Unkeyed {
        let unkeyed = keyless(self.region.clone(), self.service.clone()).with_rules(self.rules);
        if self.keys.session_token.is_some() {
            unkeyed.with_session_token()
        } else {
            unkeyed
        }
    }
}

/// What writes for `service` in `region` with every credential empty,
/// under the [`Rules::STANDARD`]: the keys are never asked, and are there
/// only as a signer holds them.
fn keyless(region: String, service: String) -> Unkeyed {
    Unkeyed(Signer {
        keys: Credentials::new(Secret::new(String::new()), Secret::new(String::new())),
        token: None,
        region,
        service,
        rules: Rules::STANDARD,
    })
}

/// A request as a [`Signer`] writes it, with every credential left empty:
/// for a caller that shows what it would send, as a dry run does, holding
/// no keys or not showing them. [`Unkeyed`] writes one.
///
/// Each credential is written as nothing in its place: the key's id in
/// `Authorization` or `X-Amz-Credential`, the session token, and the
/// signature. So is any secret the request held, in its URL or a header:
/// it holds none, and is shown as it is. Everything else is as the signed
/// request has it, header by header, so `Authorization` shows its form,
/// its scope and the headers it signs.
///
/// The body is left out: a signer writes nothing in it, only its hash
/// where the rules send one, and the caller holds it, a secret where it is
/// sealed.
///
/// It is no [`Request`], and nothing here makes one of it, so no client
/// sends it.
///
/// ```compile_fail
/// use lunarlight_aws::Unkeyed;
/// use lunarlight_http::{Method, Request};
///
/// let request = Request::new(Method::Get, "https://iam.amazonaws.com/".into());
/// let preview = Unkeyed::new("us-east-1", "iam")?.preview(&request, "2015-08-30T12:36:00Z".parse()?)?;
/// let request: Request = preview.into();
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    method: Method,
    url: String,
    headers: Vec<(String, String)>,
}

impl Preview {
    /// What `request` writes, each secret it holds written as nothing.
    fn of(request: &Request) -> Self {
        Self {
            method: request.method,
            url: emptied(&request.url),
            headers: request
                .headers
                .iter()
                .map(|(name, value)| (name.clone(), emptied(value)))
                .collect(),
        }
    }

    /// Its method, the request's.
    #[must_use]
    pub const fn method(&self) -> Method {
        self.method
    }

    /// Its URL: the request's, or presigned, with each credential in its
    /// query empty.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Its headers, each name with its value, in the order the signed
    /// request has them.
    #[must_use]
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }
}

/// `text` with each of its secrets written as nothing.
fn emptied(text: &SecretText) -> String {
    text.segments()
        .iter()
        .filter_map(|segment| match segment {
            Segment::Plain(plain) => Some(plain.as_str()),
            Segment::Secret(_) => None,
        })
        .collect()
}

#[cfg(test)]
mod tests;
