//! A registry's API, as its client reaches it: which registry it is, where
//! it answers, with what credential, who asks, and how much of each answer
//! is read.

use lunarlight_http::{Authorization, Base, Credential, Method, Plain, Request, Response, media};
use lunarlight_secret::{Secret, SecretText};

use crate::answer::checked;
use crate::elsewhere::Elsewhere;
use crate::error::{Error, Kind};
use crate::hub;
use crate::limits::{Limits, MOST_TOKEN_BYTES};
use crate::name::{self, Namespace};
use crate::packagist::VendorListing;
use crate::registry::{PACKAGIST_LISTING_API, Registry};

/// Who asks, where the caller names no one. crates.io refuses it: its
/// crawler policy asks each request to name the program that sends it and
/// how to reach whoever runs it, which only the caller knows.
pub const AGENT: &str = "lunarlight-registry";

/// The credential a request carries to the registry.
///
/// Each holds a [`Secret`], so its `Debug` shows none. One sent as HTTP
/// Basic is written as `http` writes it when it is given, and one sent as a
/// bearer token is checked as `http`'s [`Credential`] checks one, so that
/// one its header cannot carry is refused there and never sent without.
#[derive(Debug, Clone)]
enum Access {
    /// The `Authorization` every request carries: npm's token as a bearer
    /// token, Private Packagist's as HTTP Basic with the user `token`, and
    /// a private Python index's account as HTTP Basic with its username.
    Sent(SecretText),
    /// A Docker Hub personal access token of the account `username`,
    /// exchanged with the username for a token of Docker Hub's own.
    Exchanged {
        username: String,
        token: Secret<String>,
    },
}

/// A registry's API: which registry, where it answers, the credential its
/// requests carry, who they say asks, and what of each answer is read.
///
/// Its `Debug` shows no credential.
#[derive(Debug, Clone)]
pub struct Api {
    registry: Registry,
    base: String,
    plain: Plain,
    vendors: VendorListing,
    vendors_at: String,
    access: Option<Access>,
    agent: Option<String>,
    numbered: bool,
    limits: Limits,
}

impl Api {
    /// The API of `registry`'s public instance, a Packagist vendor's
    /// packages listed by packagist.org, at [`PACKAGIST_LISTING_API`].
    #[must_use]
    pub fn public(registry: Registry) -> Self {
        Self {
            registry,
            base: registry.public_api().to_owned(),
            plain: Plain::Refused,
            vendors: VendorListing::Packagist,
            vendors_at: PACKAGIST_LISTING_API.to_owned(),
            access: None,
            agent: None,
            numbered: false,
            limits: Limits::new(),
        }
    }

    /// The API of `registry` at `base`: a mirror, or a private registry
    /// that answers as the public one does, such as Verdaccio for npm,
    /// Private Packagist for Packagist, or `https://<host>/simple` for a
    /// Python index.
    ///
    /// The base is kept as written, but for a `/` at its end. Everything is
    /// asked for below it, a Packagist vendor's packages among it, which are
    /// listed as [`VendorListing::Repository`] says until
    /// [`vendors_listed_at`](Self::vendors_listed_at) names another place.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is not an `https` URL of a host, or has
    /// a login, a query or a fragment, as `http`'s [`Base`] reads one: a
    /// credential goes with every request, and over plain HTTP anyone
    /// between would read it.
    pub fn at(registry: Registry, base: &str) -> Result<Self, Error> {
        Self::reached(registry, base, Plain::Refused)
    }

    /// The API of `registry` at `base`, which may be plain `http` to any
    /// host: for a mirror reached over a network the caller trusts that
    /// serves no TLS, such as one a test starts. Its credential crosses
    /// that network as it was given.
    ///
    /// # Errors
    ///
    /// As [`at`](Self::at) refuses, but for plain `http`.
    pub fn at_allowing_http(registry: Registry, base: &str) -> Result<Self, Error> {
        Self::reached(registry, base, Plain::Allowed)
    }

    fn reached(registry: Registry, base: &str, plain: Plain) -> Result<Self, Error> {
        let base = root(base, plain)?;
        Ok(Self {
            plain,
            vendors: VendorListing::Repository,
            vendors_at: base.clone(),
            base,
            ..Self::public(registry)
        })
    }

