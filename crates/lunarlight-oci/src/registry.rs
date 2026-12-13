//! A registry, as its client reaches it: where it is asked, whom it may
//! send to for a token and for a blob, with what credential, and how much
//! of each answer is read.

use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_http::base::origin_of;
use lunarlight_http::{Authorization, Base, MediaReading, Plain};
use lunarlight_secret::{Secret, SecretText};

use crate::error::{Error, Kind};
use crate::manifest::MOST_MANIFEST;
use crate::reference::{DOCKER_HUB, Reference};

/// Where Docker Hub's registry answers, which its name `docker.io` does
/// not.
pub const DOCKER_HUB_API: &str = "https://registry-1.docker.io";

/// Where Docker Hub's registry sends its client for a token.
pub const DOCKER_HUB_AUTH: &str = "https://auth.docker.io";

/// Where Docker Hub's registry redirects a blob to.
pub const DOCKER_HUB_BLOBS: &str = "https://production.cloudflare.docker.com";

/// GitHub's container registry, as a reference names it.
pub const GHCR: &str = "ghcr.io";

/// Where GitHub's container registry redirects a blob to.
pub const GHCR_BLOBS: &str = "https://pkg-containers.githubusercontent.com";

/// The most bytes of a token service's answer read: a token and little
/// else.
pub const MOST_TOKEN: usize = 64 << 10;

/// The most bytes of one page of a tag listing read. A busy repository's
/// page of a thousand tags runs to tens of kilobytes.
pub const MOST_PAGE_BYTES: usize = 4 << 20;

/// The most tags a repository's listing reads, where the caller sets no
/// other.
pub const MOST_TAGS: usize = 10_000;

/// How many tags or repositories one page of a listing asks for, where the
/// caller sets no other.
pub const PAGE_TAGS: usize = 1_000;

/// The most repositories a registry's catalog reads, where the caller sets
/// no other.
pub const MOST_REPOSITORIES: usize = 10_000;

/// The most bytes of a blob read, where the caller sets no other and its
/// descriptor names no length.
pub const MOST_BLOB: usize = 32 << 20;

/// The most referrers of one manifest read, where the caller sets no
/// other: an image's signatures, attestations and bills of materials, for
/// every build it had.
pub const MOST_REFERRERS: usize = 1_000;

/// How much of what a registry answers is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    manifest: usize,
    tags: usize,
    repositories: usize,
    page: usize,
    blob: usize,
    referrers: usize,
}

/// [`MOST_MANIFEST`], [`MOST_TAGS`], [`MOST_REPOSITORIES`], [`PAGE_TAGS`],
/// [`MOST_BLOB`] and [`MOST_REFERRERS`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

