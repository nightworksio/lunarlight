//! A GitHub App's installation tokens: the JWT the app asserts itself
//! with, its installation looked up, and a token asked for it and read.
//!
//! An app reaches what it is installed on in three steps. It signs a short
//! JWT with its private key, which says which app it is; with that JWT it
//! looks up the installation on an account or a repository; and with the
//! same JWT it asks for an installation token, which is what it then
//! reaches the repositories with, for an hour. The JWT and the token are
//! each held as a secret. An [`InstallationTokens`] takes the three as
//! often as a client needs a token.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{whole_second, whole_seconds};
use lunarlight_crypto::{Algorithm, Signer, SigningKey, jws};
use lunarlight_http::{Credential, Flow, Method, Request, Response, Step, media, status};
use lunarlight_json::New;
use lunarlight_secret::{Secret, SecretText};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::account::{Account, Enterprise, Holder, HubHolder};
use crate::answer::{Counted, at, at_any, checked, json, number};
use crate::api::{Api, Forge, github_alone};
use crate::error::{Error, Kind};
use crate::repository::{MOST_NAME, numbered, segment};
use crate::single::Create;

mod minted;

pub use minted::{InstallationTokens, Minting};

/// How long before the time it is signed at an app's JWT says it was
/// issued: GitHub's own advice, so that a clock a little ahead of
/// GitHub's does not make a JWT that is not yet good.
pub const APP_JWT_BACKDATED: Duration = Duration::from_secs(60);

/// How long after the time it is signed at an app's JWT ends, where the
/// caller sets no other: a minute short of the most GitHub takes, so that a
/// clock a little ahead of GitHub's does not make one it refuses as lasting
/// too long.
pub const APP_JWT_LASTS: Duration = Duration::from_mins(9);

/// The longest an app's JWT may last after the time it is signed at:
/// GitHub refuses one that ends more than ten minutes ahead.
pub const MOST_APP_JWT: Duration = Duration::from_mins(10);

/// The most repositories an installation token may be narrowed to, by name
/// and by id together: GitHub takes no more.
pub const MOST_TOKEN_REPOSITORIES: usize = 500;

/// The permission GitHub gives every installation token, whatever it was
/// asked for, which a narrowed token may hold beside those it was asked
/// for.
const METADATA: (&str, &str) = ("metadata", "read");

/// A GitHub App, as it asserts itself to GitHub's API: by the JWT it signs
/// with its private key, under RS256, the one algorithm GitHub takes.
///
/// The JWT's header is `{"alg":"RS256","typ":"JWT"}`, and its claims `iat`,
/// [`APP_JWT_BACKDATED`] before the time it is signed at, `exp`, as long
/// after it as the app lasts, and `iss`, the app's issuer; in that order,
/// with no space, so the bytes signed are the same in every language. Each
/// time is in whole seconds since 1970.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    issuer: String,
    lasts: Duration,
}

impl App {
    /// The app `issuer` names: its client ID, which GitHub advises, or its
    /// app ID, both on its settings page. Its JWT lasts [`APP_JWT_LASTS`].
    #[must_use]
    pub fn new(issuer: &str) -> Self {
        Self {
            issuer: issuer.to_owned(),
            lasts: APP_JWT_LASTS,
        }
    }

    /// The same app, its JWT lasting `lasts` after the time it is signed
    /// at, in whole seconds: at least one, and at most [`MOST_APP_JWT`].
    #[must_use]
    pub fn lasting(self, lasts: Duration) -> Self {
        let seconds = lasts.as_secs().clamp(1, MOST_APP_JWT.as_secs());
        Self {
            lasts: Duration::from_secs(seconds),
            ..self
        }
    }

    /// Its issuer.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// How long its JWT lasts after the time it is signed at.
    #[must_use]
    pub const fn lasts(&self) -> Duration {
        self.lasts
    }

    /// What it signs at `at`: its JWT's header and claims, each JSON in
    /// base64url, joined by a dot. The time is the whole second `at` is in,
    /// rounded down, before 1970 too.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where its issuer is empty, and [`Kind::Unsigned`]
    /// where the JWT would begin or end past what a timestamp holds.
    pub fn signing_input(&self, at: Timestamp) -> Result<String, Error> {
        let (header, claims) = self.parts(at)?;
        Ok(jws::signing_input(header.as_bytes(), claims.as_bytes()))
    }

