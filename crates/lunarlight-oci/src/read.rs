//! Reading a repository: its tags, a manifest, the image of a platform, and
//! a blob, each checked against what it was asked for by.

use std::fmt;

use jiff::Timestamp;
use lunarlight_http::base::{has_login, origin_of};
use lunarlight_http::{Flow, Method, Request, Response, Step, TooLong, status};
use lunarlight_json::strict::{self, Mark};
use lunarlight_secret::SecretText;
use lunarlight_version::Tag;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::digest::{Algorithm, Digest};
use crate::error::{Error, Kind};
use crate::flow::{Asking, joined, led_to};
use crate::listing::{Listed, Listing, Paging};
use crate::manifest::{Image, Index, Manifest};
use crate::media;
use crate::platform::Platform;
use crate::reference::{tag_of, target_of};
use crate::registry::Registry;
use crate::session::{Answer, Session};

/// The statuses a registry redirects a blob with.
const REDIRECTS: [u16; 5] = [301, 302, 303, 307, 308];

/// How deep a registry's JSON is read: past what a manifest, an index, a
/// token's answer or a page nests by far, and as deep as most JSON readers
/// stop at.
const MOST_DEPTH: usize = 128;

/// The most redirects a blob's request follows: a registry sends a blob to
/// its storage once, and storage may send it on, so a few are room for both
/// and a loop ends.
const MOST_REDIRECTS: usize = 5;

impl Session {
    /// The flow that lists every tag of the repository, page by page: by
    /// each page's `Link` to the next where it gives one, and else by the
    /// last tag of a full page, as the distribution specification pages,
    /// or as the registry's [`PageBy`](crate::PageBy) says. It finds
    /// nothing where the registry has no such repository.
    #[must_use]
    pub fn tags(&mut self) -> Tags<'_> {
        let page = self.registry().read_within().most_page();
        let paging = self.tags_paging(page);
        Tags {
            session: self,
            paging,
        }
    }

    /// The paging of the repository's tags, `page` tags a page.
    fn tags_paging(&self, page: usize) -> Paging<Tag> {
        let most = self.registry().read_within().most_tags();
        Paging::new(self, &self.url("/tags/list"), page, most)
    }

    /// The flow that reads the manifest `target`, a tag or a digest, as
    /// [`Fetched`]. It finds nothing where the registry has none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadTag`], [`Kind::BadDigest`] or
    /// [`Kind::UnsupportedAlgorithm`] where `target` is neither a tag nor
    /// a digest that can be checked.
    pub fn manifest(&mut self, target: &str) -> Result<Fetch<'_>, Error> {
        let reading = Reading::new(self, target_of(target)?, None);
        Ok(Fetch {
            session: self,
            reading,
        })
    }

    /// The flow that reads the image manifest of `platform` that `target`,
    /// a tag or a digest, names: the manifest itself where it is an image,
    /// or the one its index lists for the platform.
    ///
    /// # Errors
    ///
    /// As [`manifest`](Self::manifest) refuses `target`.
    pub fn image(&mut self, target: &str, platform: Platform) -> Result<Resolve<'_>, Error> {
        let reading = Reading::new(self, target_of(target)?, None);
        Ok(Resolve {
            session: self,
            platform,
            reading,
            index: None,
        })
    }

    /// The flow that reads the blob `digest` addresses, `size` bytes long
    /// where its descriptor says so, and checks the bytes against both. It
    /// finds nothing where the registry has no such blob.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLong`] where `size` is more than the registry's limits
    /// read of a blob.
    pub fn blob(&mut self, digest: &Digest, size: Option<u64>) -> Result<Blob<'_>, Error> {
        let stored = Stored::new(self, digest, size)?;
        Ok(Blob {
            session: self,
            stored,
        })
    }
}

impl Session {
    /// The flow that asks whether the repository holds the blob `digest`
    /// addresses, with a `HEAD`, which reads none of it. It finds the
    /// blob's length, as the registry says it, or nothing where the
    /// registry has no such blob: what a push asks before it uploads a
    /// blob it may not need to.
    #[must_use]
    pub fn exists(&mut self, digest: &Digest) -> Exists<'_> {
        let url = self.url(&format!("/blobs/{digest}"));
        let following = Following::new(self, Method::Head, url, None);
        Exists {
            session: self,
            following,
            digest: digest.clone(),
        }
    }
}

