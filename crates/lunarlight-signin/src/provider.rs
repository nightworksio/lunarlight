//! Sign-in by OAuth and `OpenID` Connect, through `lunarlight-oauth`, with
//! the ID token checked by `lunarlight-openid`.
//!
//! A sign-in sends the browser to the provider with a state, the challenge
//! of a PKCE verifier and, for `OpenID` Connect, a nonce, and keeps all
//! three in the store under a token the browser's cookie names, never in
//! the browser. When the browser comes back, the flow its cookie names is
//! taken, so it is answered once; the state it came back with is held to
//! the one kept; the code is exchanged with the verifier; and the ID token
//! is held to the nonce kept, as to the rules the application states. A
//! replayed answer finds its flow taken, and one sent to another browser
//! finds none at all.

use std::fmt;
use std::time::Duration;

use http::header::LOCATION;
use http::{HeaderMap, HeaderValue, Response, StatusCode, Uri};
use lunarlight_clock::Clock;
use lunarlight_crypto::{JwkSet, Verifier};
use lunarlight_http::{Http, SetCookie};
use lunarlight_json::New;
use lunarlight_oauth as oauth;
use lunarlight_openid::{IdToken, Rules, TokenError};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_store::{Current, Kv, Limit, Rate};
use lunarlight_token::Token;

use crate::cookie;
use crate::flow::Flow;
use crate::kept::Record;
use crate::kind;
use crate::limited;
use crate::refused::{SignInRefusal, exchanged};

mod user_info;

pub use user_info::UserInfo;

/// The cookie that names a sign-in in the browser unless the application
/// names another.
pub const SIGN_IN_COOKIE: &str = "__Host-sign-in";

/// What a refusal of a sign-in's flow cookie names.
const FLOW: &str = "flow's cookie";

/// The refusal of an authorization endpoint no sign-in can be sent to.
const UNADDRESSED: SignInRefusal = SignInRefusal::Setting {
    what: "provider's authorization endpoint",
};

/// What an ID token was issued with, where a sign-in has them: the nonce it
/// was begun with and the code it came back with.
pub(crate) type Issued = (Option<Secret<String>>, Option<Secret<String>>);

/// A provider a person signs in at: the client the application is to it,
/// its endpoints, the address it sends the browser back to, and, for
/// `OpenID` Connect, the rules its ID tokens are held to.
///
/// It is settings and nothing else: what a sign-in needs between its two
/// requests, and the count each client is held to, are in the store. So one
/// may be made for the whole program or anew for each request, which copies
/// a few short texts, and a sign-in begun at one is finished at another that
/// keeps its sign-ins below the same [`prefix`](Self::prefix) and under the
/// same [`cookie`](Self::cookie).
///
/// An application that keeps a provider's metadata fresh, as
/// [`oauth::ProviderMetadata`] does, makes one from the metadata it is
/// answered for each sign-in, and so follows an endpoint the provider moves.
/// The provider's keys are the one thing that is not made anew: a
/// [`oauth::ProviderKeys`] holds what it fetched, so it is kept for the
/// program, and another is made only where the metadata names another
/// `jwks_uri`.
///
/// ```
/// use lunarlight_oauth::{Client, Error, Metadata};
/// use lunarlight_openid::Rules;
/// use lunarlight_signin::Provider;
///
/// /// The provider `metadata` describes, for one sign-in.
/// fn provider(client: &Client, metadata: &Metadata) -> Result<Provider, Error> {
///     let needed = |endpoint: Option<&str>| {
///         endpoint.map(str::to_owned).ok_or(lunarlight_oauth::Reason::Malformed)
///     };
///     let authorization = needed(metadata.authorization_endpoint())?;
///     let token = needed(metadata.token_endpoint())?;
///     let back = "https://notes.example/signed-in";
///     Ok(Provider::new(client.clone(), &authorization, &token, back)
///         .openid(Rules::new(metadata.issuer(), "notes")))
/// }
/// ```
#[derive(Clone)]
pub struct Provider {
    pub(crate) client: oauth::Client,
    pub(crate) authorization_endpoint: String,
    pub(crate) token_endpoint: String,
    pub(crate) redirect_uri: String,
    pub(crate) scope: Option<String>,
    pub(crate) rules: Option<Rules>,
    issuer: Option<String>,
    revocation_endpoint: Option<String>,
    pub(crate) device_endpoint: Option<String>,
    user_info: Option<user_info::Asked>,
    clients: Limit,
    limits: Vec<String>,
    pub(crate) flow: Flow,
    pub(crate) device_flow: Flow,
}