impl Limits {
    /// The reader's own limits: [`MOST_MANIFEST`] of a manifest,
    /// [`MOST_TAGS`] of a repository's listing and [`MOST_REPOSITORIES`] of
    /// the catalog, each asked for [`PAGE_TAGS`] at a time,
    /// [`MOST_BLOB`] of a blob and [`MOST_REFERRERS`] of a manifest's
    /// referrers.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            manifest: MOST_MANIFEST,
            tags: MOST_TAGS,
            repositories: MOST_REPOSITORIES,
            page: PAGE_TAGS,
            blob: MOST_BLOB,
            referrers: MOST_REFERRERS,
        }
    }

    /// The same limits, reading at most `bytes` of a manifest, and never
    /// more than [`MOST_MANIFEST`], which no registry holds a manifest past.
    #[must_use]
    pub fn manifest(self, bytes: usize) -> Self {
        Self {
            manifest: bytes.min(MOST_MANIFEST),
            ..self
        }
    }

    /// The same limits, reading at most `tags` of a repository's listing.
    #[must_use]
    pub const fn tags(self, tags: usize) -> Self {
        Self { tags, ..self }
    }

    /// The same limits, reading at most `repositories` of the registry's
    /// catalog.
    #[must_use]
    pub const fn repositories(self, repositories: usize) -> Self {
        Self {
            repositories,
            ..self
        }
    }

    /// The same limits, asking for `tags` on each page of a listing, of
    /// tags or of repositories, and at least one.
    #[must_use]
    pub fn page(self, tags: usize) -> Self {
        Self {
            page: tags.max(1),
            ..self
        }
    }

    /// The same limits, reading at most `bytes` of a blob.
    #[must_use]
    pub const fn blob(self, bytes: usize) -> Self {
        Self {
            blob: bytes,
            ..self
        }
    }

    /// The most bytes of a manifest read.
    #[must_use]
    pub const fn most_manifest(self) -> usize {
        self.manifest
    }

    /// The most tags of a listing read.
    #[must_use]
    pub const fn most_tags(self) -> usize {
        self.tags
    }

    /// The most repositories of the catalog read.
    #[must_use]
    pub const fn most_repositories(self) -> usize {
        self.repositories
    }

    /// The most tags or repositories a page of a listing asks for.
    #[must_use]
    pub const fn most_page(self) -> usize {
        self.page
    }

    /// The same limits, reading at most `referrers` of a manifest's
    /// referrers.
    #[must_use]
    pub const fn referrers(self, referrers: usize) -> Self {
        Self { referrers, ..self }
    }

    /// The most bytes of a blob read.
    #[must_use]
    pub const fn most_blob(self) -> usize {
        self.blob
    }

    /// The most referrers of a manifest read.
    #[must_use]
    pub const fn most_referrers(self) -> usize {
        self.referrers
    }
}

/// How a session answers what a registry asks of it before it answers: the
/// scope a token is asked for, a `401` without a challenge it answers, and
/// a `403` to a request sent with a token.
///
/// By default a token is asked for the session's scopes, with the
/// challenge's beside them where it names another; a `401` with no
/// challenge this answers is refused; and a `403` to a request sent with a
/// token is answered with a token asked for again, as a registry refuses a
/// token that has ended. Each can be chosen otherwise, for a registry or a
/// caller that needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Answering {
    challenge_scope: bool,
    unchallenged: bool,
    forbidden: bool,
}

impl Answering {
    /// The default answers: a token of the session's scopes and the
    /// challenge's, a `401` without a challenge this answers refused, and a
    /// new token asked for on a `403`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            challenge_scope: false,
            unchallenged: false,
            forbidden: false,
        }
    }

    /// The same answers, asking a token for the scope the challenge names
    /// alone, where it names one, and for the session's where it names
    /// none: for a token service that issues a token for what the registry
    /// asked and refuses anything beside it.
    #[must_use]
    pub const fn challenge_scope(self) -> Self {
        Self {
            challenge_scope: true,
            ..self
        }
    }

    /// The same answers, handing a `401` that carries no challenge this
    /// answers back as the registry's answer, where it would be refused:
    /// one with no challenge, one that cannot be read, a `Bearer` one
    /// without a realm, or only those of other schemes. The flow then reads
    /// it as it reads any status it did not ask for, as
    /// [`Kind::Answered`] with `401`, so a caller tells a registry that
    /// says nothing of how to authenticate from one whose challenge was
    /// refused.
    #[must_use]
    pub const fn hand_back_unchallenged(self) -> Self {
        Self {
            unchallenged: true,
            ..self
        }
    }

    /// The same answers, handing a `403` to a request sent with a token
    /// back as the registry's answer, where a new token would be asked for:
    /// for a registry that answers `403` for what no token can give, so
    /// asking again costs a request and changes nothing.
    #[must_use]
    pub const fn hand_back_forbidden(self) -> Self {
        Self {
            forbidden: true,
            ..self
        }
    }

    /// Whether a token is asked for the challenge's scope alone, where it
    /// names one.
    #[must_use]
    pub const fn asks_challenge_scope(self) -> bool {
        self.challenge_scope
    }

    /// Whether a `401` without a challenge this answers is handed back.
    #[must_use]
    pub const fn hands_back_unchallenged(self) -> bool {
        self.unchallenged
    }

    /// Whether a `403` to a request sent with a token is handed back.
    #[must_use]
    pub const fn hands_back_forbidden(self) -> bool {
        self.forbidden
    }
}

