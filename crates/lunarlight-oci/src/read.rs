//! Reading a repository: its tags, a manifest, the image of a platform, and
//! a blob, each checked against what it was asked for by.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_http::base::{led, origin_of};
use lunarlight_http::{Flow, Method, Request, Response, Step, status};
use lunarlight_secret::SecretText;
use lunarlight_version::Tag;
use serde::Deserialize;

use crate::digest::{Algorithm, Digest};
use crate::error::{Error, Kind};
use crate::flow::{Asking, joined};
use crate::manifest::{Image, Index, Manifest};
use crate::media;
use crate::platform::Platform;
use crate::reference::{tag_of, target_of};
use crate::registry::{MOST_PAGE_BYTES, Registry};
use crate::session::{Answer, Session};

/// The statuses a registry redirects a blob with.
const REDIRECTS: [u16; 5] = [301, 302, 303, 307, 308];

impl Session {
    /// The flow that lists every tag of the repository, page by page: by
    /// each page's `Link` to the next where it gives one, and else by the
    /// last tag of a full page, as the distribution specification pages.
    /// It finds nothing where the registry has no such repository.
    #[must_use]
    pub fn tags(&mut self) -> Tags<'_> {
        let url = self.url(&format!(
            "/tags/list?n={}",
            self.registry().read_within().most_page()
        ));
        let asking = Asking::new(self, page(self, SecretText::plain(url.clone())));
        Tags {
            session: self,
            asking,
            url,
            first: true,
            found: Vec::new(),
            seen: BTreeSet::new(),
        }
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
        let most = self.registry().read_within().most_blob();
        let bound = match size.map(usize::try_from) {
            Some(Ok(size)) if size <= most => size,
            Some(_) => return Err(Error::new(Kind::TooLong)),
            None => most,
        };
        let url = self.url(&format!("/blobs/{digest}"));
        let request = self
            .request(Method::Get, SecretText::plain(url.clone()))
            .at_most(bound);
        let asking = Asking::new(self, request);
        Ok(Blob {
            session: self,
            asking,
            url,
            digest: digest.clone(),
            size,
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
        let request = self.request(Method::Head, SecretText::plain(url.clone()));
        let asking = Asking::new(self, request);
        Exists {
            session: self,
            asking,
            url,
            digest: digest.clone(),
        }
    }
}

/// A request for one page of a listing at `url`.
pub(crate) fn page(session: &Session, url: SecretText) -> Request {
    session
        .request(Method::Get, url)
        .accepting(lunarlight_http::media::JSON)
        .at_most(MOST_PAGE_BYTES)
}

/// The flow of [`Session::tags`]: every tag, in the order the registry
/// lists them.
pub struct Tags<'s> {
    session: &'s mut Session,
    asking: Asking,
    url: String,
    first: bool,
    found: Vec<Tag>,
    seen: BTreeSet<String>,
}

impl fmt::Debug for Tags<'_> {
    /// All but the URL of the page it is at, which is the one a page's
    /// `Link` led to once there is one, and a registry signs the URLs it
    /// hands out.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tags")
            .field("session", &self.session)
            .field("asking", &self.asking)
            .field("first", &self.first)
            .field("found", &self.found)
            .field("seen", &self.seen)
            .finish_non_exhaustive()
    }
}

/// One page of a tag listing, as it is written.
#[derive(Deserialize)]
struct Listed {
    tags: Option<Vec<String>>,
}

impl Flow for Tags<'_> {
    type Output = Option<Vec<Tag>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.asking.first()
    }

    /// # Errors
    ///
    /// Where the registry answers a status that is no listing, a page that
    /// is too long or not a listing, a tag that is not one or one it
    /// listed before, more tags than are read, or a next page at another
    /// origin.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let response = match self.asking.answer(self.session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if self.first && response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        self.first = false;
        let listed = Self::listed(&response)?;
        let full = listed.len() >= self.session.registry().read_within().most_page();
        let last = listed.last().map(ToString::to_string);
        for tag in listed {
            if !self.seen.insert(tag.to_string()) {
                return Err(Error::new(Kind::Repeated));
            }
            self.found.push(tag);
        }
        if self.found.len() > self.session.registry().read_within().most_tags() {
            return Err(Error::new(Kind::TooMany));
        }
        let Some(last) = last else {
            return Ok(Step::Done(Some(std::mem::take(&mut self.found))));
        };
        let next = match linked(&self.url, self.session.registry(), &response)? {
            Some(next) => next,
            None if full => SecretText::plain(format!(
                "{}/v2/{}/tags/list?n={}&last={last}",
                self.session.registry().base(),
                self.session.repository(),
                self.session.registry().read_within().most_page()
            )),
            None => return Ok(Step::Done(Some(std::mem::take(&mut self.found)))),
        };
        self.url = next.expose().to_string();
        self.asking = Asking::new(self.session, page(self.session, next));
        Ok(Step::Send(self.asking.first()))
    }
}

