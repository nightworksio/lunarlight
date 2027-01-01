//! A registry, as its client reaches it: where it is asked, whom it may
//! send to for a token and for a blob, with what credential, and how much
//! of each answer is read.

use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_http::base::origin_of;
use lunarlight_http::{Authorization, Base, MediaReading, Plain};
use lunarlight_secret::{Bound, Secret, SecretText};

use crate::error::{Error, Kind};
use crate::manifest::MOST_MANIFEST;
use crate::reference::{DOCKER_HUB, Reference};

/// Where Docker Hub's registry answers, which its name `docker.io` does
/// not.
pub const DOCKER_HUB_API: &str = "https://registry-1.docker.io";

/// Where Docker Hub's registry sends its client for a token.
pub const DOCKER_HUB_AUTH: &str = "https://auth.docker.io";

/// Where Docker Hub's registry redirects a blob to: the storage it serves
/// blobs from through Cloudflare, and through Amazon's network.
pub const DOCKER_HUB_BLOBS: &[&str] = &[
    "https://production.cloudflare.docker.com",
    "https://production.cloudfront.docker.com",
];

/// GitHub's container registry, as a reference names it.
pub const GHCR: &str = "ghcr.io";

/// Where GitHub's container registry redirects a blob to.
pub const GHCR_BLOBS: &[&str] = &["https://pkg-containers.githubusercontent.com"];

/// Red Hat's registry, as a reference names it.
pub const QUAY: &str = "quay.io";

/// Where Quay redirects a blob to: each host of its content network, as Red
/// Hat's list of what a firewall lets through names them
/// (<https://access.redhat.com/articles/7084334>). Red Hat adds to that list,
/// so a host it names later is one the caller
/// [adds](Registry::redirecting).
pub const QUAY_BLOBS: &[&str] = &[
    "https://cdn.quay.io",
    "https://cdn01.quay.io",
    "https://cdn02.quay.io",
    "https://cdn03.quay.io",
    "https://cdn04.quay.io",
    "https://cdn05.quay.io",
    "https://cdn06.quay.io",
];

/// Microsoft's registry, as a reference names it.
pub const MCR: &str = "mcr.microsoft.com";

/// What Microsoft's registry redirects a blob to a host below: a region's,
/// such as `westeurope.data.mcr.microsoft.com`. Microsoft's list of what a
/// firewall lets through names the whole family, `*.data.mcr.microsoft.com`,
/// and adds regions to it
/// (<https://github.com/microsoft/containerregistry/blob/main/docs/mcr-endpoints-guidance.md>).
pub const MCR_BLOBS_BELOW: &[&str] = &["https://data.mcr.microsoft.com"];

/// Amazon's public registry, as a reference names it.
pub const ECR_PUBLIC: &str = "public.ecr.aws";

/// Where Amazon's public registry redirects a blob to: the one host of
/// Amazon's `CloudFront` that Amazon's own documentation names for images on
/// it, those of EKS Anywhere and EKS Distro
/// (<https://anywhere.eks.amazonaws.com/docs/getting-started/vsphere/vsphere-prereq/>).
///
/// Amazon documents none for every image, and may serve one from another
/// host. The flow then ends as [`Kind::Redirected`] with that host, which the
/// caller [adds](Registry::redirecting) where it knows it to be Amazon's. It
/// is never added as a family: anybody can have a host below
/// `cloudfront.net`.
pub const ECR_PUBLIC_BLOBS: &[&str] = &["https://d2glxqk2uabbnd.cloudfront.net"];

/// The most bytes of a token service's answer read: a token and little
/// else.
pub const MOST_TOKEN: usize = 64 << 10;

/// The most bytes of one page of a listing read, where the caller sets no
/// other. A busy repository's page of a thousand tags runs to tens of
/// kilobytes.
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
///
/// Every bound is a number: one can be raised, and never removed, so no
/// answer is read without an end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    manifest: usize,
    tags: usize,
    repositories: usize,
    page: usize,
    page_bytes: usize,
    blob: usize,
    referrers: usize,
    /// Whether a manifest is read past [`MOST_MANIFEST`], to the bound set.
    lifted: bool,
}

/// [`MOST_MANIFEST`], [`MOST_TAGS`], [`MOST_REPOSITORIES`], [`PAGE_TAGS`],
/// [`MOST_PAGE_BYTES`], [`MOST_BLOB`] and [`MOST_REFERRERS`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