    /// The same API, a Packagist vendor's packages listed as `listing` says
    /// at `base`: a mirror of Packagist's metadata lists no vendor itself,
    /// and its caller may have packagist.org list one, at
    /// [`PACKAGIST_LISTING_API`], or a host of its own.
    ///
    /// The credential goes with the request only where `base` is the API's
    /// own or below it. It changes nothing on another registry.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] as [`at`](Self::at) says of its base. Plain `http`
    /// is taken where the API was made by
    /// [`at_allowing_http`](Self::at_allowing_http).
    pub fn vendors_listed_at(self, base: &str, listing: VendorListing) -> Result<Self, Error> {
        Ok(Self {
            vendors: listing,
            vendors_at: root(base, self.plain)?,
            ..self
        })
    }

    /// The same API, each request carrying `token` as the registry takes
    /// one: npm's as a bearer token, and Private Packagist's as HTTP Basic
    /// with the user `token`.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on crates.io, which is read with none, and on
    /// `PyPI` and Docker Hub, which take a token with its account's username,
    /// through [`account`](Self::account); and [`Kind::BadToken`] on
    /// Packagist where `token` holds an ASCII control character, which HTTP
    /// Basic cannot carry, and on npm where it is empty, or holds a byte
    /// that is not printable ASCII or a space, or a space at an end, which
    /// a bearer token's header cannot carry as it is.
    pub fn token(self, token: Secret<String>) -> Result<Self, Error> {
        let sent = match self.registry {
            Registry::Npm => bearer(token)?,
            Registry::Packagist => basic("token", &token)?,
            Registry::CratesIo | Registry::PyPi | Registry::DockerHub => {
                return Err(Error::new(Kind::Unsupported));
            }
        };
        Ok(Self {
            access: Some(Access::Sent(sent)),
            ..self
        })
    }

    /// The same API, each request carrying `token` of the account
    /// `username` as the registry takes one: a private Python index's as
    /// HTTP Basic, and a Docker Hub personal access token exchanged with
    /// the username for a token of Docker Hub's own before the first
    /// request, which then carries that.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on npm, crates.io and Packagist, which take no
    /// username, [`Kind::BadName`] where `username` is empty or is one
    /// HTTP Basic cannot carry: one that holds a `:` or an ASCII control
    /// character (RFC 7617 §2), and [`Kind::BadToken`] on `PyPI` where
    /// `token` holds an ASCII control character. Docker Hub is sent the
    /// token in JSON, which carries any.
    pub fn account(self, username: &str, token: Secret<String>) -> Result<Self, Error> {
        if !matches!(self.registry, Registry::PyPi | Registry::DockerHub) {
            return Err(Error::new(Kind::Unsupported));
        }
        // `basic_header` is what carries it, so it is the one to ask: a
        // rule of this crate's own would refuse a name it carries, or take
        // one it cannot, which would then be refused as a bad token. The
        // name is asked alone, with no password, so its own fault is named
        // before the token's.
        let carried = !username.is_empty()
            && Authorization::basic_header(username, &Secret::new(String::new())).is_some();
        if !carried {
            return Err(Error::new(Kind::BadName));
        }
        let access = match self.registry {
            Registry::DockerHub => Access::Exchanged {
                username: username.to_owned(),
                token,
            },
            _ => Access::Sent(basic(username, &token)?),
        };
        Ok(Self {
            access: Some(access),
            ..self
        })
    }

    /// The same API, each request saying it is sent by `agent`, in place of
    /// [`AGENT`]: the program's name, and how to reach whoever runs it,
    /// such as `my-bot (help@my-bot.example)`.
    #[must_use]
    pub fn identified(mut self, agent: &str) -> Self {
        self.agent = Some(agent.to_owned());
        self
    }

    /// The same API, read within `limits`.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The same API, each page after the first of a Docker Hub listing asked
    /// for by its number, `page`, at the address the first was asked at,
    /// where the answer names a next page, wherever that is: for a mirror
    /// that hands on Docker Hub's answers as they are, whose next pages are
    /// on Docker Hub and would end every listing at its first page.
    ///
    /// It changes nothing on another registry: crates.io names a next page
    /// by its query alone, and the others list all at once.
    #[must_use]
    pub const fn pages_by_number(mut self) -> Self {
        self.numbered = true;
        self
    }