/// Its client, its endpoints, each under the part it plays in a sign-in,
/// and its settings: the client shows itself as it does.
impl fmt::Debug for Provider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Provider")
            .field("client", &self.client)
            .field("authorization", &self.authorization_endpoint)
            .field("exchange", &self.token_endpoint)
            .field("redirect_uri", &self.redirect_uri)
            .field("scope", &self.scope)
            .field("rules", &self.rules)
            .field("issuer", &self.issuer)
            .field("revocation", &self.revocation_endpoint)
            .field("device_authorization", &self.device_endpoint)
            .field("user_info", &self.user_info)
            .field("clients", &self.clients)
            .field("limits", &self.limits)
            .field("flow", &self.flow)
            .field("device_flow", &self.device_flow)
            .finish()
    }
}

impl Provider {
    /// The provider whose authorization endpoint is
    /// `authorization_endpoint` and token endpoint `token_endpoint`, which
    /// knows the application as `client`, and sends the browser back to
    /// `redirect_uri`.
    ///
    /// Each endpoint is `https`, or `http` to this machine, as
    /// `lunarlight-oauth` sends a credential nowhere else.
    ///
    /// Each client is let twenty sign-ins begun at once and one more every
    /// six seconds, as [`clients`](Self::clients) says.
    #[must_use]
    pub fn new(
        client: oauth::Client,
        authorization_endpoint: &str,
        token_endpoint: &str,
        redirect_uri: &str,
    ) -> Self {
        Self {
            client,
            authorization_endpoint: authorization_endpoint.to_owned(),
            token_endpoint: token_endpoint.to_owned(),
            redirect_uri: redirect_uri.to_owned(),
            scope: None,
            rules: None,
            issuer: None,
            revocation_endpoint: None,
            device_endpoint: None,
            user_info: None,
            clients: Limit::new(
                "sign-in-client",
                Rate::every(Duration::from_secs(6)).burst(20),
            ),
            limits: limited::below(crate::PREFIX),
            flow: Flow::new(SIGN_IN_COOKIE, kind::PROVIDER),
            device_flow: Flow::new(crate::device::DEVICE_COOKIE, kind::DEVICE),
        }
    }

    /// It, asking for `scope`: the scopes, joined by spaces.
    #[must_use]
    pub fn scope(self, scope: &str) -> Self {
        Self {
            scope: Some(scope.to_owned()),
            ..self
        }
    }

    /// It, as an `OpenID` provider: a sign-in asks for the scope `openid`
    /// beside the others and sends a nonce, and its answer is taken only
    /// with an ID token that `rules` take, which carries that nonce and
    /// names the access token and the code it came with, where it names
    /// them.
    #[must_use]
    pub fn openid(self, rules: Rules) -> Self {
        Self {
            rules: Some(rules),
            ..self
        }
    }

    /// It, taking a browser's answer only where it names `issuer` as the
    /// provider that answered (RFC 9207): for a provider that says it
    /// does, which keeps an answer of another provider the application
    /// signs in at from passing for its own.
    #[must_use]
    pub fn issuer(self, issuer: &str) -> Self {
        Self {
            issuer: Some(issuer.to_owned()),
            ..self
        }
    }

    /// It, revoking a token at `endpoint` (RFC 7009).
    #[must_use]
    pub fn revocation(self, endpoint: &str) -> Self {
        Self {
            revocation_endpoint: Some(endpoint.to_owned()),
            ..self
        }
    }

