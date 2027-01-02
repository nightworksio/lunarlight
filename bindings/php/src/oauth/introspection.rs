//! `Lunarlight\OAuth\Introspector`, an API asking its issuer whether a
//! token it was handed is one it accepts (RFC 7662), its answers kept for a
//! moment, over the crate's.

use std::time::Duration;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::access::refused;
use super::sending::sending;
use super::{AccessToken, Client, OAuthError, seconds};
use crate::at::At;
use crate::polled::at_once;
use crate::secret::Secret;
use crate::time::told;

/// What an `Introspector` is made of, made again into the crate's own for
/// each change, as `ProviderKeys` is, since the crate's keeps its answers
/// and cannot be copied.
#[derive(Clone)]
struct Asking {
    endpoint: String,
    client: lunarlight_oauth::Client,
    allowing_http: bool,
    issuer: Option<String>,
    audiences: Vec<String>,
    prefixes: Vec<String>,
    leeway: Option<Duration>,
    keep: Option<Duration>,
    keep_refused: Option<Duration>,
}

impl Asking {
    /// The crate's introspector of this recipe, with nothing kept yet.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_url` where the endpoint is not one a
    /// credential may be sent to.
    fn made(&self) -> Result<lunarlight_oauth::Introspector, PhpException> {
        let (endpoint, client) = (self.endpoint.as_str(), self.client.clone());
        let made = if self.allowing_http {
            lunarlight_oauth::Introspector::new_allowing_http(endpoint, client)
        } else {
            lunarlight_oauth::Introspector::new(endpoint, client)
        };
        let mut made = made.map_err(OAuthError::thrown)?;
        if let Some(issuer) = &self.issuer {
            made = made.issuer(issuer);
        }
        for audience in &self.audiences {
            made = made.audience(audience);
        }
        for prefix in &self.prefixes {
            made = made.prefix(prefix);
        }
        if let Some(leeway) = self.leeway {
            made = made.leeway(leeway);
        }
        if let Some(keep) = self.keep {
            made = made.keep(keep);
        }
        if let Some(keep) = self.keep_refused {
            made = made.keep_refused(keep);
        }
        Ok(made)
    }
}

/// The tokens an introspection endpoint answers for, asked as a client of
/// the API's own. An answer is kept for `KEEP` seconds, and one that
/// refuses a token for `REFUSED`, at most `MOST_KEPT` and `MOST_REFUSED` of
/// them, so a token sent with each request asks the issuer once for a
/// while. Its answers are kept for this object alone, and its builders
/// answer one with nothing kept. Its client's secret is a `Secret`, which no
/// printing shows.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Introspector")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Introspector {
    asking: Asking,
    introspector: lunarlight_oauth::Introspector,
}

impl Introspector {
    /// The introspector of `asking`.
    ///
    /// # Errors
    ///
    /// As `Asking::made`.
    fn of(asking: Asking) -> Result<Self, PhpException> {
        Ok(Self {
            introspector: asking.made()?,
            asking,
        })
    }

    /// The same introspector, with `change` made to what it asks.
    ///
    /// # Errors
    ///
    /// As `Asking::made`.
    fn changed(&self, change: impl FnOnce(&mut Asking)) -> Result<Self, PhpException> {
        let mut asking = self.asking.clone();
        change(&mut asking);
        Self::of(asking)
    }

    /// The introspector of `endpoint` as `client`, plain `http` to any
    /// host where `allowing_http` says.
    ///
    /// # Errors
    ///
    /// As `Asking::made`.
    fn at(endpoint: &str, client: &Client, allowing_http: bool) -> Result<Self, PhpException> {
        Self::of(Asking {
            endpoint: endpoint.to_owned(),
            client: client.0.clone(),
            allowing_http,
            issuer: None,
            audiences: Vec::new(),
            prefixes: Vec::new(),
            leeway: None,
            keep: None,
            keep_refused: None,
        })
    }
}

#[php_impl]
impl Introspector {
    /// How many seconds the clock of the issuer may be off by, by default.
    const LEEWAY: u64 = lunarlight_oauth::Introspector::LEEWAY.as_secs();

    /// How many seconds an answer is kept, by default.
    const KEEP: u64 = lunarlight_oauth::Introspector::KEEP.as_secs();

    /// The most seconds an answer is kept, whatever is asked.
    const LONGEST: u64 = lunarlight_oauth::Introspector::LONGEST.as_secs();

    /// The most answers kept at once.
    const MOST_KEPT: usize = lunarlight_oauth::Introspector::MOST_KEPT;

    /// How many seconds an answer that refuses a token is kept, by default,
    /// and at most.
    const REFUSED: u64 = lunarlight_oauth::Introspector::REFUSED.as_secs();