    /// Its JWT, signed at `at` by `signer` with `key`, the app's private
    /// key: the signing input, a dot, and the signature in base64url. It
    /// is a bearer's credential, so it is answered as a secret, which
    /// [`Token::Access`](crate::Token::Access) carries to GitHub.
    ///
    /// # Errors
    ///
    /// As [`signing_input`](Self::signing_input) says, and
    /// [`Kind::Unsigned`] where the signer does not sign with the key, with
    /// its reason in [`Error::crypto`].
    pub async fn sign<S: Signer + ?Sized>(
        &self,
        signer: &S,
        key: SigningKey<'_>,
        at: Timestamp,
    ) -> Result<Secret<String>, Error> {
        let (header, claims) = self.parts(at)?;
        jws::sign(
            signer,
            Algorithm::RsaPkcs1Sha256,
            key,
            header.as_bytes(),
            claims.as_bytes(),
        )
        .await
        .map_err(Error::unsigned)
    }

    /// Its header and its claims at `at`, each as compact JSON.
    fn parts(&self, at: Timestamp) -> Result<(String, String), Error> {
        if self.issuer.is_empty() {
            return Err(Error::new(Kind::Empty));
        }
        let second = whole_second(at);
        // A lifetime and a back-dating of minutes each fit an i64 of
        // seconds; the sums are checked against the years a timestamp
        // holds, which jiff bounds far inside an i64.
        let within = |second: Option<i64>| {
            second
                .filter(|second| Timestamp::from_second(*second).is_ok())
                .ok_or_else(|| Error::new(Kind::Unsigned))
        };
        let issued = within(second.checked_sub(whole_seconds(APP_JWT_BACKDATED)))?;
        let ends = within(second.checked_add(whole_seconds(self.lasts)))?;
        // RS256 has its JWS name, and three claims each named once are
        // written: neither is ever `None`, and is answered as unsigned were
        // it to be.
        let header = jws::jwt_header(Algorithm::RsaPkcs1Sha256, None);
        let claims = jws::Claims::new()
            .number("iat", issued)
            .number("exp", ends)
            .text("iss", &self.issuer)
            .written();
        header.zip(claims).ok_or_else(|| Error::new(Kind::Unsigned))
    }
}