    /// It, signing a person in on a device that has no browser of its own
    /// through the device authorization endpoint `endpoint` (RFC 8628).
    #[must_use]
    pub fn device(self, endpoint: &str) -> Self {
        Self {
            device_endpoint: Some(endpoint.to_owned()),
            ..self
        }
    }

    /// It, as an `OpenID` provider, asking its `UserInfo` endpoint `endpoint`
    /// for `claims` where the ID token lacks one of them (`OpenID` Connect
    /// Core 1.0, section 5.3): for a provider that gives a claim, such as
    /// `email`, there and not in the ID token. Provider metadata names the
    /// endpoint as its `userinfo_endpoint`.
    ///
    /// The endpoint is asked with the access token once the ID token holds,
    /// and its answer is taken only where its `sub` is the ID token's.
    /// [`SignedIn::claim`] reads a claim of the ID token, or of the answer
    /// where the ID token has none. A provider of OAuth alone is never
    /// asked, as it gives no ID token to hold the answer to.
    ///
    /// The endpoint is `https`, or `http` to this machine, as the access
    /// token is sent nowhere else.
    #[must_use]
    pub fn user_info(self, endpoint: &str, claims: &[&str]) -> Self {
        let asked = user_info::Asked {
            endpoint: endpoint.to_owned(),
            claims: claims.iter().map(|&claim| claim.to_owned()).collect(),
        };
        Self {
            user_info: Some(asked),
            ..self
        }
    }

    /// It, naming a sign-in in the browser by the cookie `name`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `name` is not a token.
    pub fn cookie(mut self, name: &str) -> Result<Self, SignInRefusal> {
        self.flow = self.flow.cookie(name)?;
        Ok(self)
    }

    /// It, with a sign-in lasting `lasts` from when it is begun, in place
    /// of [`FLOW_LASTS`](crate::FLOW_LASTS).
    #[must_use]
    pub fn lasts(self, lasts: Duration) -> Self {
        Self {
            flow: self.flow.lasts(lasts),
            ..self
        }
    }

    /// It, each client held to `rate` in the sign-ins it begins, in the
    /// browser and on a device alike.
    ///
    /// Each sign-in begun keeps a record in the store until it is answered
    /// or its sweep, which may be hours after it ran out; so a client that
    /// begins one after another without end would fill the store, and is
    /// held to this.
    #[must_use]
    pub fn clients(self, rate: Rate) -> Self {
        Self {
            clients: limited::rated(&self.clients, rate),
            ..self
        }
    }

    /// It, keeping its sign-ins and its limits below `prefix` in the store.
    #[must_use]
    pub fn prefix(self, prefix: &str) -> Self {
        Self {
            flow: self.flow.prefix(prefix),
            device_flow: self.device_flow.prefix(prefix),
            limits: limited::below(prefix),
            ..self
        }
    }

    /// One more sign-in counted against the limit of `client`, the client
    /// a request's host names, its address or the network it is in, in
    /// `kv` by `clock`: none where it names none.
    ///
    /// It is counted as a [`MagicLinks`](crate::MagicLinks) counts a client,
    /// by the hash of what names it, and a count the store could not keep
    /// lets nothing through.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Throttled`] past the client's limit, and
    /// [`SignInRefusal::Store`] where the store did not answer.
    pub(crate) async fn counted<K, C>(
        &self,
        kv: &K,
        clock: &C,
        client: Option<&str>,
    ) -> Result<(), SignInRefusal>
    where
        K: Kv + ?Sized,
        C: Clock + ?Sized,
    {
        let Some(client) = client else {
            return Ok(());
        };
        let by_client = limited::by_client(client);
        let chain = [(&self.clients, by_client.as_str())];
        limited::held(kv, clock, &self.limits, &chain).await
    }

