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
//! What a referrer is worth is the caller's to judge: nothing here reads a
//! signature, and nothing is fetched but the listings and cosign's
//! manifest.

use std::fmt;

use lunarlight_http::{Flow, Request, Response, Step, encode_segment};

use crate::digest::{Algorithm, Digest};
use crate::error::{Error, Kind};
use crate::listing::{Listed, Paging};
use crate::manifest::{Descriptor, Manifest};
use crate::media::{self, COSIGN_SIGNATURE};
use crate::read::{Fetched, Reading};
use crate::reference::tag_of;
use crate::registry::Registry;
use crate::session::Session;

/// The longest a digest's encoded part is written in the tag the
/// referrers tag schema keeps an index under.
const TAG_ENCODED: usize = 64;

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
    /// as a registry may not. Cosign's tag is asked only where its type is
    /// the one asked for.
    #[must_use]
    pub fn referrers(&mut self, subject: &Digest, artifact_type: Option<&str>) -> Referrers<'_> {
        let mut path = format!("/referrers/{subject}");
        if let Some(artifact_type) = artifact_type {
            path.push_str("?artifactType=");
            path.push_str(&encode_segment(artifact_type));
        }
        let most = self.registry().read_within().most_referrers();
        let paging = Paging::linked(self, self.url(&path), most, media::OCI_INDEX);
        Referrers {
            session: self,
            subject: subject.clone(),
            artifact_type: artifact_type.map(str::to_owned),
            stage: Stage::Listed(paging),
            found: Vec::new(),
        }
    }
}

/// The flow of [`Session::referrers`]: every referrer, the listing's in its
/// order, then cosign's.
pub struct Referrers<'s> {
    session: &'s mut Session,
    subject: Digest,
    artifact_type: Option<String>,
    stage: Stage,
    found: Vec<Descriptor>,
}

impl fmt::Debug for Referrers<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Referrers")
            .field("session", &self.session)
            .field("subject", &self.subject)
            .field("artifact_type", &self.artifact_type)
            .field("stage", &self.stage)
            .field("found", &self.found)
            .finish()
    }
}

/// Where the flow is.
#[derive(Debug)]
enum Stage {
    /// Reading the referrers API's listing.
    Listed(Paging<Descriptor>),
    /// Reading the index the referrers tag schema keeps.
    Tagged(Reading),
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

/// The tag the referrers tag schema keeps the index of `subject`'s
/// referrers under: its algorithm, a `-`, and its encoded part, cut to
/// [`TAG_ENCODED`] characters.
fn schema_tag(subject: &Digest) -> String {
    let encoded = subject.encoded();
    let cut = encoded.get(..TAG_ENCODED).unwrap_or(encoded);
    format!("{}-{cut}", subject.algorithm().as_str())
}

/// `fetched`, cosign's signature, as the referrer cosign writes where it
/// keeps one.
fn signature(fetched: &Fetched) -> Descriptor {
    let manifest = fetched.manifest();
    Descriptor::addressed(
        manifest.media_type(),
        fetched.digest().clone(),
        fetched.bytes(),
    )
    .referring(COSIGN_SIGNATURE, manifest.annotations().clone())
}

impl Referrers<'_> {
    /// Whether a referrer of `artifact_type` is one asked for.
    fn wanted(&self, artifact_type: Option<&str>) -> bool {
        self.artifact_type
            .as_deref()
            .is_none_or(|wanted| artifact_type == Some(wanted))
    }

    /// `listed`, those asked for kept, beside what was found, and no more
    /// than the registry's limits read.
    fn keep(&mut self, listed: Vec<Descriptor>) -> Result<(), Error> {
        for descriptor in listed {
            if !self.wanted(descriptor.artifact_type()) {
                continue;
            }
            if self
                .found
                .iter()
                .any(|found| found.digest() == descriptor.digest())
            {
                return Err(Error::new(Kind::Repeated));
            }
            self.found.push(descriptor);
        }
        if self.found.len() > self.session.registry().read_within().most_referrers() {
            return Err(Error::new(Kind::TooMany));
        }
        Ok(())
    }

    /// Asks for cosign's signature where its type is asked for and the
    /// subject is a SHA-256 digest: cosign writes the whole of a digest's
    /// encoded part in its tag, which a tag holds of SHA-256's alone.
    fn signed(&mut self) -> Step<Vec<Descriptor>> {
        let sha256 = self.subject.algorithm() == Algorithm::Sha256;
        match tag_of(&format!("{}.sig", schema_tag(&self.subject))) {
            Ok(tag) if sha256 && self.wanted(Some(COSIGN_SIGNATURE)) => {
                let reading = Reading::new(self.session, Err(tag), None);
                let first = reading.first();
                self.stage = Stage::Signed(reading);
                Step::Send(first)
            }
            _ => Step::Done(std::mem::take(&mut self.found)),
        }
    }
}

impl Flow for Referrers<'_> {
    type Output = Vec<Descriptor>;
    type Error = Error;

    fn start(&mut self) -> Request {
        match &self.stage {
            Stage::Listed(paging) => paging.start(),
            Stage::Tagged(reading) | Stage::Signed(reading) => reading.first(),
        }
    }

    /// # Errors
    ///
    /// Where the registry answers a status that is neither a listing nor
    /// `404`, a listing that is too long, not an index or pages to
    /// another origin, a referrer it listed before, more referrers than
    /// are read, or a manifest under cosign's tag that cannot be read.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        match &mut self.stage {
            Stage::Listed(paging) => match paging.answer(self.session, response)? {
                Step::Send(request) => Ok(Step::Send(request)),
                Step::Done(Some(listed)) => {
                    self.keep(listed.into_entries())?;
                    Ok(self.signed())
                }
                Step::Done(None) => {
                    let tag = tag_of(&schema_tag(&self.subject))?;
                    let reading = Reading::new(self.session, Err(tag), None);
                    let first = reading.first();
                    self.stage = Stage::Tagged(reading);
                    Ok(Step::Send(first))
                }
            },
            Stage::Tagged(reading) => match reading.answer(self.session, response)? {
                Step::Send(request) => Ok(Step::Send(request)),
                Step::Done(None) => Ok(self.signed()),
                Step::Done(Some(fetched)) => {
                    self.keep(indexed(fetched.manifest().clone())?)?;
                    Ok(self.signed())
                }
            },
            Stage::Signed(reading) => match reading.answer(self.session, response)? {
                Step::Send(request) => Ok(Step::Send(request)),
                Step::Done(None) => Ok(Step::Done(std::mem::take(&mut self.found))),
                Step::Done(Some(fetched)) => {
                    let signature = signature(&fetched);
                    if !self
                        .found
                        .iter()
                        .any(|found| found.digest() == signature.digest())
                    {
                        self.keep(vec![signature])?;
                    }
                    Ok(Step::Done(std::mem::take(&mut self.found)))
                }
            },
        }
    }
}

#[cfg(test)]
mod tests;