/// The flow of [`Session::tags`]: every tag, in the order the registry
/// lists them, with the `Date` of its first page.
pub struct Tags<'s> {
    session: &'s mut Session,
    paging: Paging<Tag>,
}

impl Tags<'_> {
    /// The same flow, reading the first page of the listing alone, asked
    /// for `n` tags, and at least one: what a probe of a repository asks,
    /// and no more. Its [`Listing::more`] says whether the registry lists
    /// more.
    #[must_use]
    pub fn first_page(self, n: usize) -> Self {
        let paging = self.session.tags_paging(n).alone();
        Self { paging, ..self }
    }
}

impl fmt::Debug for Tags<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tags")
            .field("session", &self.session)
            .field("paging", &self.paging)
            .finish()
    }
}

/// One page of a tag listing, as it is written.
#[derive(Deserialize)]
struct Page {
    tags: Option<Vec<String>>,
}

/// A tag a repository lists.
impl Listed for Tag {
    fn page(body: &[u8], _: &Registry) -> Result<Vec<Self>, Error> {
        let page: Page = json(body)?;
        page.tags
            .unwrap_or_default()
            .iter()
            .map(|tag| tag_of(tag))
            .collect()
    }

    fn name(&self) -> String {
        self.to_string()
    }
}

impl Flow for Tags<'_> {
    type Output = Option<Listing<Tag>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.paging.start()
    }

    /// # Errors
    ///
    /// Where the registry answers a status that is no listing, a page that
    /// is too long or not a listing, a tag that is not one or one it
    /// listed before, more tags than are read, or a next page at another
    /// origin.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        self.paging.answer(self.session, response)
    }
}

/// The body of a response that answered what was asked: a success, read
/// whole.
pub(crate) fn read_body(response: &Response) -> Result<&[u8], Error> {
    if !response.succeeded() {
        return Err(Error::answered(Kind::Answered, response.status));
    }
    response
        .body
        .as_deref()
        .ok_or_else(|| TooLong::new(response.most).into())
}

/// `body` read whole as a `T`, where it is one JSON value in which no
/// object has a key twice.
///
/// Of two members with one key some readers take the first and others the
/// last, and an annotation is what tells a referrer from an image, so a
/// manifest that names one twice says two things to two readers of one
/// digest. The bounded reader takes it first, so that no depth makes the
/// value's reader recurse past [`MOST_DEPTH`]: the two steps of `json`'s
/// reader of a stranger's text. Its length is what the request bounded.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not UTF-8, not JSON, deeper than is
/// read, starts with a byte order mark, names a key twice, or is not a
/// `T`.
pub(crate) fn json<T: DeserializeOwned>(body: &[u8]) -> Result<T, Error> {
    let malformed = || Error::new(Kind::Malformed);
    let text = std::str::from_utf8(body).map_err(|_| malformed())?;
    let limits = lunarlight_json::Limits::default()
        .bytes(body.len())
        .depth(MOST_DEPTH);
    strict::unique(text, limits, Mark::Refused).map_err(|_| malformed())
}

/// A manifest, as a registry answered it: its digest, computed over its
/// bytes, what it says, the bytes, and when the registry answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    digest: Digest,
    manifest: Manifest,
    bytes: Vec<u8>,
    date: Option<Timestamp>,
}

impl Fetched {
    /// The digest of its bytes: the one it was asked for by, where that was
    /// a digest, and its SHA-256 otherwise. Never the one the registry
    /// says, which is its claim and not the fact.
    #[must_use]
    pub const fn digest(&self) -> &Digest {
        &self.digest
    }

    /// What it says.
    #[must_use]
    pub const fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Its bytes, as the registry answered them, which its digest is of.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The `Date` the registry answered it with, where it gave one that can
    /// be read: when the tag named it, by the registry's own clock.
    #[must_use]
    pub const fn date(&self) -> Option<Timestamp> {
        self.date
    }
}

