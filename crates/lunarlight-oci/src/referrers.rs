//! What refers to a manifest: the signatures, attestations and bills of
//! materials a registry keeps beside an image, each a manifest whose
//! subject is the image's.
//!
//! The distribution specification's referrers API lists them as an index,
//! paged by `Link`. A registry without it answers `404`, and the client
//! then reads the index the referrers tag schema keeps under the tag
//! `<algorithm>-<encoded>`, written by whoever pushed a referrer there.
//! Cosign keeps a signature under a tag of its own, `sha256-<hex>.sig`, an
//! image whose layers carry the signatures, on every registry, with the
//! API or without it; that manifest is read as the referrer cosign writes
//! where it keeps one, of the artifact type
//! [`COSIGN_SIGNATURE`](crate::media::COSIGN_SIGNATURE), so a signature is
//! found alike wherever it is kept.
//!
//! A listing is to give each referrer its artifact type: the one its
//! manifest says, or its config's media type. Some give none, and the index
//! of the tag schema holds what whoever pushed it wrote. Where one type is
//! asked for, the manifest of a referrer listed without one is read and its
//! type taken from there, for [`MOST_UNTYPED`] at most: a list with more is
//! refused, and never answered as if it held none of the type. Where every
//! type is asked for, one listed without is handed over without.
//!
//! What a referrer is worth is the caller's to judge: nothing here reads a
//! signature, and nothing is fetched but the listings, those manifests and
//! cosign's. [`Session::signatures`] fetches the signatures themselves.

use std::collections::VecDeque;

use lunarlight_http::{Flow, Request, Response, Step, encode_segment};
use lunarlight_version::Tag;

use crate::digest::{Algorithm, Digest};
use crate::error::{Error, Kind};
use crate::listing::{Listed, Paging};
use crate::manifest::{Descriptor, Manifest};
use crate::media::{self, COSIGN_SIGNATURE, Form};
use crate::read::{Fetched, Reading};
use crate::reference::tag_of;
use crate::registry::Registry;
use crate::session::Session;

/// The longest a digest's encoded part is written in the tag the
/// referrers tag schema keeps an index under.
const MOST_TAG_ENCODED: usize = 64;

/// The most manifests read for the type of a referrer that was listed
/// without one: each is a request.
pub const MOST_UNTYPED: usize = 64;

impl Session {
    /// The flow that lists what refers to the manifest `subject`: through
    /// the referrers API, page by page, or, where the registry answers it
    /// with `404`, through the index the referrers tag schema keeps; and,
    /// beside either, the signature cosign keeps under `sha256-<hex>.sig`,
    /// as a referrer of the artifact type
    /// [`COSIGN_SIGNATURE`](crate::media::COSIGN_SIGNATURE).
    ///
    /// With `artifact_type`, only referrers of that type are listed: the
    /// registry is asked to filter, and what it answers is filtered again,
    /// as a registry may not. One listed without a type is asked for its
    /// own, by its manifest. Cosign's tag is asked only where its type is
    /// the one asked for.
    #[must_use]
    pub fn referrers(&mut self, subject: &Digest, artifact_type: Option<&str>) -> Referrers<'_> {
        let referring = Referring::new(self, subject, artifact_type);
        Referrers {
            session: self,
            referring,
        }
    }
}

/// The flow of [`Session::referrers`]: every referrer, the listing's in its
/// order, then cosign's.
#[derive(Debug)]
pub struct Referrers<'s> {
    session: &'s mut Session,
    referring: Referring,
}

/// Listing what refers to one manifest.
#[derive(Debug)]
pub(crate) struct Referring {
    subject: Digest,
    artifact_type: Option<String>,
    stage: Stage,
    found: Vec<Descriptor>,
    /// Those listed without a type, where one type is asked for: each to be
    /// read.
    untyped: VecDeque<Descriptor>,
}

/// Where the flow is.
#[derive(Debug)]
enum Stage {
    /// Reading the referrers API's listing.
    Listed(Paging<Descriptor>),
    /// Reading the index the referrers tag schema keeps.
    Tagged(Reading),
    /// Reading the manifest of a referrer listed without a type.
    Untyped(Reading),
    /// Reading cosign's signature.
    Signed(Reading),
}