    /// A sign-in begun for the client `client` names, its address or the
    /// network it is in, where the host names one: its state, its PKCE
    /// verifier and, for `OpenID` Connect, its nonce drawn from `random`
    /// and kept in `kv`; and where to send the browser, with the cookie
    /// that names the sign-in.
    ///
    /// The client is counted against its limit first, as
    /// [`clients`](Self::clients) says, so one past it keeps nothing in the
    /// store. A request whose host names no client is held to no limit.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Throttled`] past the client's limit;
    /// [`SignInRefusal::Setting`] where the client has no id or the
    /// authorization endpoint is not one a credential is sent to,
    /// [`SignInRefusal::Unrandom`] where nothing could be drawn, and
    /// [`SignInRefusal::Store`] where the store did not answer.
    pub async fn begin<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        client: Option<&str>,
    ) -> Result<Redirect, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        self.counted(kv, clock, client).await?;
        let asking = self.asking(random)?;
        let cookie = self.flow.begin(kv, random, clock, asking.kept(), None);
        let cookie = cookie.await?;
        Ok(Redirect {
            url: asking.url,
            cookie,
        })
    }

    /// The sign-in the browser came back to, finished: the flow its cookie
    /// names taken, the state it came back with held to the one kept, the
    /// code exchanged with the verifier at the token endpoint through
    /// `http`, and, for `OpenID` Connect, the ID token checked against
    /// `keys`, the provider's published keys, through `verifier` at the
    /// time `clock` reads.
    ///
    /// The keys are the caller's to fetch and to keep, or
    /// [`finish_kept`](Self::finish_kept) does both.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoFlow`] and [`SignInRefusal::FlowExpired`] where the
    /// browser names no sign-in that stands, answered already among them;
    /// [`SignInRefusal::State`], [`SignInRefusal::Callback`] and
    /// [`SignInRefusal::Denied`] where it came back with another state, an
    /// answer that is none, or the provider's refusal;
    /// [`SignInRefusal::Unreachable`] and [`SignInRefusal::Exchange`] where the
    /// token endpoint answered with no token; [`SignInRefusal::NoIdToken`]
    /// and [`SignInRefusal::IdToken`] where an `OpenID` provider's ID token
    /// is missing or refused; [`SignInRefusal::Unreachable`],
    /// [`SignInRefusal::UserInfo`] and [`SignInRefusal::UserInfoSubject`]
    /// where its `UserInfo` endpoint, asked as
    /// [`user_info`](Self::user_info) says, did not answer, answered with
    /// nothing that is read, or of someone else; and
    /// [`SignInRefusal::Store`] where the store did not answer.
    pub async fn finish<K, H, V, C>(
        &self,
        kv: &K,
        http: &H,
        verifier: &V,
        clock: &C,
        callback: &Callback,
        keys: &JwkSet,
    ) -> Result<SignedIn, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        H: Http + ?Sized,
        V: Verifier,
        C: Clock,
    {
        let (token, issued) = self.redeemed(kv, http, clock, callback).await?;
        let id_token = self
            .identified(verifier, clock, keys, &token, issued)
            .await?;
        let user_info = self.informed(http, &token, id_token.as_ref()).await?;
        Ok(SignedIn {
            token,
            id_token,
            user_info,
            cleared: self.flow.cleared()?,
        })
    }

    /// The same, for an `OpenID` provider whose published keys `keys`
    /// fetches and keeps: the one key the ID token names is taken from the
    /// kept set, or fetched through `http` where that is due or does not
    /// hold it.
    ///
    /// The token is held to the rules it can be held to without a key
    /// first, its issuer, its audience and its times, so the provider is
    /// asked for the key of no token that could not pass. `keys` is made
    /// once from the provider's metadata and shared by every sign-in at it,
    /// as [`oauth::ProviderKeys`] says; the application holds it beside the
    /// provider.
    ///
    /// # Errors
    ///
    /// As [`finish`](Self::finish) says; [`SignInRefusal::IdToken`] for a
    /// token that names a key the provider does not publish, or one that is
    /// not for its algorithm; and, where the keys could not be fetched and
    /// none kept is the token's, [`SignInRefusal::Unreachable`] where nothing
    /// answered and [`SignInRefusal::Keys`] where the answer gave no key set.
    pub async fn finish_kept<K, H, V, C>(
        &self,
        kv: &K,
        http: &H,
        verifier: &V,
        clock: &C,
        callback: &Callback,
        keys: &oauth::ProviderKeys,
    ) -> Result<SignedIn, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        H: Http + ?Sized,
        V: Verifier,
        C: Clock,
    {
        let (token, issued) = self.redeemed(kv, http, clock, callback).await?;
        let published = self.published(http, clock, &token, keys).await?;
        let id_token = self
            .identified(verifier, clock, &published, &token, issued)
            .await?;
        let user_info = self.informed(http, &token, id_token.as_ref()).await?;
        Ok(SignedIn {
            token,
            id_token,
            user_info,
            cleared: self.flow.cleared()?,
        })
    }

    /// The token the code `callback` came back with is redeemed for, its
    /// flow taken and its state held to the one kept; and what its ID token
    /// was issued with, the nonce and the code.
    async fn redeemed<K, H, C>(
        &self,
        kv: &K,
        http: &H,
        clock: &C,
        callback: &Callback,
    ) -> Result<(oauth::Token, Issued), SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        H: Http + ?Sized,
        C: Clock,
    {
        let flow = self.flow.take(kv, clock, &callback.headers).await?;
        self.answered(http, callback, &flow).await
    }

    /// What a sign-in asks the provider for and keeps until the browser comes
    /// back, each drawn from `random`.
    ///
    /// # Errors
    ///
    /// As [`begin`](Self::begin) says, but for the store's.
    pub(crate) fn asking<R: Random + ?Sized>(&self, random: &R) -> Result<Asking, SignInRefusal> {
        let unrandom = |_| SignInRefusal::Unrandom;
        let client_id = self.client.id().ok_or(SignInRefusal::Setting {
            what: "provider's client",
        })?;
        let state = oauth::State::drawn(random).map_err(unrandom)?;
        let verifier = oauth::Verifier::drawn(random).map_err(unrandom)?;
        let nonce = Token::random(random).map_err(|_| SignInRefusal::Unrandom)?;
        let mut asked = oauth::Authorization::new(client_id, &state, &verifier)
            .redirect_uri(&self.redirect_uri);
        if let Some(scope) = self.asked_scope() {
            asked = asked.scope(&scope);
        }
        if self.rules.is_some() {
            asked = asked.with("nonce", nonce.expose());
        }
        let url = asked
            .url(&self.authorization_endpoint)
            .map_err(|_| UNADDRESSED)?;
        Ok(Asking {
            url,
            state,
            verifier,
            nonce,
        })
    }

    /// The token the code `callback` came back with is redeemed for, its
    /// state held to the one `flow`, the record of its sign-in, kept; and
    /// what its ID token was issued with.
    ///
    /// # Errors
    ///
    /// As [`finish`](Self::finish) says, but for the store's.
    pub(crate) async fn answered<H: Http + ?Sized>(
        &self,
        http: &H,
        callback: &Callback,
        flow: &Secret<String>,
    ) -> Result<(oauth::Token, Issued), SignInRefusal> {
        let record = Record::read(flow.expose()).ok_or(SignInRefusal::NoFlow)?;
        let kept = |name: &str| {
            record
                .text(name)
                .map(|text| Secret::new(text.to_owned()))
                .ok_or(SignInRefusal::NoFlow)
        };
        let state = oauth::State::new(kept("state")?).map_err(|_| SignInRefusal::NoFlow)?;
        let pkce = oauth::Verifier::new(kept("verifier")?).map_err(|_| SignInRefusal::NoFlow)?;
        let nonce = kept("nonce")?;
        let code = oauth::callback(callback.target.expose(), &state, self.issuer.as_deref())
            .map_err(|error| called(&error))?;
        let grant = oauth::Grant::authorization_code(
            code.clone(),
            Some(self.redirect_uri.as_str()),
            Some(&pkce),
        );
        let token = self.exchange(http, &grant).await?;
        Ok((token, (Some(nonce), Some(code))))
    }

    /// The set of the one key of `keys` the ID token of `token` is checked
    /// with, which is held to the rules first as far as that needs no key.
    /// A set of none for a provider of OAuth alone and for a token with no
    /// ID token, neither of which a key is asked for.
    pub(crate) async fn published<H: Http + ?Sized, C: Clock>(
        &self,
        http: &H,
        clock: &C,
        token: &oauth::Token,
        keys: &oauth::ProviderKeys,
    ) -> Result<JwkSet, SignInRefusal> {
        let (Some(rules), Some(id_token)) = (&self.rules, token.id_token()) else {
            return Ok(JwkSet::default());
        };
        rules
            .screen(id_token.expose(), clock)
            .map_err(|refused| SignInRefusal::IdToken { refused })?;
        keys.key_of(http, clock, id_token.expose())
            .await
            .map_err(|error| unpublished(&error))
    }

    /// What the provider's `UserInfo` endpoint says of the subject of
    /// `id_token`, asked through `http` with the access token of `token`,
    /// where the provider asks it and the ID token lacks a claim it asks
    /// for; none otherwise.
    pub(crate) async fn informed<H: Http + ?Sized>(
        &self,
        http: &H,
        token: &oauth::Token,
        id_token: Option<&IdToken>,
    ) -> Result<Option<UserInfo>, SignInRefusal> {
        let (Some(asked), Some(id_token)) = (&self.user_info, id_token) else {
            return Ok(None);
        };
        if !asked.lacked_by(id_token) {
            return Ok(None);
        }
        asked
            .ask(http, token.access_token(), id_token)
            .await
            .map(Some)
    }

    /// `token` revoked at the provider's revocation endpoint through
    /// `http`, once the application has no more use for it: the refresh
    /// token it kept, as the person signs out. `hint` names what it is,
    /// `refresh_token` or `access_token`, where the provider asks.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where no revocation endpoint is named or
    /// it is not one a credential is sent to, [`SignInRefusal::Unreachable`]
    /// where nothing answered, and [`SignInRefusal::Exchange`] where the
    /// provider refused.
    pub async fn revoke<H: Http + ?Sized>(
        &self,
        http: &H,
        token: &Secret<String>,
        hint: Option<&str>,
    ) -> Result<(), SignInRefusal> {
        let setting = || SignInRefusal::Setting {
            what: "provider's revocation endpoint",
        };
        let endpoint = self.revocation_endpoint.as_deref().ok_or_else(setting)?;
        let mut revocation = oauth::Revocation::new(token.clone());
        if let Some(hint) = hint {
            revocation = revocation.token_type_hint(hint);
        }
        let request = revocation
            .request(endpoint, &self.client)
            .map_err(|_| setting())?;
        let response = http
            .send(request)
            .await
            .map_err(|_| SignInRefusal::Unreachable)?;
        oauth::Revocation::read(response).map_err(|error| exchanged(&error))
    }

    /// The scope a sign-in asks for: the application's, with `openid`
    /// before it for an `OpenID` provider where it does not name it.
    pub(crate) fn asked_scope(&self) -> Option<String> {
        let scope = self.scope.as_deref().unwrap_or_default();
        let named = scope.split(' ').any(|asked| asked == "openid");
        match (self.rules.is_some() && !named, scope.is_empty()) {
            (true, true) => Some("openid".to_owned()),
            (true, false) => Some(format!("openid {scope}")),
            (false, true) => None,
            (false, false) => Some(scope.to_owned()),
        }
    }

    /// The token the token endpoint answers `grant` with, through `http`.
    pub(crate) async fn exchange<H: Http + ?Sized>(
        &self,
        http: &H,
        grant: &oauth::Grant,
    ) -> Result<oauth::Token, SignInRefusal> {
        let response = self.sent(http, grant).await?;
        oauth::Token::read(response).map_err(|error| exchanged(&error))
    }

    /// The token endpoint's answer to `grant`, through `http`.
    pub(crate) async fn sent<H: Http + ?Sized>(
        &self,
        http: &H,
        grant: &oauth::Grant,
    ) -> Result<lunarlight_http::Response, SignInRefusal> {
        let request = grant
            .request(&self.token_endpoint, &self.client)
            .map_err(|_| SignInRefusal::Setting {
                what: "provider's token endpoint",
            })?;
        http.send(request)
            .await
            .map_err(|_| SignInRefusal::Unreachable)
    }

    /// The ID token `token` came with, checked, for an `OpenID` provider:
    /// held to the rules, to `nonce` and `code` where they are given, and
    /// to the access token it came with. None for a provider of OAuth
    /// alone.
    pub(crate) async fn identified<V: Verifier, C: Clock>(
        &self,
        verifier: &V,
        clock: &C,
        keys: &JwkSet,
        token: &oauth::Token,
        (nonce, code): Issued,
    ) -> Result<Option<IdToken>, SignInRefusal> {
        let Some(rules) = &self.rules else {
            return Ok(None);
        };
        let id_token = token.id_token().ok_or(SignInRefusal::NoIdToken)?;
        let mut rules = rules.clone().access_token(token.access_token().clone());
        if let Some(nonce) = nonce {
            rules = rules.nonce(nonce);
        }
        if let Some(code) = code {
            rules = rules.code(code);
        }
        rules
            .check(verifier, id_token.expose(), keys, clock)
            .await
            .map(Some)
            .map_err(|refused| SignInRefusal::IdToken { refused })
    }
}