/// Reading one manifest.
#[derive(Debug)]
pub(crate) struct Reading {
    asking: Asking,
    wanted: Option<Digest>,
    size: Option<u64>,
}

impl Reading {
    /// Reading the manifest of `target`, `size` bytes long where a
    /// descriptor says so.
    pub(crate) fn new(session: &Session, target: Result<Digest, Tag>, size: Option<u64>) -> Self {
        let (wanted, named) = match target {
            Ok(digest) => {
                let named = digest.to_string();
                (Some(digest), named)
            }
            Err(tag) => (None, tag.to_string()),
        };
        let most = session.registry().read_within().most_manifest();
        let bound = size
            .and_then(|size| usize::try_from(size).ok())
            .map_or(most, |size| size.min(most));
        let request = session
            .request(
                Method::Get,
                SecretText::plain(session.url(&format!("/manifests/{named}"))),
            )
            .accepting(media::ACCEPT)
            .at_most(bound);
        Self {
            asking: Asking::new(session, request),
            wanted,
            size,
        }
    }

    /// The request to send first.
    pub(crate) fn first(&self) -> Request {
        self.asking.first()
    }

    /// The manifest, or the request that comes before it, or nothing where
    /// the registry has none.
    pub(crate) fn answer(
        &mut self,
        session: &mut Session,
        response: Response,
    ) -> Result<Step<Option<Fetched>>, Error> {
        let response = match self.asking.answer(session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        let body = read_body(&response)?;
        checked(body, self.size)?;
        let digest = match &self.wanted {
            Some(wanted) => wanted.check(body).map(|()| wanted.clone())?,
            None => Digest::of(Algorithm::Sha256, body),
        };
        let content_type = response.headers.get("content-type").map(SecretText::expose);
        let manifest = Manifest::of(
            body,
            content_type.as_deref().map(String::as_str),
            session.registry(),
        )?;
        Ok(Step::Done(Some(Fetched {
            digest,
            manifest,
            bytes: body.to_vec(),
            date: response.date(),
        })))
    }
}

/// Whether `body` is `size` bytes long, where a descriptor says so.
fn checked(body: &[u8], size: Option<u64>) -> Result<(), Error> {
    match size {
        Some(size) if u64::try_from(body.len()).ok() != Some(size) => {
            Err(Error::new(Kind::WrongSize))
        }
        _ => Ok(()),
    }
}

/// The flow of [`Session::manifest`].
#[derive(Debug)]
pub struct Fetch<'s> {
    session: &'s mut Session,
    reading: Reading,
}

impl Flow for Fetch<'_> {
    type Output = Option<Fetched>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.reading.asking.first()
    }

    /// # Errors
    ///
    /// Where the registry answers a status that is no manifest, a manifest
    /// that cannot be read, or content whose digest is not the one asked
    /// for.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        self.reading.answer(self.session, response)
    }
}

/// The image of a platform, and the index it was chosen from, where it was
/// chosen from one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    index: Option<(Digest, Index)>,
    digest: Digest,
    image: Image,
}

impl Resolved {
    /// The index the image was chosen from, where it was chosen from one.
    #[must_use]
    pub fn index(&self) -> Option<&Index> {
        self.index.as_ref().map(|(_, index)| index)
    }

    /// The digest of that index, computed over its bytes.
    #[must_use]
    pub fn index_digest(&self) -> Option<&Digest> {
        self.index.as_ref().map(|(digest, _)| digest)
    }

    /// The image's manifest's digest, computed over its bytes.
    #[must_use]
    pub const fn digest(&self) -> &Digest {
        &self.digest
    }

    /// The image's manifest.
    #[must_use]
    pub const fn image(&self) -> &Image {
        &self.image
    }
}

/// The flow of [`Session::image`].
#[derive(Debug)]
pub struct Resolve<'s> {
    session: &'s mut Session,
    platform: Platform,
    reading: Reading,
    index: Option<(Digest, Index)>,
}