/// A username and its password or token, which a registry or its token
/// service takes as HTTP Basic.
///
/// They are written as an `Authorization` value when they are given, and
/// held so, as a secret: its `Debug` shows the username alone. A username
/// that holds a `:`, or either that holds a control character, cannot be
/// carried by HTTP Basic and is refused there, so that no request of a
/// registry given credentials goes out without them.
#[derive(Debug, Clone)]
pub struct Credentials {
    username: String,
    basic: SecretText,
}

impl Credentials {
    /// `username` with `password`, which many registries take as a token.
    ///
    /// # Errors
    ///
    /// [`Kind::BadCredentials`] where `username` holds a `:`, or either a
    /// control character, which HTTP Basic cannot carry.
    pub fn new(username: &str, password: &Secret<String>) -> Result<Self, Error> {
        let basic = Authorization::basic_header(username, password)
            .ok_or(Error::new(Kind::BadCredentials))?;
        Ok(Self {
            username: username.to_owned(),
            basic,
        })
    }

    /// The username.
    #[must_use]
    pub fn username(&self) -> &str {
        &self.username
    }

    /// The credentials as an `Authorization` value of HTTP Basic, as
    /// `http` writes it, the encoded pair held as a secret.
    pub(crate) fn basic(&self) -> SecretText {
        self.basic.clone()
    }

    /// The name the password was given, which the encoded pair keeps, and
    /// a token issued for the credentials is named by.
    pub(crate) fn name(&self) -> Option<&str> {
        self.basic.secrets().find_map(Secret::name)
    }
}

/// A registry: where its client asks, which other origins it may follow
/// it to, and with what.
///
/// A registry sends its client to a token service for a token, and a blob
/// to storage of another origin. Neither is followed anywhere the registry
/// was not given: a token service is asked only at the registry's own
/// origin or at one [`trusting`](Self::trusting) names, as a credential
/// goes with the request, and a blob is redirected only to one
/// [`redirecting`](Self::redirecting) names. The client follows that
/// redirect, not this crate: send every request of the registry through a
/// client that follows redirects to [`redirects`](Self::redirects) alone,
/// such as `egress`'s `Egress::following` with those origins, which also
/// keeps the registry's credential from going along.
#[derive(Debug, Clone)]
pub struct Registry {
    base: String,
    issuers: Vec<String>,
    redirects: Vec<String>,
    account: Option<Credentials>,
    agent: Option<String>,
    limits: Limits,
    media: MediaReading,
    answering: Answering,
    clock: Option<Timed>,
}

/// The clock a registry's sessions time their tokens by, shown by no more
/// than that it is there.
#[derive(Clone)]
struct Timed(Arc<dyn Clock + Send>);

impl fmt::Debug for Timed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Clock")
    }
}

impl Registry {
    /// The registry `reference` names, reached over HTTPS, with what is
    /// known of the registries most images are on: Docker Hub is asked at
    /// [`DOCKER_HUB_API`], sends for a token to [`DOCKER_HUB_AUTH`] and for
    /// a blob to [`DOCKER_HUB_BLOBS`], and GitHub's registry sends for a
    /// blob to [`GHCR_BLOBS`].
    #[must_use]
    pub fn of(reference: &Reference) -> Self {
        let registry = reference.registry().to_ascii_lowercase();
        let (base, issuers, redirects) = match registry.as_str() {
            DOCKER_HUB => (
                DOCKER_HUB_API.to_owned(),
                vec![DOCKER_HUB_AUTH.to_owned()],
                vec![DOCKER_HUB_BLOBS.to_owned()],
            ),
            GHCR => (
                format!("https://{GHCR}"),
                Vec::new(),
                vec![GHCR_BLOBS.to_owned()],
            ),
            registry => (format!("https://{registry}"), Vec::new(), Vec::new()),
        };
        Self {
            base: origin_of(&base).unwrap_or(base),
            issuers,
            redirects,
            account: None,
            agent: None,
            limits: Limits::new(),
            media: MediaReading::Strict,
            answering: Answering::new(),
            clock: None,
        }
    }