/// What a sign-in sends the browser on with, and what is kept of it until the
/// browser comes back.
pub(crate) struct Asking {
    pub(crate) url: Secret<String>,
    state: oauth::State,
    verifier: oauth::Verifier,
    nonce: Token,
}

impl Asking {
    /// The members of its record, as [`Provider::answered`] reads them.
    pub(crate) fn kept(&self) -> Vec<(&'static str, New<'_>)> {
        let held: [&str; 3] = [
            self.state.secret().expose(),
            self.verifier.secret().expose(),
            self.nonce.expose(),
        ];
        ["state", "verifier", "nonce"]
            .into_iter()
            .zip(held.map(New::String))
            .collect()
    }
}

/// The refusal of a sign-in whose ID token's key was not had: the token's
/// own where the provider publishes no key it may be checked with, and the
/// provider's where its keys could not be read.
fn unpublished(error: &oauth::Error) -> SignInRefusal {
    match error.reason() {
        oauth::Reason::UnknownKey => SignInRefusal::IdToken {
            refused: TokenError::UnknownKey,
        },
        oauth::Reason::UnfitKey => SignInRefusal::IdToken {
            refused: TokenError::UnfitKey,
        },
        oauth::Reason::Unanswered => SignInRefusal::Unreachable,
        reason => SignInRefusal::Keys {
            reason,
            code: error.code().map(str::to_owned),
        },
    }
}