/// Where an app's installation is looked up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Installed<'a> {
    /// The installation of this id, as a webhook delivery or an earlier
    /// lookup named it.
    Id(u64),
    /// The installation that reaches this repository, `owner/name`.
    Repository(&'a str),
    /// The installation on this organization.
    Organization(&'a str),
    /// The installation on this user's account.
    User(&'a str),
    /// The installation on the account of this login, asked of the
    /// organization of that login and then of the user, as a login names
    /// one or the other and nothing says which.
    Owner(&'a str),
}

/// An app's installation on an account, as GitHub answers its lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    id: u64,
    app: Option<u64>,
    slug: Option<String>,
    client_id: Option<String>,
    account: Option<Account>,
    enterprise: Option<Enterprise>,
    target: Option<String>,
    selection: Option<String>,
    permissions: Vec<(String, String)>,
    suspended: Option<Timestamp>,
}

impl Installation {
    /// Its id, which a token is asked for by.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// The id of the app it is of, where GitHub named it.
    #[must_use]
    pub const fn app(&self) -> Option<u64> {
        self.app
    }

    /// The slug of the app it is of, as GitHub names the app in its URLs,
    /// where GitHub named it: what [`Api::app`] reads the app by.
    #[must_use]
    pub fn slug(&self) -> Option<&str> {
        self.slug.as_deref()
    }

    /// The client ID of the app it is of, where GitHub named it: what the
    /// app's JWT may name it by, as GitHub advises.
    #[must_use]
    pub fn client_id(&self) -> Option<&str> {
        self.client_id.as_deref()
    }

    /// The account it is on, where GitHub named one: an enterprise's
    /// installation is on none, and [`enterprise`](Self::enterprise) names
    /// it.
    #[must_use]
    pub const fn account(&self) -> Option<&Account> {
        self.account.as_ref()
    }

    /// The enterprise it is on, where it is on one.
    #[must_use]
    pub const fn enterprise(&self) -> Option<&Enterprise> {
        self.enterprise.as_ref()
    }

    /// The kind of account it is on, as GitHub writes it: `Organization`,
    /// `User` or `Enterprise`.
    #[must_use]
    pub fn target(&self) -> Option<&str> {
        self.target.as_deref()
    }

    /// Which of the account's repositories it reaches, as GitHub writes
    /// it: `all` or `selected`.
    #[must_use]
    pub fn selection(&self) -> Option<&str> {
        self.selection.as_deref()
    }

    /// Each permission it was granted, GitHub's name with its level, by
    /// name.
    #[must_use]
    pub fn permissions(&self) -> &[(String, String)] {
        &self.permissions
    }

    /// When it was suspended, where it is: a token asked for it is
    /// refused until it is not.
    #[must_use]
    pub const fn suspended(&self) -> Option<Timestamp> {
        self.suspended
    }
}

/// An installation, as GitHub writes one.
#[derive(Deserialize)]
pub(crate) struct HubInstallation {
    #[serde(deserialize_with = "number")]
    id: u64,
    app_id: Option<Counted>,
    app_slug: Option<String>,
    client_id: Option<String>,
    account: Option<HubHolder>,
    target_type: Option<String>,
    repository_selection: Option<String>,
    #[serde(default)]
    permissions: Map<String, Value>,
    suspended_at: Option<String>,
}

/// The installation `body` holds.
fn installation(_: Forge, body: &[u8]) -> Result<Option<Installation>, Error> {
    json::<HubInstallation>(body)?.read().map(Some)
}

/// The installations one page of an owner's or a user's lists, which
/// GitHub writes as its `installations`, and how many.
#[cfg(feature = "admin")]
pub(crate) fn installations(_: Forge, body: &[u8]) -> Result<(Vec<Installation>, usize), Error> {
    let read = json::<HubInstallations>(body)?
        .installations
        .into_iter()
        .map(HubInstallation::read)
        .collect::<Result<Vec<_>, _>>()?;
    let listed = read.len();
    Ok((read, listed))
}

/// A page of installations, as GitHub writes one.
#[cfg(feature = "admin")]
#[derive(Deserialize)]
struct HubInstallations {
    installations: Vec<HubInstallation>,
}

impl HubInstallation {
    pub(crate) fn read(self) -> Result<Installation, Error> {
        let (account, enterprise) = match self.account.map(HubHolder::read).transpose()? {
            Some(Holder::Account(account)) => (Some(account), None),
            Some(Holder::Enterprise(enterprise)) => (None, Some(enterprise)),
            None => (None, None),
        };
        Ok(Installation {
            id: self.id,
            app: self.app_id.map(|Counted(id)| id),
            slug: self.app_slug,
            client_id: self.client_id,
            account,
            enterprise,
            target: self.target_type,
            selection: self.repository_selection,
            permissions: permissions(self.permissions)?,
            suspended: at_any(self.suspended_at.as_deref())?,
        })
    }
}

/// Each permission of `read`, by name, each level a text.
///
/// # Errors
///
/// [`Kind::Malformed`] where a level is not one.
pub(crate) fn permissions(read: Map<String, Value>) -> Result<Vec<(String, String)>, Error> {
    let mut levels = read
        .into_iter()
        .map(|(name, level)| match level {
            Value::String(level) => Ok((name, level)),
            _ => Err(Error::new(Kind::Malformed)),
        })
        .collect::<Result<Vec<_>, Error>>()?;
    // serde_json's map is in the order of its keys, or with its
    // `preserve_order` in the order they were written; sorted, they are in
    // one order whichever a build has.
    levels.sort_unstable_by(|one, other| one.0.cmp(&other.0));
    Ok(levels)
}

/// The flow that looks an app's installation up: it, or nothing where the
/// app is not installed there, or GitHub shows none to the JWT.
///
/// Every request carries the app's JWT, which its [`Api`]'s token holds.
#[derive(Debug)]
pub struct Finding {
    first: Request,
    then: Option<Request>,
    second: bool,
}

impl Flow for Finding {
    type Output = Option<Installation>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.second = false;
        self.first.clone()
    }

    /// # Errors
    ///
    /// Where GitHub refuses, as it does a JWT it cannot check with `401`,
    /// or answers what is too long or not an installation.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if response.status == status::NOT_FOUND {
            let next = self.then.as_ref().filter(|_| !self.second).cloned();
            self.second = true;
            return Ok(next.map_or(Step::Done(None), Step::Send));
        }
        installation(Forge::GitHub, checked(Forge::GitHub, &response)?).map(Step::Done)
    }
}