    /// The registry at `base`, an origin over HTTP or HTTPS, such as
    /// `http://localhost:5000`, sending its client nowhere else.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is not an origin on its own: not an
    /// `http` or `https` URL with a host, or one with a user, a path, a
    /// query or a fragment.
    pub fn at(base: &str) -> Result<Self, Error> {
        Ok(Self {
            base: bare_origin(base)?,
            issuers: Vec::new(),
            redirects: Vec::new(),
            account: None,
            agent: None,
            limits: Limits::new(),
            media: MediaReading::Strict,
            answering: Answering::new(),
            clock: None,
        })
    }

    /// The same registry, which may also send its client for a token to
    /// each of `origins`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where one of `origins` is not an origin on its own.
    pub fn trusting<S: AsRef<str>>(
        mut self,
        origins: impl IntoIterator<Item = S>,
    ) -> Result<Self, Error> {
        for origin in origins {
            self.issuers.push(bare_origin(origin.as_ref())?);
        }
        Ok(self)
    }

    /// The same registry, which may also redirect a blob to each of
    /// `origins`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where one of `origins` is not an origin on its own.
    pub fn redirecting<S: AsRef<str>>(
        mut self,
        origins: impl IntoIterator<Item = S>,
    ) -> Result<Self, Error> {
        for origin in origins {
            self.redirects.push(bare_origin(origin.as_ref())?);
        }
        Ok(self)
    }

    /// The same registry, asked with `credentials` where it asks for one:
    /// its token service is sent them for a token, and a registry that
    /// takes HTTP Basic is sent them itself.
    #[must_use]
    pub fn credentials(mut self, credentials: Credentials) -> Self {
        self.account = Some(credentials);
        self
    }

    /// The same registry, told who asks by each request's `User-Agent`.
    #[must_use]
    pub fn identified(mut self, agent: &str) -> Self {
        self.agent = Some(agent.to_owned());
        self
    }

    /// The same registry, read within `limits`.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The same registry, whose sessions read the `Content-Type` a
    /// manifest is answered with as `reading` says: strictly, as RFC 9110
    /// writes one, unless a caller that has to take what some registries
    /// write asks for a lenient reading. A manifest that names its own
    /// media type is read by that, however the answer is read.
    #[must_use]
    pub const fn media(mut self, reading: MediaReading) -> Self {
        self.media = reading;
        self
    }

    /// The same registry, whose sessions answer its challenges and its
    /// refusals as `answering` says.
    #[must_use]
    pub const fn answering(mut self, answering: Answering) -> Self {
        self.answering = answering;
        self
    }

    /// The same registry, whose sessions read the time from `clock`: each
    /// asks for a token again [`TOKEN_MARGIN`](crate::TOKEN_MARGIN) before
    /// the token service said it ends, rather than once the registry
    /// refuses it, which costs a request that is refused and asked again.
    ///
    /// Without a clock a token is sent until the registry refuses it.
    #[must_use]
    pub fn clock(mut self, clock: impl Clock + Send + 'static) -> Self {
        self.clock = Some(Timed(Arc::new(clock)));
        self
    }

    /// Its origin, which every request but a token's and a redirected
    /// blob's is sent to: `https://ghcr.io`.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// The origins beside its own it may send its client to for a token.
    #[must_use]
    pub fn issuers(&self) -> &[String] {
        &self.issuers
    }

    /// The origins it may redirect a blob to, which the client that sends
    /// its requests follows a redirect to and to nowhere else.
    #[must_use]
    pub fn redirects(&self) -> &[String] {
        &self.redirects
    }

    /// The limits it is read within.
    #[must_use]
    pub const fn read_within(&self) -> &Limits {
        &self.limits
    }

