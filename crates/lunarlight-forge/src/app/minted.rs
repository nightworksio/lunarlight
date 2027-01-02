//! The source of a GitHub App's installation tokens: each made by the app's
//! private key as the one before nears its end.
//!
//! It holds a private key, and every token an app has comes of one. So:
//!
//! - The key is a [`PrivateKey`], and the JWT and each token a `Secret`:
//!   no `Debug`, no `Display` and no error shows one. What GitHub says of a
//!   refusal is kept with anything that reads as a credential withheld.
//! - The JWT and each token are bound to the host of the API they are of. A
//!   request that carries one to another host is refused before it is sent,
//!   and a client that follows redirects follows none with one to another.
//! - The key is used where a token is made and nowhere else, and never
//!   handed on: the signer is asked for a signature.
//!
//! GitHub names each of these requests, and how long a JWT and a token
//! last:
//! <https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-json-web-token-jwt-for-a-github-app>,
//! <https://docs.github.com/en/rest/apps/apps#create-an-installation-access-token-for-an-app>.

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use lunarlight_clock::Clock;
use lunarlight_crypto::{Algorithm, PrivateKey, Signer, SigningKey};
use lunarlight_http::base::{host_and_port, origin_of};
use lunarlight_http::{Http, run, status};
use lunarlight_secret::Bound;

use super::{App, InstallationToken, Installed, Narrowing};
use crate::api::{Api, Token};
use crate::error::{Error, Kind};
use crate::tokens::{Lent, Tokens};

/// An app's installation, held: as [`Installed`] names it.
#[derive(Debug, Clone)]
enum Place {
    /// By its id, so that it is looked up nowhere.
    Id(u64),
    At(Account),
}

/// Where an app's installation is looked up.
#[derive(Debug, Clone)]
enum Account {
    Repository(String),
    Organization(String),
    User(String),
    Owner(String),
}

impl Place {
    fn of(installed: Installed<'_>) -> Self {
        Self::At(match installed {
            Installed::Id(id) => return Self::Id(id),
            Installed::Repository(path) => Account::Repository(path.to_owned()),
            Installed::Organization(login) => Account::Organization(login.to_owned()),
            Installed::User(login) => Account::User(login.to_owned()),
            Installed::Owner(login) => Account::Owner(login.to_owned()),
        })
    }
}

impl Account {
    fn installed(&self) -> Installed<'_> {
        match self {
            Self::Repository(path) => Installed::Repository(path),
            Self::Organization(login) => Installed::Organization(login),
            Self::User(login) => Installed::User(login),
            Self::Owner(login) => Installed::Owner(login),
        }
    }
}

/// How a GitHub App's installation tokens are made: which app, its private
/// key, which installation, and what each token is narrowed to.
/// [`Api::minting`] makes one, and [`through`](Self::through) makes the
/// source of tokens of it.
///
/// Its `Debug` shows no key.
#[derive(Debug, Clone)]
pub struct Minting {
    api: Api,
    app: App,
    key: PrivateKey,
    place: Place,
    narrowing: Narrowing,
    /// The API's host, the one the JWT and each token may go to.
    bound: Bound,
}

impl Minting {
    /// The same, each token reaching no more than `narrowing` names, in
    /// place of all the installation reaches with all its permissions.
    ///
    /// # Errors
    ///
    /// As [`Api::installation_token`] refuses a narrowing.
    pub fn narrowed(self, narrowing: Narrowing) -> Result<Self, Error> {
        narrowing.body()?;
        Ok(Self { narrowing, ..self })
    }

    /// The source of the tokens, each asked for through `http`, by a JWT
    /// `signer` signs at the time `clock` tells.
    #[must_use]
    pub const fn through<H, S, C>(
        self,
        http: H,
        signer: S,
        clock: C,
    ) -> InstallationTokens<H, S, C> {
        InstallationTokens {
            minting: self,
            http,
            signer,
            clock,
            installation: Mutex::new(None),
        }
    }
}

/// The tokens of a GitHub App's installation: a [`Tokens`] source that
/// signs the app's JWT, looks the installation up, and asks GitHub for a
/// token of it, each time it is asked.
///
/// It keeps no token. The [`Renewing`](crate::Renewing) client it is handed
/// to does, asks for the next shortly before one ends, once however many
/// requests need it, and once more where GitHub refuses one before its time.
///
/// The installation's id is looked up once and kept. Where GitHub has no
/// installation of that id any more, as where the app was taken off an
/// account and installed again, it is looked up anew, once.
///
/// A token GitHub made that reaches more than it was narrowed to is revoked
/// and not lent, as [`Kind::NoToken`]: an app that asks to read is never
/// handed what may write.
///
/// A token is bound to the API's host, where a [`Renewing`](crate::Renewing)
/// client sends it. What is asked of another host of GitHub's, such as a
/// clone, takes a token of its own, as [`Api::installation_token`] makes one.
///
/// ```
/// use lunarlight_clock::Clock;
/// use lunarlight_crypto::{PrivateKey, Signer};
/// use lunarlight_forge::{Api, App, Error, Installed, Narrowing, Repository};
/// use lunarlight_http::Http;
///
/// /// What `acme/app` is asked with, as the app `client_id` names.
/// async fn protected<H: Http, S: Signer, C: Clock>(
///     client_id: &str,
///     key: PrivateKey,
///     (http, signer, clock): (&H, &S, &C),
/// ) -> Result<bool, Error> {
///     let api = Api::github();
///     let tokens = api
///         .minting(App::new(client_id), key, Installed::Repository("acme/app"))?
///         .narrowed(Narrowing::new().repository("app").permission("contents", "read"))?
///         .through(http, signer, clock);
///     // One client for the program: it keeps the token between requests.
///     let client = api.renewing(http, tokens, clock);
///     let branch = api.repository("acme/app")?.branch("main")?;
///     let found = lunarlight_http::run(branch, &client).await?;
///     Ok(found.is_some_and(|branch| branch.protected()))
/// }
/// ```
pub struct InstallationTokens<H, S, C> {
    minting: Minting,
    http: H,
    signer: S,
    clock: C,
    /// The id of the installation, once it was looked up.
    installation: Mutex<Option<u64>>,
}