/// What an installation token is narrowed to: some of the installation's
/// repositories, by name or by id, and some of its permissions, each at a
/// level. Nothing narrowed asks for a token that reaches all the
/// installation reaches, with all its permissions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Narrowing {
    repositories: Vec<String>,
    repository_ids: Vec<u64>,
    permissions: Vec<(String, String)>,
}

impl Narrowing {
    /// Nothing narrowed.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            repositories: Vec::new(),
            repository_ids: Vec::new(),
            permissions: Vec::new(),
        }
    }

    /// The same, reaching the repository `name` too, its name without its
    /// owner, as GitHub asks for one.
    #[must_use]
    pub fn repository(mut self, name: &str) -> Self {
        self.repositories.push(name.to_owned());
        self
    }

    /// The same, reaching the repository whose id is `id` too.
    #[must_use]
    pub fn repository_id(mut self, id: u64) -> Self {
        self.repository_ids.push(id);
        self
    }

    /// The same, holding the permission `name` at `level` too, each as
    /// GitHub names them: `contents` at `read`, `pull_requests` at
    /// `write`.
    #[must_use]
    pub fn permission(mut self, name: &str, level: &str) -> Self {
        self.permissions.push((name.to_owned(), level.to_owned()));
        self
    }

    /// Whether nothing is narrowed.
    #[must_use]
    pub const fn whole(&self) -> bool {
        self.repositories.is_empty()
            && self.repository_ids.is_empty()
            && self.permissions.is_empty()
    }

    /// The body a token is asked for with, where anything is narrowed:
    /// `repositories`, `repository_ids` and `permissions`, each where it
    /// names any.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where a repository's name is empty, `.` or `..`,
    /// holds a `/`, or is longer than is read, an id is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER), or a permission or a level is
    /// empty; and
    /// [`Kind::TooMany`] where more than [`MOST_TOKEN_REPOSITORIES`] are
    /// named, or a repository or a permission is named twice: a
    /// repository's name in either case, as GitHub reads one.
    fn body(&self) -> Result<Option<String>, Error> {
        let counted = self
            .repositories
            .len()
            .saturating_add(self.repository_ids.len());
        if counted > MOST_TOKEN_REPOSITORIES {
            return Err(Error::new(Kind::TooMany));
        }
        for name in &self.repositories {
            if name.contains('/') || name.len() > MOST_NAME {
                return Err(Error::new(Kind::BadName));
            }
            segment(name)?;
        }
        for id in &self.repository_ids {
            numbered(*id)?;
        }
        if self
            .permissions
            .iter()
            .any(|(name, level)| name.is_empty() || level.is_empty())
        {
            return Err(Error::new(Kind::BadName));
        }
        let granted: Vec<&str> = self
            .permissions
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        let repositories = twice(&self.repositories, |one, other| {
            one.eq_ignore_ascii_case(other)
        });
        if repositories
            || twice(&self.repository_ids, PartialEq::eq)
            || twice(&granted, PartialEq::eq)
        {
            return Err(Error::new(Kind::TooMany));
        }
        if self.whole() {
            return Ok(None);
        }
        let mut body = Vec::new();
        if !self.repositories.is_empty() {
            let repositories = self.repositories.iter().map(|name| New::String(name));
            body.push(("repositories", New::Array(repositories.collect())));
        }
        if !self.repository_ids.is_empty() {
            let ids = self.repository_ids.iter().map(|id| New::from(*id));
            body.push(("repository_ids", New::Array(ids.collect())));
        }
        if !self.permissions.is_empty() {
            let levels = self
                .permissions
                .iter()
                .map(|(name, level)| (name.as_str(), New::String(level)));
            body.push(("permissions", New::Object(levels.collect())));
        }
        Ok(Some(New::Object(body).compact()))
    }
}

/// Whether `items` holds one item twice, as `same` tells two apart.
fn twice<T>(items: &[T], same: impl Fn(&T, &T) -> bool) -> bool {
    items.iter().enumerate().any(|(at, item)| {
        items
            .iter()
            .skip(at.saturating_add(1))
            .any(|other| same(other, item))
    })
}

/// A repository an installation token reaches, as GitHub's answer names
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Reached {
    id: u64,
    name: String,
    full_name: String,
}