impl Tags<'_> {
    /// The tags one page lists.
    fn listed(response: &Response) -> Result<Vec<Tag>, Error> {
        let body = read_body(response)?;
        let listed: Listed =
            lunarlight_json::strict::from_slice(body).map_err(|_| Error::new(Kind::Malformed))?;
        listed
            .tags
            .unwrap_or_default()
            .iter()
            .map(|tag| tag_of(tag))
            .collect()
    }
}

/// The next page `response`'s `Link` names, read against `url`, the page it
/// answered, where it names one at `registry`'s origin.
///
/// # Errors
///
/// [`Kind::BadLink`] where its links are not written as RFC 8288 says, or
/// the next is no URL, and [`Kind::Elsewhere`] where it is at another
/// origin.
pub(crate) fn linked(
    url: &str,
    registry: &Registry,
    response: &Response,
) -> Result<Option<SecretText>, Error> {
    let links = response.links().map_err(|_| Error::new(Kind::BadLink))?;
    let Some(link) = links.iter().find(|link| link.is("next")) else {
        return Ok(None);
    };
    let next = joined(url, &link.target().expose()).ok_or_else(|| Error::new(Kind::BadLink))?;
    let origin = origin_of(next.as_str());
    if origin.as_deref() != Some(registry.base()) {
        return Err(Error::at(Kind::Elsewhere, origin));
    }
    Ok(Some(led(next.as_str())))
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
        .ok_or_else(|| Error::new(Kind::TooLong))
}

/// A manifest, as a registry answered it: its digest, computed over its
/// bytes, what it says, and the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    digest: Digest,
    manifest: Manifest,
    bytes: Vec<u8>,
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
}

/// Reading one manifest.
#[derive(Debug)]
struct Reading {
    asking: Asking,
    wanted: Option<Digest>,
    size: Option<u64>,
}

impl Reading {
    /// Reading the manifest of `target`, `size` bytes long where a
    /// descriptor says so.
    fn new(session: &Session, target: Result<Digest, Tag>, size: Option<u64>) -> Self {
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

    fn answer(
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
        let manifest = Manifest::read(
            body,
            content_type.as_deref().map(String::as_str),
            session.registry().media_reading(),
        )?;
        Ok(Step::Done(Some(Fetched {
            digest,
            manifest,
            bytes: body.to_vec(),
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
    /// image of the platform, and [`Kind::WrongForm`] where what it lists
    /// for it is another index, or its content is not as long as the index
    /// says.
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
                    .choose(&self.platform)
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

/// The flow of [`Session::blob`].
#[derive(Debug)]
pub struct Blob<'s> {
    session: &'s mut Session,
    asking: Asking,
    url: String,
    digest: Digest,
    size: Option<u64>,
}

impl Flow for Blob<'_> {
    type Output = Option<Vec<u8>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.asking.first()
    }

    /// # Errors
    ///
    /// [`Kind::Redirected`] where the client handed back a redirect, with
    /// the origin it led to, as one does to an origin the registry was not
    /// given; and where the registry answers a status that is no blob, or
    /// content that is not as long as its descriptor says or whose digest
    /// is not the one asked for.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let response = match self.asking.answer(self.session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        if REDIRECTS.contains(&response.status) {
            let origin = response
                .headers
                .get("location")
                .and_then(|location| joined(&self.url, &location.expose()))
                .and_then(|led| origin_of(led.as_str()));
            return Err(Error::at(Kind::Redirected, origin));
        }
        let body = read_body(&response)?;
        checked(body, self.size)?;
        self.digest.check(body)?;
        Ok(Step::Done(Some(body.to_vec())))
    }
}

/// The flow of [`Session::exists`].
#[derive(Debug)]
pub struct Exists<'s> {
    session: &'s mut Session,
    asking: Asking,
    url: String,
    digest: Digest,
}

impl Flow for Exists<'_> {
    type Output = Option<u64>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.asking.first()
    }

    /// # Errors
    ///
    /// [`Kind::Redirected`] where the client handed back a redirect, as
    /// [`Blob`] is refused; [`Kind::WrongDigest`] where the registry names
    /// the blob by another digest; [`Kind::Malformed`] where it holds the
    /// blob and says no length; and [`Kind::Answered`] where it answers a
    /// status that says neither.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let response = match self.asking.answer(self.session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        if REDIRECTS.contains(&response.status) {
            let origin = response
                .headers
                .get("location")
                .and_then(|location| joined(&self.url, &location.expose()))
                .and_then(|led| origin_of(led.as_str()));
            return Err(Error::at(Kind::Redirected, origin));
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
        let length = response
            .headers
            .get("content-length")
            .and_then(|length| digits(&length.expose()))
            .ok_or_else(|| Error::new(Kind::Malformed))?;
        Ok(Step::Done(Some(length)))
    }
}

/// `text` read as a length: decimal digits alone, as HTTP writes one.
fn digits(text: &str) -> Option<u64> {
    let text = text.trim();
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

#[cfg(test)]
mod tests;