impl Flow for Resolve<'_> {
    type Output = Option<Resolved>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.reading.asking.first()
    }

    /// # Errors
    ///
    /// As [`Fetch`] fails, [`Kind::NoPlatform`] where the index lists no
    /// image of the platform, [`Kind::WrongForm`] where what it lists for
    /// it is another index, and [`Kind::WrongSize`] where its content is not
    /// as long as the index says.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let fetched = match self.reading.answer(self.session, response)? {
            Step::Send(request) => return Ok(Step::Send(request)),
            Step::Done(None) => return Ok(Step::Done(None)),
            Step::Done(Some(fetched)) => fetched,
        };
        match (fetched.manifest, self.index.take()) {
            (Manifest::Image(image), index) => Ok(Step::Done(Some(Resolved {
                index,
                digest: fetched.digest,
                image: *image,
            }))),
            (Manifest::Index(index), None) => {
                let entry = index
                    .choose(&self.platform)?
                    .ok_or_else(|| Error::new(Kind::NoPlatform))?;
                self.reading =
                    Reading::new(self.session, Ok(entry.digest().clone()), Some(entry.size()));
                self.index = Some((fetched.digest, index));
                Ok(Step::Send(self.reading.asking.first()))
            }
            (Manifest::Index(_), Some(_)) => Err(Error::new(Kind::WrongForm)),
        }
    }
}

/// A blob's request, as it follows the redirects the client hands back.
///
/// A redirect to the registry's own origin is followed with its credential,
/// through the registry's challenge again where it asks; one to an origin
/// the registry may redirect a blob to is followed without it, its answer
/// the blob's, as storage holds no credential of the registry's; and one
/// anywhere else, or with a login in it, is refused as
/// [`Kind::Redirected`], at the origin it led to.
struct Following {
    asking: Asking,
    method: Method,
    /// The URL last asked, which a `Location` is read against: one a
    /// redirect led to is signed, so it is held as a secret.
    url: SecretText,
    /// The most bytes of the blob read.
    bound: Option<usize>,
    /// Whether the last request went to the blob's storage, with no
    /// credential and no challenge to answer.
    stored: bool,
    hops: usize,
}

impl fmt::Debug for Following {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Following")
            .field("asking", &self.asking)
            .field("method", &self.method)
            .field("url", &self.url.without_credentials())
            .field("bound", &self.bound)
            .field("stored", &self.stored)
            .field("hops", &self.hops)
            .finish()
    }
}

impl Following {
    /// The request of `method` for the blob at `url`, `bound` bytes read.
    fn new(session: &Session, method: Method, url: String, bound: Option<usize>) -> Self {
        let url = SecretText::plain(url);
        let asking = Asking::new(session, Self::request(session, method, url.clone(), bound));
        Self {
            asking,
            method,
            url,
            bound,
            stored: false,
            hops: 0,
        }
    }

    /// A request of `method` for `url`, saying who asks, and reading
    /// `bound` bytes where it is given one.
    fn request(
        session: &Session,
        method: Method,
        url: SecretText,
        bound: Option<usize>,
    ) -> Request {
        let request = session.request(method, url);
        match bound {
            Some(bound) => request.at_most(bound),
            None => request,
        }
    }

    /// The request to send first.
    fn first(&self) -> Request {
        self.asking.first()
    }

    /// The answer to the blob's request, or the request that comes before
    /// it: one for a token, or one a redirect leads to.
    fn answer(&mut self, session: &mut Session, response: Response) -> Result<Answer, Error> {
        let response = if self.stored {
            response
        } else {
            match self.asking.answer(session, response)? {
                Answer::Send(request) => return Ok(Answer::Send(request)),
                Answer::Final(response) => response,
            }
        };
        if !REDIRECTS.contains(&response.status) {
            return Ok(Answer::Final(response));
        }
        let led = response
            .headers
            .get("location")
            .and_then(|location| joined(&self.url.expose(), &location.expose()));
        // A login is sent on as a credential of its own, so a URL with one
        // is at no origin, as a page's link with one is.
        let unlogged = led.as_ref().filter(|led| !has_login(led.expose_href()));
        let origin = unlogged.and_then(|led| origin_of(led.expose_href()));
        let registry = session.registry();
        let own = origin.as_deref() == Some(registry.origin());
        let stored = origin
            .as_ref()
            .is_some_and(|origin| registry.redirects().contains(origin));
        let (Some(led), true) = (unlogged, (own || stored) && self.hops < MOST_REDIRECTS) else {
            return Err(Error::at(Kind::Redirected, origin));
        };
        // Below MOST_REDIRECTS, so no sum here passes it.
        self.hops = self.hops.saturating_add(1);
        self.url = led_to(led.expose_href());
        let request = Self::request(session, self.method, self.url.clone(), self.bound);
        self.stored = stored && !own;
        if self.stored {
            return Ok(Answer::Send(request));
        }
        self.asking = Asking::new(session, request);
        Ok(Answer::Send(self.asking.first()))
    }
}