impl Reached {
    /// Its id.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its name, without its owner.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its owner's login and its name, joined by `/`.
    #[must_use]
    pub fn full_name(&self) -> &str {
        &self.full_name
    }
}

/// An installation token GitHub made: the token, which reaches what the
/// installation reaches as narrowed, held as a secret, and when it
/// expires, an hour after it was made.
///
/// Its `Debug` shows no token.
#[derive(Debug, Clone)]
pub struct InstallationToken {
    token: Secret<String>,
    expires: Timestamp,
    permissions: Vec<(String, String)>,
    selection: Option<String>,
    repositories: Option<Vec<Reached>>,
}

impl InstallationToken {
    /// The token, which [`Token::Access`](crate::Token::Access) carries to
    /// GitHub until it [`expires`](Self::expires).
    #[must_use]
    pub const fn token(&self) -> &Secret<String> {
        &self.token
    }

    /// The token, taken.
    #[must_use]
    pub fn into_token(self) -> Secret<String> {
        self.token
    }

    /// When it expires.
    #[must_use]
    pub const fn expires(&self) -> Timestamp {
        self.expires
    }

    /// Each permission it holds, GitHub's name with its level, by name,
    /// where GitHub's answer named them.
    #[must_use]
    pub fn permissions(&self) -> &[(String, String)] {
        &self.permissions
    }

    /// Which of the installation's repositories it reaches, as GitHub
    /// writes it: `all` or `selected`.
    #[must_use]
    pub fn selection(&self) -> Option<&str> {
        self.selection.as_deref()
    }

    /// The repositories it reaches, where GitHub's answer named them, as it
    /// does where it was narrowed to some.
    #[must_use]
    pub fn repositories(&self) -> Option<&[Reached]> {
        self.repositories.as_deref()
    }

    /// Whether it reaches no more than `narrowing` asked for, as GitHub's
    /// answer says: where permissions were asked for, it holds each at the
    /// level asked and no other but `metadata` at `read`, which GitHub
    /// gives every token; and where repositories were asked for, its answer
    /// names those and no other, each by its name or its id as it was
    /// asked for. A name is GitHub's, which takes `Hello-World` for
    /// `hello-world`, so names are compared with ASCII's case set aside,
    /// as a repository's name is ASCII. A token that holds more is one to
    /// revoke, not to use.
    #[must_use]
    pub fn within(&self, narrowing: &Narrowing) -> bool {
        let asked = &narrowing.permissions;
        let held = |(name, level): &(String, String)| {
            (name.as_str(), level.as_str()) == METADATA
                || asked.contains(&(name.clone(), level.clone()))
        };
        let permissions = asked.is_empty()
            || (self.permissions.iter().all(held)
                && asked.iter().all(|wanted| self.permissions.contains(wanted)));
        let repositories = (narrowing.repositories.is_empty()
            && narrowing.repository_ids.is_empty())
            || self.repositories.as_deref().is_some_and(|reached| {
                let asked = |name: &str| {
                    narrowing
                        .repositories
                        .iter()
                        .any(|wanted| wanted.eq_ignore_ascii_case(name))
                };
                let one = |repository: &Reached| {
                    asked(&repository.name) || narrowing.repository_ids.contains(&repository.id)
                };
                let named = |name: &String| {
                    reached
                        .iter()
                        .any(|repository| repository.name.eq_ignore_ascii_case(name))
                };
                let counted = |id: &u64| reached.iter().any(|repository| repository.id == *id);
                reached.iter().all(one)
                    && narrowing.repositories.iter().all(named)
                    && narrowing.repository_ids.iter().all(counted)
            });
        permissions && repositories
    }
}

/// A token, as GitHub answers one it made.
#[derive(Deserialize)]
struct HubToken {
    token: String,
    expires_at: String,
    #[serde(default)]
    permissions: Map<String, Value>,
    repository_selection: Option<String>,
    repositories: Option<Vec<HubReached>>,
}

/// A repository a token reaches, as GitHub names one.
#[derive(Deserialize)]
struct HubReached {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    full_name: String,
}