    /// How the `Content-Type` a manifest is answered with is read.
    #[must_use]
    pub const fn media_reading(&self) -> MediaReading {
        self.media
    }

    /// How its sessions answer its challenges and its refusals.
    #[must_use]
    pub const fn answering_with(&self) -> Answering {
        self.answering
    }

    pub(crate) const fn credentials_given(&self) -> Option<&Credentials> {
        self.account.as_ref()
    }

    /// Now, where it was given a clock.
    pub(crate) fn now(&self) -> Option<Timestamp> {
        self.clock.as_ref().map(|Timed(clock)| clock.now())
    }

    pub(crate) fn agent(&self) -> Option<&str> {
        self.agent.as_deref()
    }

    /// Whether `origin` may hand out its tokens: its own, or one it was
    /// given.
    pub(crate) fn hands_out_tokens(&self, origin: &str) -> bool {
        origin == self.base || self.issuers.iter().any(|token| token == origin)
    }
}

/// `entry` as the origin it names, where it is an origin on its own, over
/// `https` or plain `http`, as `http`'s [`Base`] reads one, and written as
/// every origin this crate compares is, by [`origin_of`].
fn bare_origin(entry: &str) -> Result<String, Error> {
    Base::new(entry, Plain::Allowed)
        .ok()
        .filter(Base::is_origin)
        .map(|base| base.origin())
        .ok_or_else(|| Error::new(Kind::BadUrl))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docker_hub_and_github_are_reached_where_they_answer() {
        let hub = Registry::of(&Reference::parse("alpine").unwrap());
        assert_eq!(hub.base(), DOCKER_HUB_API);
        assert_eq!(hub.issuers(), [DOCKER_HUB_AUTH]);
        assert_eq!(hub.redirects(), [DOCKER_HUB_BLOBS]);
        assert!(hub.hands_out_tokens(DOCKER_HUB_AUTH));
        assert!(hub.hands_out_tokens(DOCKER_HUB_API));
        assert!(!hub.hands_out_tokens("https://auth.example"));

        let github = Registry::of(&Reference::parse("ghcr.io/owner/app").unwrap());
        assert_eq!(github.base(), "https://ghcr.io");
        assert_eq!(github.issuers(), [] as [String; 0]);
        assert_eq!(github.redirects(), [GHCR_BLOBS]);
        let capitals = Registry::of(&Reference::parse("GHCR.IO/owner/app").unwrap());
        assert_eq!(capitals.base(), "https://ghcr.io");
        assert_eq!(capitals.redirects(), [GHCR_BLOBS]);

        let other = Registry::of(&Reference::parse("Registry.Example:443/app").unwrap());
        assert_eq!(other.base(), "https://registry.example");
        assert_eq!(other.redirects(), [] as [String; 0]);
        let local = Registry::of(&Reference::parse("[::1]:5000/app").unwrap());
        assert_eq!(local.base(), "https://[::1]:5000");
    }

    #[test]
    fn a_registry_and_its_origins_are_origins_on_their_own() {
        let registry = Registry::at("http://LOCALHOST:5000/")
            .unwrap()
            .trusting(["https://auth.example:443"])
            .unwrap()
            .redirecting(["https://blobs.example"])
            .unwrap();
        assert_eq!(registry.base(), "http://localhost:5000");
        assert_eq!(registry.issuers(), ["https://auth.example"]);
        assert_eq!(registry.redirects(), ["https://blobs.example"]);
        for refused in [
            "localhost:5000",
            "ftp://registry.example",
            "https://user@registry.example",
            "https://:pass@registry.example",
            "https://registry.example/v2",
            "https://registry.example/?a",
            "https://registry.example/#a",
            "not a url",
        ] {
            assert_eq!(
                Registry::at(refused)
                    .map(|_| ())
                    .map_err(|error| error.reason()),
                Err(Kind::BadUrl),
                "{refused}"
            );
            assert!(registry.clone().trusting([refused]).is_err(), "{refused}");
            assert!(
                registry.clone().redirecting([refused]).is_err(),
                "{refused}"
            );
        }
    }

    #[test]
    fn what_it_is_asked_with_is_its_callers() {
        let credentials = Credentials::new("robot", &Secret::new("hunter2".to_owned())).unwrap();
        assert_eq!(credentials.username(), "robot");
        let shown = format!("{credentials:?}");
        assert!(!shown.contains("hunter2") && !shown.contains("cm9ib3Q6aHVudGVyMg"));
        assert_eq!(
            credentials.basic().expose().as_str(),
            "Basic cm9ib3Q6aHVudGVyMg=="
        );
        assert_eq!(credentials.basic().redacted(), "Basic [REDACTED]");
        assert_eq!(credentials.name(), None);
        let named = Credentials::new("robot", &Secret::named("REGISTRY_TOKEN", "hunter2")).unwrap();
        assert_eq!(named.name(), Some("REGISTRY_TOKEN"));
        for (username, password) in [
            ("ro:bot", "hunter2"),
            ("ro\nbot", "pw"),
            ("robot", "hunter\r2"),
        ] {
            assert_eq!(
                Credentials::new(username, &Secret::new(password.to_owned()))
                    .map(|_| ())
                    .map_err(|error| error.reason()),
                Err(Kind::BadCredentials),
                "{username:?}"
            );
        }
        let limits = Limits::default()
            .manifest(usize::MAX)
            .tags(5)
            .page(0)
            .blob(9);
        let registry = Registry::at("https://registry.example")
            .unwrap()
            .credentials(credentials)
            .identified("agent/1")
            .limits(limits);
        assert_eq!(
            registry.credentials_given().map(Credentials::username),
            Some("robot")
        );
        assert_eq!(registry.agent(), Some("agent/1"));
        assert!(!format!("{registry:?}").contains("hunter2"));
        let timed = registry
            .clone()
            .clock(lunarlight_testkit::FakeClock::default());
        assert!(format!("{timed:?}").contains("clock: Some(Clock)"));
        let read = registry.read_within();
        assert_eq!(read.most_manifest(), MOST_MANIFEST);
        assert_eq!(read.most_tags(), 5);
        assert_eq!(read.most_page(), 1);
        assert_eq!(read.most_blob(), 9);
        assert_eq!(Limits::default().manifest(10).most_manifest(), 10);
        assert_eq!(Limits::default().page(7).most_page(), 7);
        assert_eq!(Limits::default().most_blob(), MOST_BLOB);
        assert_eq!(Limits::default().most_tags(), MOST_TAGS);
        assert_eq!(Limits::default().most_page(), PAGE_TAGS);
        assert_eq!(Limits::default().most_referrers(), MOST_REFERRERS);
        assert_eq!(Limits::default().referrers(3).most_referrers(), 3);
        assert_eq!(Limits::new(), Limits::default());
    }

    #[test]
    fn each_answer_is_chosen_on_its_own() {
        let default = Answering::default();
        assert_eq!(default, Answering::new());
        assert!(!default.asks_challenge_scope());
        assert!(!default.hands_back_unchallenged());
        assert!(!default.hands_back_forbidden());
        let scoped = Answering::new().challenge_scope();
        assert!(scoped.asks_challenge_scope());
        assert!(!scoped.hands_back_unchallenged() && !scoped.hands_back_forbidden());
        let unchallenged = Answering::new().hand_back_unchallenged();
        assert!(unchallenged.hands_back_unchallenged());
        assert!(!unchallenged.asks_challenge_scope() && !unchallenged.hands_back_forbidden());
        let forbidden = Answering::new().hand_back_forbidden();
        assert!(forbidden.hands_back_forbidden());
        assert!(!forbidden.asks_challenge_scope() && !forbidden.hands_back_unchallenged());
        let registry = Registry::at("https://registry.example").unwrap();
        assert_eq!(registry.answering_with(), Answering::new());
        assert_eq!(registry.answering(forbidden).answering_with(), forbidden);
    }
}