    /// The registry.
    #[must_use]
    pub const fn registry(&self) -> Registry {
        self.registry
    }

    /// Where it answers, with no `/` at the end: every request goes below it
    /// but a Packagist vendor's listing where that is
    /// [elsewhere](Self::vendors_listed_at), as on packagist.org.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Whether it is the registry's public instance, whose pages a
    /// version's link names.
    #[must_use]
    pub fn is_public(&self) -> bool {
        self.base == self.registry.public_api()
    }

    /// The limits it is read within.
    #[must_use]
    pub const fn read_within(&self) -> &Limits {
        &self.limits
    }

    /// The package `name` on it, as the registry names one: `vendor/name`
    /// on Packagist, a crate's name, an npm package's `name` or
    /// `@scope/name`, a Python project's name, or a Docker Hub repository,
    /// `namespace/name`, or an official image's name alone, which is read
    /// as `library/name`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` is not written as the registry names
    /// a package, and [`Kind::NoAgent`] on crates.io where the API says
    /// nobody asks, as [`identified`](Self::identified) names who does.
    pub fn package(&self, name: &str) -> Result<crate::Package, Error> {
        self.ready()?;
        let name = name::package(self.registry, name)?;
        Ok(crate::Package::new(self.clone(), name))
    }

    /// The namespace `namespace` on it, whose packages are listed: an npm
    /// scope, `@scope`; a Packagist vendor; a crates.io owner,
    /// `user:<login>` or `team:github:<org>:<team>`; or a Docker Hub
    /// namespace.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on `PyPI`, which lists no namespace,
    /// [`Kind::BadNamespace`] where `namespace` is not written as the
    /// registry writes one, and [`Kind::NoAgent`] as
    /// [`package`](Self::package) says.
    pub fn namespace(&self, namespace: &str) -> Result<crate::Namespace, Error> {
        self.ready()?;
        let namespace = Namespace::read(self.registry, namespace)?;
        Ok(crate::Namespace::new(self.clone(), namespace))
    }

    /// How a Packagist vendor's packages are listed, and below which base.
    pub(crate) fn vendors(&self) -> (VendorListing, &str) {
        (self.vendors, &self.vendors_at)
    }

    /// Whether a request may be written: crates.io refuses one that does
    /// not say who sends it, wherever its API is.
    fn ready(&self) -> Result<(), Error> {
        if self.registry == Registry::CratesIo && self.agent.is_none() {
            return Err(Error::new(Kind::NoAgent));
        }
        Ok(())
    }

    /// The most bytes of an answer read.
    pub(crate) const fn most_answer(&self) -> usize {
        self.limits.answer_on(self.registry)
    }

    /// A `GET` of `url`, accepting `accepted`, with the agent and the
    /// credential where `url` is below the base, as the registry takes it:
    /// `exchanged`, Docker Hub's own token, in place of the account's.
    pub(crate) fn get(&self, url: &str, accepted: &str, exchanged: Option<&Credential>) -> Request {
        let request = Request::new(Method::Get, SecretText::plain(url))
            .at_most(self.most_answer())
            .accepting(accepted)
            .identified(self.agent.as_deref().unwrap_or(AGENT));
        if !self.holds(url) {
            return request;
        }
        let authorization = match (&self.access, self.registry) {
            (_, Registry::DockerHub) => exchanged.map(|token| token.under("Bearer")),
            (Some(Access::Sent(sent)), _) => Some(sent.clone()),
            (Some(Access::Exchanged { .. }) | None, _) => None,
        };
        match authorization {
            Some(value) => request.header("Authorization", value),
            None => request,
        }
    }