/// The refusal of a browser's answer that `lunarlight-oauth` refused.
fn called(error: &oauth::Error) -> SignInRefusal {
    match error.reason() {
        oauth::Reason::State => SignInRefusal::State,
        oauth::Reason::Refused => SignInRefusal::Denied {
            code: error.code().map(str::to_owned),
        },
        reason => SignInRefusal::Callback { reason },
    }
}

/// Where to send the browser to sign in, and the cookie that names the
/// sign-in in it.
///
/// It is answered as [`response`](Self::response) writes it, a `303` to
/// the provider that sets the cookie. Its `Debug` shows neither the address, which holds the state,
/// nor the cookie's value.
pub struct Redirect {
    pub(crate) url: Secret<String>,
    pub(crate) cookie: SetCookie,
}

impl Redirect {
    /// Where the browser is sent: the provider's authorization endpoint,
    /// with the sign-in's parameters.
    #[must_use]
    pub const fn url(&self) -> &Secret<String> {
        &self.url
    }

    /// The cookie that names the sign-in.
    #[must_use]
    pub const fn cookie(&self) -> &SetCookie {
        &self.cookie
    }

    /// The answer that sends the browser on: `303 See Other` to the
    /// address with no body, setting the cookie, each header marked
    /// sensitive.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where the address or the cookie cannot be
    /// written as a header's value, which none [`Provider::begin`] made
    /// is: the address is of visible ASCII alone.
    pub fn response(&self) -> Result<Response<Vec<u8>>, SignInRefusal> {
        let mut location = HeaderValue::from_str(self.url.expose()).map_err(|_| UNADDRESSED)?;
        location.set_sensitive(true);
        let mut response = Response::new(Vec::new());
        *response.status_mut() = StatusCode::SEE_OTHER;
        response.headers_mut().insert(LOCATION, location);
        cookie::set(&mut response, &self.cookie, FLOW)?;
        Ok(response)
    }
}