/// The flow of [`Session::blob`].
#[derive(Debug)]
pub struct Blob<'s> {
    session: &'s mut Session,
    stored: Stored,
}

/// Reading one blob.
#[derive(Debug)]
pub(crate) struct Stored {
    following: Following,
    digest: Digest,
    size: Option<u64>,
}

impl Stored {
    /// Reading the blob `digest` addresses, `size` bytes long where a
    /// descriptor says so, which must be no more than the registry's
    /// limits read.
    pub(crate) fn new(
        session: &Session,
        digest: &Digest,
        size: Option<u64>,
    ) -> Result<Self, Error> {
        let most = session.registry().read_within().most_blob();
        let bound = match size.map(usize::try_from) {
            Some(Ok(size)) if size <= most => size,
            Some(_) => return Err(Error::new(Kind::TooLong)),
            None => most,
        };
        let url = session.url(&format!("/blobs/{digest}"));
        Ok(Self {
            following: Following::new(session, Method::Get, url, Some(bound)),
            digest: digest.clone(),
            size,
        })
    }

    /// The request to send first.
    pub(crate) fn first(&self) -> Request {
        self.following.first()
    }

    /// The blob, or the request that comes before it, or nothing where the
    /// registry has none.
    pub(crate) fn answer(
        &mut self,
        session: &mut Session,
        response: Response,
    ) -> Result<Step<Option<Vec<u8>>>, Error> {
        let response = match self.following.answer(session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        let body = read_body(&response)?;
        checked(body, self.size)?;
        self.digest.check(body)?;
        Ok(Step::Done(Some(body.to_vec())))
    }
}

impl Flow for Blob<'_> {
    type Output = Option<Vec<u8>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.stored.first()
    }

    /// # Errors
    ///
    /// [`Kind::Redirected`] where the client handed back a redirect this
    /// does not follow, with the origin it led to: to an origin that is
    /// neither the registry's nor one it may redirect a blob to, or past
    /// the most followed; and where the registry answers a status that is
    /// no blob, or content that is not as long as its descriptor says or
    /// whose digest is not the one asked for.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        self.stored.answer(self.session, response)
    }
}

/// The flow of [`Session::exists`].
#[derive(Debug)]
pub struct Exists<'s> {
    session: &'s mut Session,
    following: Following,
    digest: Digest,
}

impl Flow for Exists<'_> {
    type Output = Option<u64>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.following.first()
    }

    /// # Errors
    ///
    /// [`Kind::Redirected`] where the client handed back a redirect this
    /// does not follow, as [`Blob`] follows one; [`Kind::WrongDigest`]
    /// where the registry names
    /// the blob by another digest; [`Kind::Malformed`] where it holds the
    /// blob and announces no one length of it, as
    /// [`Response::announced_length`] reads one; and [`Kind::Answered`]
    /// where it answers a status that says neither.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let response = match self.following.answer(self.session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        if !response.succeeded() {
            return Err(Error::answered(Kind::Answered, response.status));
        }
        // The registry's word for the digest is only checked: a storage
        // service a blob is redirected to says none.
        if let Some(named) = response.headers.get("docker-content-digest")
            && named.expose().trim() != self.digest.to_string()
        {
            return Err(Error::new(Kind::WrongDigest));
        }
        // The length a `GET` of the blob would carry, which the answer to a
        // `HEAD` names, read as every answer's is.
        let length = response
            .announced_length()
            .ok_or_else(|| Error::new(Kind::Malformed))?;
        Ok(Step::Done(Some(length)))
    }
}

#[cfg(test)]
mod tests;