impl Limits {
    /// The reader's own limits: [`MOST_MANIFEST`] of a manifest,
    /// [`MOST_TAGS`] of a repository's listing and [`MOST_REPOSITORIES`] of
    /// the catalog, each asked for [`PAGE_TAGS`] at a time and read
    /// [`MOST_PAGE_BYTES`] a page, [`MOST_BLOB`] of a blob and
    /// [`MOST_REFERRERS`] of a manifest's referrers.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            manifest: MOST_MANIFEST,
            tags: MOST_TAGS,
            repositories: MOST_REPOSITORIES,
            page: PAGE_TAGS,
            page_bytes: MOST_PAGE_BYTES,
            blob: MOST_BLOB,
            referrers: MOST_REFERRERS,
            lifted: false,
        }
    }

    /// The same limits, reading at most `bytes` of a manifest, and never
    /// more than [`MOST_MANIFEST`], which the distribution specification
    /// asks every registry to take, unless the cap is
    /// [lifted](Self::manifest_cap_lifted).
    #[must_use]
    pub const fn manifest(self, bytes: usize) -> Self {
        Self {
            manifest: bytes,
            ..self
        }
    }

    /// The same limits, reading a manifest to the bound
    /// [`manifest`](Self::manifest) sets even past [`MOST_MANIFEST`]: for a
    /// registry that holds manifests longer than the distribution
    /// specification asks every registry to take. The bound stays the
    /// number set, so a manifest is never read without an end.
    #[must_use]
    pub const fn manifest_cap_lifted(self) -> Self {
        Self {
            lifted: true,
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

    /// The same limits, reading at most `bytes` of each page of a listing,
    /// of tags, of repositories or of referrers.
    #[must_use]
    pub const fn page_bytes(self, bytes: usize) -> Self {
        Self {
            page_bytes: bytes,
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

    /// The most bytes of a manifest read: the bound set, within
    /// [`MOST_MANIFEST`] unless the cap is lifted.
    #[must_use]
    pub fn most_manifest(self) -> usize {
        if self.lifted {
            self.manifest
        } else {
            self.manifest.min(MOST_MANIFEST)
        }
    }

    /// Whether a manifest is read past [`MOST_MANIFEST`], to the bound
    /// set.
    #[must_use]
    pub const fn lifts_manifest_cap(self) -> bool {
        self.lifted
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

    /// The most bytes of a page of a listing read.
    #[must_use]
    pub const fn most_page_bytes(self) -> usize {
        self.page_bytes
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

/// How strictly the entries of an index are read: those of an image
/// index, and of the referrers API's listing, which is one.
///
/// The image specification gives each entry a media type, a digest and a
/// length, and each manifest its `schemaVersion`, and a strict reading
/// refuses a manifest that leaves any out, or names a digest of an
/// algorithm that cannot be checked. A lenient one reads what some
/// registries write: a manifest without `schemaVersion`, and an index
/// whose entries are not all read as descriptors. An entry without its
/// media type or its length, or with a digest of another algorithm, is
/// passed over, as nothing that is not followed needs them; and where the
/// entry an index is resolved to is one, it is refused as a strict reading
/// refuses it, so the content followed is held to all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum EntryReading {
    /// Every entry read as the image specification writes one.
    #[default]
    Strict,
    /// An entry that is no descriptor passed over, and a manifest without
    /// `schemaVersion` read.
    Lenient,
}

/// How a listing of tags or of repositories is paged.
///
/// The distribution specification pages by a page's `Link` to the next,
/// and a registry that gives none is asked for the page after the last
/// entry of a full page, by `last`. Some write a `Link` that cannot be
/// followed: malformed, or to another origin, where the registry's
/// credential would follow it. Those are paged by `last` alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum PageBy {
    /// By each page's `Link`, and by the last entry of a full page where it
    /// gives none.
    #[default]
    Link,
    /// By the last entry of a page alone, after a full page or one whose
    /// `Link` names a next page, wherever it names it, or cannot be read. A
    /// registry answers fewer entries than it was asked for only where it
    /// has no more or gives a `Link`, so a short page whose `Link` cannot be
    /// read may not be the last, and the page after it is asked for.
    Last,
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
///
/// A password bound to hosts, as `lunarlight_secret` binds one, is sent to
/// those hosts alone, and so is a token issued for it. A registry's token
/// service is often on another host than the registry, and is asked with
/// the credentials: its host is one the password is bound to, beside the
/// registry's, or the request to it is one no client sends.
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

    /// The hosts the password was bound to, which the encoded pair keeps,
    /// and a token issued for the credentials is bound to.
    pub(crate) fn bound(&self) -> Option<Bound> {
        self.basic.bound()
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
/// [`redirecting`](Self::redirecting) names, or to a host below one
/// [`redirecting_below`](Self::redirecting_below) names. A client may follow that
/// redirect, such as `egress`'s `Egress::following` with
/// [`redirects`](Self::redirects), which keeps the registry's credential
/// from going along; and a redirect the client hands back is followed by
/// the blob's flow, to the registry's own origin with its credential and
/// to one of its redirects, or a host below one, without it.
#[derive(Debug, Clone)]
pub struct Registry {
    base: String,
    origin: String,
    issuers: Vec<String>,
    redirects: Vec<String>,
    /// The origins it may redirect a blob to any host below.
    families: Vec<String>,
    account: Option<Credentials>,
    agent: Option<String>,
    limits: Limits,
    media: MediaReading,
    entries: EntryReading,
    paging: PageBy,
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
    /// a blob to [`DOCKER_HUB_BLOBS`]. For a blob, GitHub's registry sends to
    /// [`GHCR_BLOBS`], Quay to [`QUAY_BLOBS`], Microsoft's to a host below
    /// [`MCR_BLOBS_BELOW`] and Amazon's public one to [`ECR_PUBLIC_BLOBS`].
    #[must_use]
    pub fn of(reference: &Reference) -> Self {
        let registry = reference.registry().to_ascii_lowercase();
        let none: &[&str] = &[];
        let (redirects, families) = match registry.as_str() {
            DOCKER_HUB => (DOCKER_HUB_BLOBS, none),
            GHCR => (GHCR_BLOBS, none),
            QUAY => (QUAY_BLOBS, none),
            MCR => (none, MCR_BLOBS_BELOW),
            ECR_PUBLIC => (ECR_PUBLIC_BLOBS, none),
            _ => (none, none),
        };
        let (base, issuers) = match registry.as_str() {
            DOCKER_HUB => (DOCKER_HUB_API.to_owned(), vec![DOCKER_HUB_AUTH.to_owned()]),
            registry => (format!("https://{registry}"), Vec::new()),
        };
        let owned = |listed: &[&str]| listed.iter().copied().map(str::to_owned).collect();
        let base = origin_of(&base).unwrap_or(base);
        Self {
            issuers,
            redirects: owned(redirects),
            families: owned(families),
            ..Self::below(base.clone(), base)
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
        let origin = bare_origin(base)?;
        Ok(Self::below(origin.clone(), origin))
    }

    /// The registry whose API is under `base`, a URL over HTTP or HTTPS
    /// that may have a path, such as `https://proxy.example/registry`, its
    /// requests sent to `<base>/v2/…`, and its client sent nowhere else.
    /// Its origin is what a page, an upload and a redirect are held to, as
    /// a registry's credential is the origin's.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is not an `http` or `https` URL with a
    /// host, has a user, a query or a fragment, or has a path a client
    /// would not send as it is written: one with a `\`, a byte that is not
    /// printable ASCII or a dot segment.
    pub fn under(base: &str) -> Result<Self, Error> {
        let read = Base::new(base, Plain::Allowed).map_err(|_| Error::new(Kind::BadUrl))?;
        let origin = read.origin();
        let under = format!("{origin}{}", read.path().trim_end_matches('/'));
        if !read.holds(&format!("{under}/v2/")) {
            return Err(Error::new(Kind::BadUrl));
        }
        Ok(Self::below(under, origin))
    }

    /// The registry under `base`, at `origin`, sending its client nowhere
    /// else.
    fn below(base: String, origin: String) -> Self {
        Self {
            base,
            origin,
            issuers: Vec::new(),
            redirects: Vec::new(),
            families: Vec::new(),
            account: None,
            agent: None,
            limits: Limits::new(),
            media: MediaReading::Strict,
            entries: EntryReading::Strict,
            paging: PageBy::Link,
            answering: Answering::new(),
            clock: None,
        }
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

    /// The same registry, which may also redirect a blob to any host below
    /// each of `origins`, by the same scheme and port: `https://data.example`
    /// lets `https://eu.data.example` through, and neither
    /// `https://data.example` itself nor `https://otherdata.example`.
    ///
    /// Only a domain whose every host is the registry's own is one to name
    /// here. Below one that hands its hosts out, as a content network's or a
    /// storage service's does, anybody can have one, so each of those is
    /// named on its own by [`redirecting`](Self::redirecting).
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where one of `origins` is not an origin on its own,
    /// or its host has no host below it that is somebody's own: an address,
    /// or a name of one label.
    pub fn redirecting_below<S: AsRef<str>>(
        mut self,
        origins: impl IntoIterator<Item = S>,
    ) -> Result<Self, Error> {
        for origin in origins {
            let origin = bare_origin(origin.as_ref())?;
            if domain(&origin).is_none() {
                return Err(Error::new(Kind::BadUrl));
            }
            self.families.push(origin);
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

    /// The same registry, whose sessions read the entries of an index as
    /// `reading` says: strictly, as the image specification writes them,
    /// unless a caller that has to take what some registries write asks
    /// for a lenient reading.
    #[must_use]
    pub const fn entries(mut self, reading: EntryReading) -> Self {
        self.entries = reading;
        self
    }

    /// The same registry, whose listings of tags and of repositories are
    /// paged as `paging` says.
    #[must_use]
    pub const fn page_by(mut self, paging: PageBy) -> Self {
        self.paging = paging;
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

    /// Where its API is: its origin, or the URL it is
    /// [`under`](Self::under), its `/` at the end left out, such as
    /// `https://ghcr.io`. Every request but a token's and a redirected
    /// blob's is sent below it, to `<base>/v2/…`.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Its origin, such as `https://ghcr.io`: what a listing's next page,
    /// an upload and a blob's redirect are held to, and where it hands out
    /// its own tokens.
    #[must_use]
    pub fn origin(&self) -> &str {
        &self.origin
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

    /// The origins it may redirect a blob to any host below. A client that
    /// follows a redirect to the origins it was given alone hands such a
    /// redirect back, and the blob's flow follows it.
    #[must_use]
    pub fn redirects_below(&self) -> &[String] {
        &self.families
    }

    /// Whether it may redirect a blob to `origin`, an origin as
    /// [`origin_of`] writes one: one of its redirects, or a host below one of
    /// its families.
    pub(crate) fn stores_at(&self, origin: &str) -> bool {
        self.redirects.iter().any(|listed| listed == origin)
            || self.families.iter().any(|family| below(origin, family))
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

    /// How the entries of an index are read.
    #[must_use]
    pub const fn entry_reading(&self) -> EntryReading {
        self.entries
    }

    /// How its listings of tags and of repositories are paged.
    #[must_use]
    pub const fn paged_by(&self) -> PageBy {
        self.paging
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
        origin == self.origin || self.issuers.iter().any(|token| token == origin)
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

/// `origin`'s scheme, and what follows it: its host, with a port where it
/// names one.
fn halves(origin: &str) -> Option<(&str, &str)> {
    origin.split_once("://")
}

/// The domain of `origin` that other hosts are below, where it is one: a name
/// of two labels or more, and no address.
fn domain(origin: &str) -> Option<&str> {
    let (_, place) = halves(origin)?;
    let host = place.split(':').next()?;
    // An origin writes an address of the fourth version as four numbers, and
    // one of the sixth in brackets; no domain's last label is a number.
    let (_, last) = host.trim_end_matches('.').rsplit_once('.')?;
    (!host.starts_with('[') && !last.bytes().all(|byte| byte.is_ascii_digit())).then_some(host)
}

/// Whether `origin` is that of a host below `family`'s, by its scheme and
/// its port.
fn below(origin: &str, family: &str) -> bool {
    let (Some((scheme, place)), Some((of, domain))) = (halves(origin), halves(family)) else {
        return false;
    };
    let label = place
        .strip_suffix(domain)
        .and_then(|rest| rest.strip_suffix('.'));
    scheme == of && label.is_some_and(|label| !label.is_empty())
}

#[cfg(test)]
mod tests;