impl fmt::Debug for Redirect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Redirect")
            .field("url", &self.url)
            .field("cookie", &self.cookie)
            .finish()
    }
}

/// What a browser came back from the provider with: the target it asked
/// for, which holds the code and the state, and its headers, which carry
/// the sign-in's cookie. Its `Debug` shows neither.
#[derive(Clone, PartialEq, Eq)]
pub struct Callback {
    target: Secret<String>,
    pub(crate) headers: HeaderMap,
}

impl Callback {
    /// What a request for `target` with `headers` came back with.
    #[must_use]
    pub fn new(target: &Uri, headers: &HeaderMap) -> Self {
        let target = target
            .path_and_query()
            .map_or_else(|| target.to_string(), ToString::to_string);
        Self {
            target: Secret::new(target),
            headers: headers.clone(),
        }
    }
}

impl fmt::Debug for Callback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Callback").finish_non_exhaustive()
    }
}

/// A sign-in finished: the provider's tokens, the ID token checked where
/// the provider is an `OpenID` one, and the cookie that takes the
/// sign-in's name away from the browser.
///
/// Whom the person is, as the application's account, is the application's
/// to find from the ID token's issuer and subject. It hands the account to
/// [`Sessions::proving`](crate::Sessions::proving), whose
/// [`held`](crate::Proving::held) says that the provider vouched for them,
/// and begins their session with
/// [`Sessions::start`](crate::Sessions::start), or, where an account may have
/// a second factor, hands them to
/// [`SecondFactor::begin`](crate::SecondFactor::begin). Its
/// `Debug` shows the ID token's issuer and nothing of whom.
#[derive(Clone)]
pub struct SignedIn {
    pub(crate) token: oauth::Token,
    pub(crate) id_token: Option<IdToken>,
    pub(crate) user_info: Option<UserInfo>,
    pub(crate) cleared: SetCookie,
}