/// The token `body` holds.
///
/// It is held to the rule every token written into a header is, as
/// [`Credential`] says, here where GitHub answered it: one that fails is no
/// token, said of the forge that answered it, and not refused later as a
/// token the caller gave.
fn token(_: Forge, body: &[u8]) -> Result<Option<InstallationToken>, Error> {
    let read: HubToken = json(body)?;
    let token = Credential::new(Secret::new(read.token)).map_err(|_| Error::new(Kind::NoToken))?;
    Ok(Some(InstallationToken {
        token: token.secret().clone(),
        expires: at(&read.expires_at)?,
        permissions: permissions(read.permissions)?,
        selection: read.repository_selection,
        repositories: read.repositories.map(|reached| {
            reached
                .into_iter()
                .map(|repository| Reached {
                    id: repository.id,
                    name: repository.name,
                    full_name: repository.full_name,
                })
                .collect()
        }),
    }))
}

/// The flow that revokes the token its [`Api`] carries: an installation
/// token, revoked with itself once what it was asked for is done, so that
/// it reaches nothing for the rest of its hour.
#[derive(Debug)]
pub struct Revoking {
    request: Request,
}

impl Flow for Revoking {
    type Output = ();
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// Where GitHub refuses, as it does a token that has expired or was
    /// revoked already with `401`.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        checked(Forge::GitHub, &response).map(|_| Step::Done(()))
    }
}

impl Api {
    /// Whether it is GitHub's, which alone has apps.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where it is not.
    pub(crate) fn apps(&self) -> Result<(), Error> {
        github_alone(self.forge())
    }

    /// The flow that looks up the app's installation where `installed`
    /// says, its requests carrying the app's JWT as this API's token: the
    /// installation, or nothing where the app is not installed there.
    ///
    /// Looked up by an owner's login, it is asked of the organization and,
    /// where that has none, of the user.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, which have no apps;
    /// [`Kind::BadRepository`] where a repository is not `owner/name`; and
    /// [`Kind::BadName`] where a login is empty, `.` or `..`, or longer
    /// than is read, or an id is larger than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn installation(&self, installed: Installed<'_>) -> Result<Finding, Error> {
        self.apps()?;
        let base = self.base();
        let get = |url: String| self.request(Method::Get, url);
        let (first, then) = match installed {
            Installed::Id(id) => (format!("{base}/app/installations/{}", numbered(id)?), None),
            Installed::Repository(path) => (
                format!("{}/installation", self.repository(path)?.url()),
                None,
            ),
            Installed::Organization(login) => (
                format!("{base}/orgs/{}/installation", segment(login)?),
                None,
            ),
            Installed::User(login) => (
                format!("{base}/users/{}/installation", segment(login)?),
                None,
            ),
            Installed::Owner(login) => {
                let login = segment(login)?;
                (
                    format!("{base}/orgs/{login}/installation"),
                    Some(format!("{base}/users/{login}/installation")),
                )
            }
        };
        Ok(Finding {
            first: get(first),
            then: then.map(get),
            second: false,
        })
    }

    /// The flow that asks GitHub for a token of the installation `id`,
    /// narrowed as `narrowing` says, its request carrying the app's JWT as
    /// this API's token: the token GitHub made.
    ///
    /// GitHub answers with the permissions the token holds and, where it
    /// was narrowed to some repositories, those it reaches, which
    /// [`InstallationToken::within`] holds to what was asked for. Its
    /// request is not said to be repeatable: sent twice, it makes two.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, [`Kind::BadName`] where
    /// `id` is larger than [`MOST_NUMBER`](crate::MOST_NUMBER), and as the narrowing is refused
    /// ([`Narrowing`]).
    pub fn installation_token(
        &self,
        id: u64,
        narrowing: &Narrowing,
    ) -> Result<Create<InstallationToken>, Error> {
        self.apps()?;
        let url = format!(
            "{}/app/installations/{}/access_tokens",
            self.base(),
            numbered(id)?
        );
        let request = self.request(Method::Post, url);
        let request = match narrowing.body()? {
            Some(body) => request
                .header("Content-Type", SecretText::plain(media::JSON))
                .body(body),
            None => request,
        };
        Ok(Create::new(Forge::GitHub, request, token))
    }

    /// The flow that revokes the installation token this API carries, with
    /// itself.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo.
    pub fn revoke_installation_token(&self) -> Result<Revoking, Error> {
        self.apps()?;
        let url = format!("{}/installation/token", self.base());
        Ok(Revoking {
            request: self.request(Method::Delete, url),
        })
    }
}

#[cfg(test)]
mod tests;