/// A referrer an index lists.
impl Listed for Descriptor {
    /// A page is an index, which may name its media type or not, its
    /// entries read as the registry reads an index's, and bounded as a
    /// page is.
    fn page(body: &[u8], registry: &Registry) -> Result<Vec<Self>, Error> {
        indexed(Manifest::of(body, None, registry)?)
    }

    fn name(&self) -> String {
        self.digest().to_string()
    }
}

/// The entries of `manifest`, which is to be an index.
fn indexed(manifest: Manifest) -> Result<Vec<Descriptor>, Error> {
    match manifest {
        Manifest::Index(index) => Ok(index.manifests().to_vec()),
        Manifest::Image(_) => Err(Error::new(Kind::WrongForm)),
    }
}

/// The tag cosign keeps what it writes of `subject` under, ending in
/// `kind`: `sig` or `att`. Cosign writes the whole of a digest's encoded
/// part in it, which a tag holds of SHA-256's alone.
pub(crate) fn cosign_tag(subject: &Digest, kind: &str) -> Option<Tag> {
    if subject.algorithm() != Algorithm::Sha256 {
        return None;
    }
    tag_of(&format!("{}.{kind}", schema_tag(subject))).ok()
}

/// The tag the referrers tag schema keeps the index of `subject`'s
/// referrers under: its algorithm, a `-`, and its encoded part, cut to
/// [`MOST_TAG_ENCODED`] characters.
fn schema_tag(subject: &Digest) -> String {
    let encoded = subject.encoded();
    let cut = encoded.get(..MOST_TAG_ENCODED).unwrap_or(encoded);
    format!("{}-{cut}", subject.algorithm().as_str())
}

/// `fetched` as the referrer of the type `artifact_type` a listing names.
fn referrer(fetched: &Fetched, artifact_type: &str) -> Descriptor {
    let manifest = fetched.manifest();
    Descriptor::addressed(
        manifest.media_type(),
        fetched.digest().clone(),
        fetched.bytes(),
    )
    .referring(artifact_type, manifest.annotations().clone())
}

impl Referring {
    /// Listing the referrers of `subject`, of `artifact_type` where one is
    /// asked for.
    pub(crate) fn new(session: &Session, subject: &Digest, artifact_type: Option<&str>) -> Self {
        let mut path = format!("/referrers/{subject}");
        if let Some(artifact_type) = artifact_type {
            path.push_str("?artifactType=");
            path.push_str(&encode_segment(artifact_type));
        }
        let most = session.registry().read_within().most_referrers();
        let paging = Paging::linked(session, session.url(&path), most, media::OCI_INDEX);
        Self {
            subject: subject.clone(),
            artifact_type: artifact_type.map(str::to_owned),
            stage: Stage::Listed(paging),
            found: Vec::new(),
            untyped: VecDeque::new(),
        }
    }

    /// Whether a referrer of `artifact_type` is one asked for.
    fn wanted(&self, artifact_type: Option<&str>) -> bool {
        self.artifact_type
            .as_deref()
            .is_none_or(|wanted| artifact_type == Some(wanted))
    }

    /// Whether the type of `descriptor`, which its listing does not say, is
    /// to be read from its manifest. An index that says none has none, as
    /// the distribution specification has it.
    fn unsaid(&self, descriptor: &Descriptor) -> bool {
        self.artifact_type.is_some()
            && descriptor.artifact_type().is_none()
            && Form::of(descriptor.media_type()) != Some(Form::Index)
    }

    /// `listed`, those asked for kept, beside what was found, and those to
    /// be read for their type, and no more of either than is read.
    fn keep(&mut self, session: &Session, listed: Vec<Descriptor>) -> Result<(), Error> {
        for descriptor in listed {
            let unsaid = self.unsaid(&descriptor);
            if !unsaid && !self.wanted(descriptor.artifact_type()) {
                continue;
            }
            let mut held = self.found.iter().chain(&self.untyped);
            if held.any(|held| held.digest() == descriptor.digest()) {
                return Err(Error::new(Kind::Repeated));
            }
            if unsaid {
                self.untyped.push_back(descriptor);
            } else {
                self.found.push(descriptor);
            }
        }
        if self.untyped.len() > MOST_UNTYPED {
            return Err(Error::new(Kind::TooMany));
        }
        if self.found.len() > session.registry().read_within().most_referrers() {
            return Err(Error::new(Kind::TooMany));
        }
        Ok(())
    }