impl SignedIn {
    /// The provider's tokens: the access token, and a refresh token where
    /// it gave one.
    #[must_use]
    pub const fn token(&self) -> &oauth::Token {
        &self.token
    }

    /// The ID token, checked; none for a provider of OAuth alone.
    #[must_use]
    pub const fn id_token(&self) -> Option<&IdToken> {
        self.id_token.as_ref()
    }

    /// Whom the ID token is about, unique within its issuer.
    #[must_use]
    pub fn subject(&self) -> Option<&str> {
        self.id_token.as_ref().and_then(IdToken::subject)
    }

    /// What the provider's `UserInfo` endpoint said of the same person,
    /// where [`Provider::user_info`] asked it: none where the ID token held
    /// every claim asked for, and for a provider that is not told to ask.
    #[must_use]
    pub const fn user_info(&self) -> Option<&UserInfo> {
        self.user_info.as_ref()
    }

    /// The claim `name` of the ID token, or, where it has none, of what the
    /// `UserInfo` endpoint said, read as text as [`IdToken::claim`] reads
    /// one. The ID token's comes first: it is signed, and the answer is not.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<String> {
        let id_token = self.id_token.as_ref()?;
        id_token.claim(name).or_else(|| {
            self.user_info
                .as_ref()
                .and_then(|info| info.claim(name))
                .map(str::to_owned)
        })
    }

    /// The cookie that takes the sign-in's name away from the browser,
    /// which the answer sets beside the session's.
    #[must_use]
    pub const fn cleared(&self) -> &SetCookie {
        &self.cleared
    }
}

impl fmt::Debug for SignedIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignedIn")
            .field("token", &self.token)
            .field("id_token", &self.id_token)
            .field("user_info", &self.user_info)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
pub(crate) mod tests;