/// How its tokens are made, with no key.
impl<H, S, C> fmt::Debug for InstallationTokens<H, S, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InstallationTokens")
            .field("minting", &self.minting)
            .field("installation", &*self.installation())
            .finish_non_exhaustive()
    }
}

impl<H, S, C> InstallationTokens<H, S, C> {
    /// The installation's id, where it was looked up. A caller that
    /// panicked while it held the lock left it whole: it is swapped in one
    /// statement.
    fn installation(&self) -> MutexGuard<'_, Option<u64>> {
        self.installation
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl<H: Http, S: Signer, C: Clock> InstallationTokens<H, S, C> {
    /// The id of the installation of `account`, looked up by `asserted`, the
    /// API that carries the app's JWT, and kept.
    ///
    /// # Errors
    ///
    /// [`Kind::Missing`] where the app is not installed there, and as
    /// GitHub refuses the lookup.
    async fn found(&self, asserted: &Api, account: &Account) -> Result<u64, Error> {
        let finding = asserted.installation(account.installed())?;
        let found = run(finding, &self.http).await?;
        let id = found.ok_or_else(|| Error::new(Kind::Missing))?.id();
        *self.installation() = Some(id);
        Ok(id)
    }

    /// A token of the installation `id`, asked for by `asserted`.
    async fn token_of(&self, asserted: &Api, id: u64) -> Result<InstallationToken, Error> {
        let asked = asserted.installation_token(id, &self.minting.narrowing)?;
        run(asked, &self.http).await
    }

    /// A token GitHub made, of the installation as it is known or looked up.
    async fn made(&self) -> Result<InstallationToken, Error> {
        let minting = &self.minting;
        let key = SigningKey::Private(&minting.key);
        let jwt = minting
            .app
            .sign(&self.signer, key, self.clock.now())
            .await?
            .bound_to(minting.bound.clone());
        let asserted = minting.api.clone().token(Token::Access(jwt))?;
        let account = match &minting.place {
            Place::Id(id) => return self.token_of(&asserted, *id).await,
            Place::At(account) => account,
        };
        let known = *self.installation();
        let id = match known {
            Some(id) => id,
            None => self.found(&asserted, account).await?,
        };
        let made = self.token_of(&asserted, id).await;
        let gone = made
            .as_ref()
            .is_err_and(|error| error.status() == Some(status::NOT_FOUND));
        if !gone || known.is_none() {
            return made;
        }
        let id = self.found(&asserted, account).await?;
        self.token_of(&asserted, id).await
    }
}

impl<H: Http, S: Signer, C: Clock> Tokens for InstallationTokens<H, S, C> {
    /// # Errors
    ///
    /// [`Kind::Unsigned`] where the signer does not sign with the key;
    /// [`Kind::Missing`] where the app is not installed there;
    /// [`Kind::NoToken`] where GitHub's token is none, or reaches more than
    /// it was narrowed to; and as GitHub refuses a request.
    async fn token(&self) -> Result<Lent, Error> {
        let made = self.made().await?;
        let within = made.within(&self.minting.narrowing);
        let ends = made.expires();
        let token = Token::Access(made.into_token().bound_to(self.minting.bound.clone()));
        if within {
            return Ok(Lent::until(token, ends));
        }
        // It ends by itself within the hour where it is not revoked here.
        let itself = self.minting.api.clone().token(token)?;
        let _ = run(itself.revoke_installation_token()?, &self.http).await;
        Err(Error::new(Kind::NoToken))
    }
}

/// What a secret bound to the host of `base` may go to, and over plain
/// `http` where the base is, as its caller allowed when it was given.
fn bound(base: &str) -> Option<Bound> {
    let origin = origin_of(base)?;
    let (scheme, authority) = origin.split_once("://")?;
    let (host, _) = host_and_port(authority).ok()?;
    let bound = Bound::new([host]).ok()?;
    Some(if scheme == "http" {
        bound.over_plain()
    } else {
        bound
    })
}

impl Api {
    /// How the tokens of the installation `installed` names are made, of the
    /// app `app` whose private key is `key`: each reaches all the
    /// installation does until it is [`narrowed`](Minting::narrowed).
    ///
    /// [`Minting::through`] makes the source of tokens that
    /// [`renewing`](Self::renewing) takes. A token this API carries is not
    /// used.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, which have no apps;
    /// [`Kind::Empty`] where the app's issuer is empty; [`Kind::Unsigned`]
    /// where the key is none RS256 takes; [`Kind::BadUrl`] where the host of
    /// the API is not one a secret is bound to; and as
    /// [`installation`](Self::installation) refuses `installed`.
    pub fn minting(
        &self,
        app: App,
        key: PrivateKey,
        installed: Installed<'_>,
    ) -> Result<Minting, Error> {
        self.installation(installed)?;
        if app.issuer().is_empty() {
            return Err(Error::new(Kind::Empty));
        }
        SigningKey::Private(&key)
            .fitting(Algorithm::RsaPkcs1Sha256)
            .map_err(Error::unsigned)?;
        let bound = bound(self.base()).ok_or_else(|| Error::new(Kind::BadUrl))?;
        Ok(Minting {
            api: self.clone(),
            app,
            key,
            place: Place::of(installed),
            narrowing: Narrowing::new(),
            bound,
        })
    }
}

#[cfg(test)]
mod tests;