    /// The most answers that refuse a token kept at once.
    const MOST_REFUSED: usize = lunarlight_oauth::Introspector::MOST_REFUSED;

    /// The tokens the introspection endpoint `endpoint` answers for, asked
    /// as `client`: the `introspection_endpoint` of the issuer's
    /// `Metadata`, where it names one.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_url` where `endpoint` is not one a
    /// credential may be sent to.
    pub fn __construct(endpoint: &str, client: &Client) -> Result<Self, PhpException> {
        Self::at(endpoint, client, false)
    }

    /// The same, of an endpoint that may be plain `http` to any host, as
    /// `Grant::allowingHttp()` says, since the token and the client's proof
    /// can then be read on the way.
    ///
    /// # Errors
    ///
    /// As the constructor's, but for plain `http`.
    pub fn new_allowing_http(endpoint: &str, client: &Client) -> Result<Self, PhpException> {
        Self::at(endpoint, client, true)
    }

    /// The same introspector, taking a token only where the answer names
    /// `issuer` as its `iss`.
    ///
    /// # Errors
    ///
    /// None the issuer makes: the endpoint was read already.
    pub fn issuer(&self, issuer: &str) -> Result<Self, PhpException> {
        let issuer = issuer.to_owned();
        self.changed(|asking| asking.issuer = Some(issuer))
    }

    /// The same introspector, taking a token only where the answer names
    /// `audience` in its `aud`, or another that was named so.
    ///
    /// # Errors
    ///
    /// None the audience makes.
    pub fn audience(&self, audience: &str) -> Result<Self, PhpException> {
        let audience = audience.to_owned();
        self.changed(|asking| asking.audiences.push(audience))
    }

    /// The same introspector, taking a token only where it starts with
    /// `prefix`, or another that was named so: any other is `malformed`,
    /// and nobody is asked after it.
    ///
    /// # Errors
    ///
    /// None the prefix makes.
    pub fn prefix(&self, prefix: &str) -> Result<Self, PhpException> {
        let prefix = prefix.to_owned();
        self.changed(|asking| asking.prefixes.push(prefix))
    }

    /// The same introspector, reading an answer with `leeway` seconds
    /// either side of its times.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn leeway(&self, leeway: i64) -> Result<Self, PhpException> {
        let leeway = seconds(leeway)?;
        self.changed(|asking| asking.leeway = Some(leeway))
    }

    /// The same introspector, keeping an answer for `keep` seconds, and
    /// never longer than `LONGEST`; with none, the issuer is asked each
    /// time.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn keep(&self, keep: i64) -> Result<Self, PhpException> {
        let keep = seconds(keep)?;
        self.changed(|asking| asking.keep = Some(keep))
    }

    /// The same introspector, keeping an answer that refuses a token for
    /// `keep` seconds, and never longer than `REFUSED`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn keep_refused(&self, keep: i64) -> Result<Self, PhpException> {
        let keep = seconds(keep)?;
        self.changed(|asking| asking.keep_refused = Some(keep))
    }

    /// The access token `presented`, what the request's `Authorization`
    /// carries after `Bearer`, where its issuer says it is one the API
    /// accepts, at the time `clock` tells, or PHP's own where it is left
    /// out: from a kept answer, or asked after through `send`, a callable
    /// that takes a `Lunarlight\Http\Request` and answers its
    /// `Lunarlight\Http\Response`.
    ///
    /// # Errors
    ///
    /// A `Refused` of `malformed` where it is no bearer token, longer than
    /// 16 KiB, or starts as none of the issuer's does; of `inactive`; of
    /// `bound` and `wrong_type` where the answer's `token_type` is `DPoP`
    /// or other than `Bearer`; of `wrong_issuer`, `wrong_audience`,
    /// `expired` and `not_yet_valid`; and of `unchecked` where the issuer
    /// did not answer, refused the API's own credentials, answered another
    /// status than success or what RFC 7662 does not write, with the
    /// `OAuthError` why as its `$unchecked` and what `send` threw before
    /// that. A `TypeError` where `send` is no callable or answered no
    /// `Response`, or the clock is of another type, and a `ValueError`
    /// where `presented` is not UTF-8.
    #[php(sensitive(presented))]
    pub fn check(
        &self,
        send: &Zval,
        presented: &Secret,
        clock: Option<&Zval>,
    ) -> Result<AccessToken, PhpException> {
        let (presented, at) = (presented.text()?, At(told(clock)?));
        let checked = sending(
            send,
            |sent| {
                let checked = async {
                    let checked = self.introspector.check(sent, &at, presented.expose()).await;
                    checked.map_err(Some)
                };
                at_once(checked, None)
            },
            refused,
        );
        checked.map(AccessToken)
    }
}