    /// The request that exchanges the account's token for one of Docker
    /// Hub's own, where the API holds an account on Docker Hub: a `POST` of
    /// the username and the token as JSON, sealed from a text whose token
    /// is a secret, so that no `Debug` of the request shows it, no plain
    /// copy of it is left behind, and a token bound to hosts goes to those
    /// alone.
    pub(crate) fn exchange(&self) -> Option<Request> {
        let Some(Access::Exchanged { username, token }) = &self.access else {
            return None;
        };
        // Room for every character escaped, so no shorter copy is left
        // behind by a buffer that grew.
        let room = token.expose().len().saturating_mul(6).saturating_add(2);
        let mut secret = String::with_capacity(room);
        lunarlight_json::quote_into(&mut secret, token.expose());
        let body = SecretText::plain(format!(
            "{{\"identifier\":{},\"secret\":",
            lunarlight_json::quoted(username)
        ))
        .and_secret(token.derived(secret))
        .and("}");
        let url = format!("{}/auth/token", self.base);
        let request = Request::new(Method::Post, SecretText::plain(url))
            .at_most(MOST_TOKEN_BYTES)
            .accepting(media::JSON)
            .header("Content-Type", SecretText::plain(media::JSON))
            .identified(self.agent.as_deref().unwrap_or(AGENT))
            .sealed_from(&body);
        Some(request)
    }

    /// Whether `url` is below the base, where the credential may go. A base
    /// was read as one when the API was made, so it reads as one again.
    pub(crate) fn holds(&self, url: &str) -> bool {
        Base::new(&self.base, Plain::Allowed).is_ok_and(|base| base.holds(url))
    }

    /// The URL a listing's next page is asked for at, where the registry
    /// names it at `next`: itself, below the base, and nothing outside it.
    /// Where pages are asked for [by their number](Self::pages_by_number),
    /// it is `first`, the URL of the first page, which has a query, with the
    /// number of the page after the `read` ones.
    ///
    /// # Errors
    ///
    /// Where `next` is outside the API, where it is said to be.
    pub(crate) fn following(
        &self,
        next: String,
        first: &str,
        read: usize,
    ) -> Result<String, Elsewhere> {
        if self.numbered && self.registry == Registry::DockerHub {
            return Ok(format!("{first}&page={}", read.saturating_add(1)));
        }
        if self.holds(&next) {
            Ok(next)
        } else {
            Err(Elsewhere::of(&next))
        }
    }

    /// The token Docker Hub answered `response`, the answer to the
    /// [`exchange`](Self::exchange), with: held as a secret, and shown by the
    /// name of the account's token it was exchanged for.
    ///
    /// # Errors
    ///
    /// As the registry refuses the exchange, and [`Kind::NoToken`] where it
    /// answered no token, or one a bearer token's header cannot carry as it
    /// is, which no request is then sent with.
    pub(crate) fn exchanged(&self, response: &Response) -> Result<Credential, Error> {
        let token = hub::exchanged(checked(response)?)?;
        let named = match &self.access {
            Some(Access::Exchanged { token, .. }) => token.name(),
            Some(Access::Sent(_)) | None => None,
        };
        Credential::new(Secret::named_if(named, token)).map_err(|_| Error::new(Kind::NoToken))
    }
}

/// `base` as the root requests are asked for below, with no `/` at its end.
///
/// # Errors
///
/// [`Kind::BadUrl`] where it is no base, as `http`'s [`Base`] reads one with
/// `plain`.
fn root(base: &str, plain: Plain) -> Result<String, Error> {
    let base = Base::new(base, plain).map_err(|_| Error::new(Kind::BadUrl))?;
    Ok(base.as_str().trim_end_matches('/').to_owned())
}

/// `token` as a bearer token's `Authorization`.
///
/// # Errors
///
/// [`Kind::BadToken`] where its header cannot carry it as it is.
fn bearer(token: Secret<String>) -> Result<SecretText, Error> {
    let token = Credential::new(token).map_err(|_| Error::new(Kind::BadToken))?;
    Ok(token.under("Bearer"))
}

/// `user` and `token` as an `Authorization` of HTTP Basic, as `http`
/// writes it.
///
/// # Errors
///
/// [`Kind::BadToken`] where HTTP Basic cannot carry them: the user is
/// checked before, so it is the token.
fn basic(user: &str, token: &Secret<String>) -> Result<SecretText, Error> {
    Authorization::basic_header(user, token).ok_or(Error::new(Kind::BadToken))
}

#[cfg(test)]
mod tests;