    /// Asks for the manifest of the next referrer listed without a type,
    /// and, once there is none, for cosign's signature, where its type is
    /// asked for and it has a tag of the subject.
    fn go_on(&mut self, session: &Session) -> Step<Vec<Descriptor>> {
        if let Some(untyped) = self.untyped.pop_front() {
            let digest = Ok(untyped.digest().clone());
            let reading = Reading::new(session, digest, Some(untyped.size()));
            let first = reading.first();
            self.stage = Stage::Untyped(reading);
            return Step::Send(first);
        }
        match cosign_tag(&self.subject, "sig") {
            Some(tag) if self.wanted(Some(COSIGN_SIGNATURE)) => {
                let reading = Reading::new(session, Err(tag), None);
                let first = reading.first();
                self.stage = Stage::Signed(reading);
                Step::Send(first)
            }
            _ => Step::Done(std::mem::take(&mut self.found)),
        }
    }

    /// The request to send first.
    pub(crate) fn first(&self) -> Request {
        match &self.stage {
            Stage::Listed(paging) => paging.start(),
            Stage::Tagged(reading) | Stage::Untyped(reading) | Stage::Signed(reading) => {
                reading.first()
            }
        }
    }

    /// The referrers, or the request that comes before them.
    pub(crate) fn answer(
        &mut self,
        session: &mut Session,
        response: Response,
    ) -> Result<Step<Vec<Descriptor>>, Error> {
        match &mut self.stage {
            Stage::Listed(paging) => match paging.answer(session, response)? {
                Step::Send(request) => Ok(Step::Send(request)),
                Step::Done(Some(listed)) => {
                    self.keep(session, listed.into_entries())?;
                    Ok(self.go_on(session))
                }
                Step::Done(None) => {
                    let tag = tag_of(&schema_tag(&self.subject))?;
                    let reading = Reading::new(session, Err(tag), None);
                    let first = reading.first();
                    self.stage = Stage::Tagged(reading);
                    Ok(Step::Send(first))
                }
            },
            Stage::Tagged(reading) => match reading.answer(session, response)? {
                Step::Send(request) => Ok(Step::Send(request)),
                Step::Done(None) => Ok(self.go_on(session)),
                Step::Done(Some(fetched)) => {
                    self.keep(session, indexed(fetched.manifest().clone())?)?;
                    Ok(self.go_on(session))
                }
            },
            Stage::Untyped(reading) => match reading.answer(session, response)? {
                Step::Send(request) => Ok(Step::Send(request)),
                // One the registry has not says no type, and is nothing.
                Step::Done(None) => Ok(self.go_on(session)),
                Step::Done(Some(fetched)) => {
                    if let Manifest::Image(image) = fetched.manifest() {
                        self.keep(session, vec![referrer(&fetched, image.listed_type())])?;
                    }
                    Ok(self.go_on(session))
                }
            },
            Stage::Signed(reading) => match reading.answer(session, response)? {
                Step::Send(request) => Ok(Step::Send(request)),
                Step::Done(None) => Ok(Step::Done(std::mem::take(&mut self.found))),
                Step::Done(Some(fetched)) => {
                    // The referrer cosign writes where it keeps one.
                    let signature = referrer(&fetched, COSIGN_SIGNATURE);
                    if !self
                        .found
                        .iter()
                        .any(|found| found.digest() == signature.digest())
                    {
                        self.keep(session, vec![signature])?;
                    }
                    Ok(Step::Done(std::mem::take(&mut self.found)))
                }
            },
        }
    }
}

impl Flow for Referrers<'_> {
    type Output = Vec<Descriptor>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.referring.first()
    }

    /// # Errors
    ///
    /// Where the registry answers a status that is neither a listing nor
    /// `404`, a listing that is too long, not an index or pages to
    /// another origin, a referrer it listed before, more referrers than
    /// are read, more than [`MOST_UNTYPED`] without a type where one type is
    /// asked for, or a manifest of one of those or under cosign's tag that
    /// cannot be read.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        self.referring.answer(self.session, response)
    }
}

#[cfg(test)]
mod tests;
