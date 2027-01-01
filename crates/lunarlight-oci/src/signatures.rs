//! The signatures and the attestations a registry keeps beside an image,
//! fetched, for a verifier such as `lunarlight-sigstore` to judge.
//!
//! They are kept in two ways, and both are read. As referrers: a manifest
//! of the artifact type of a Sigstore bundle, of cosign's signature or of
//! an in-toto statement. And under the tags cosign writes of the image's
//! digest, `sha256-<hex>.sig` and `sha256-<hex>.att`. In each, a layer
//! holds one signature or attestation, and its annotations what cosign
//! keeps beside it.
//!
//! A referrer listed without an artifact type, or under the media type of an
//! image's config or of the empty one, is not told for what it is. Its
//! manifest is read, and it is judged by the type that says, or, where that
//! says no more, by its layers.
//!
//! Whoever may push to the repository may put one there, so that there are
//! some says nothing. Nor does it that there are none: a registry can hold
//! one back.

use std::collections::{BTreeMap, VecDeque};

use lunarlight_http::{Flow, Request, Response, Step};

use crate::digest::Digest;
use crate::error::{Error, Kind};
use crate::manifest::{Descriptor, Manifest};
use crate::media::{
    COSIGN_PAYLOAD, COSIGN_SIGNATURE, DOCKER_IMAGE_CONFIG, DSSE_ENVELOPE, Form, IN_TOTO, OCI_EMPTY,
    OCI_IMAGE_CONFIG,
};
use crate::read::{Reading, Stored};
use crate::referrers::{Referring, cosign_tag};
use crate::session::Session;

/// The most signatures and attestations of one image fetched, and the most
/// manifests read for them, those that turn out to hold none among them:
/// each is a request.
pub const MOST_SIGNATURES: usize = 64;

/// The most bytes the signatures and attestations of one image are fetched
/// of, together.
pub const MOST_SIGNATURES_BYTES: u64 = 64 * 1024 * 1024;

/// What the media type of every version of a Sigstore bundle begins with,
/// as cosign knows one by it.
const BUNDLES: &str = "application/vnd.dev.sigstore.bundle";

/// How a signature is kept, which says how it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SignedForm {
    /// The bytes are a Sigstore bundle, which holds all it needs.
    Bundle,
    /// The bytes are what cosign signed of the image, and the signature is
    /// in the annotations.
    Signature,
    /// The bytes are an attestation in its envelope, and what vouches for
    /// it is in the annotations.
    Attestation,
}

impl SignedForm {
    /// The form a layer of the media type `media_type` is in, where it is
    /// one of a signature's.
    fn of(media_type: &str) -> Option<Self> {
        match media_type {
            COSIGN_PAYLOAD => Some(Self::Signature),
            DSSE_ENVELOPE => Some(Self::Attestation),
            _ => media_type.starts_with(BUNDLES).then_some(Self::Bundle),
        }
    }

    /// The form's name, `bundle`, `signature` or `attestation`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bundle => "bundle",
            Self::Signature => "signature",
            Self::Attestation => "attestation",
        }
    }
}

/// A signature or an attestation as a registry keeps it: read, and not
/// checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signed {
    form: SignedForm,
    layer: Descriptor,
    bytes: Vec<u8>,
}

impl Signed {
    /// How it is kept.
    #[must_use]
    pub const fn form(&self) -> SignedForm {
        self.form
    }

    /// The layer it was kept in.
    #[must_use]
    pub const fn layer(&self) -> &Descriptor {
        &self.layer
    }

    /// The annotations of that layer, where cosign keeps a signature, its
    /// certificate and the log's entry.
    #[must_use]
    pub const fn annotations(&self) -> &BTreeMap<String, String> {
        self.layer.annotations()
    }

    /// The layer's bytes, which have the digest the layer says.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl Session {
    /// The flow that fetches the signatures and the attestations the
    /// registry keeps beside the manifest `subject`: those its referrers
    /// hold, then those under cosign's tags. It finds an empty list where
    /// there are none, and passes over one whose manifest or layer the
    /// registry has not.
    ///
    /// Each is to be checked, against the identity that is to have signed:
    /// that it is here says only that somebody could push it here.
    #[must_use]
    pub fn signatures(&mut self, subject: &Digest) -> Signatures<'_> {
        let stage = Stage::Listing(Referring::new(self, subject, None));
        Signatures {
            session: self,
            subject: subject.clone(),
            stage,
            told: true,
            manifests: VecDeque::new(),
            layers: VecDeque::new(),
            size: 0,
            found: Vec::new(),
        }
    }
}

/// The flow of [`Session::signatures`].
#[derive(Debug)]
pub struct Signatures<'s> {
    session: &'s mut Session,
    subject: Digest,
    stage: Stage,
    /// Whether the manifest being read is told to be of signatures, by
    /// cosign's tag or by its listing.
    told: bool,
    /// The manifests still to read: of signatures, and of what was not told
    /// for what it is.
    manifests: VecDeque<Descriptor>,
    /// The layers still to read, of the manifest read last.
    layers: VecDeque<(SignedForm, Descriptor)>,
    /// How long the layers read or to be read are, together.
    size: u64,
    found: Vec<Signed>,
}

/// Where the flow is.
#[derive(Debug)]
enum Stage {
    /// Listing what refers to the subject.
    Listing(Referring),
    /// Reading the manifest under cosign's tag of attestations.
    Tagged(Reading),
    /// Reading a manifest that was listed.
    Listed(Reading),
    /// Reading the first of the layers still to read.
    Layer(Stored),
}

/// Whether a referrer of `artifact_type` is one of signatures or of
/// attestations.
fn signs(artifact_type: Option<&str>) -> bool {
    artifact_type.is_some_and(|kind| {
        kind.starts_with(BUNDLES) || kind == COSIGN_SIGNATURE || kind == IN_TOTO
    })
}

/// Whether the listing of a referrer of `artifact_type` leaves untold what
/// it is: it names none, or the media type of a config that says nothing of
/// it. A registry names the config's where the manifest says no type, and
/// the config is then an image's or the empty one.
fn untold(artifact_type: Option<&str>) -> bool {
    artifact_type
        .is_none_or(|kind| [OCI_EMPTY, OCI_IMAGE_CONFIG, DOCKER_IMAGE_CONFIG].contains(&kind))
}

/// Whether the manifest `listed` names is to be read: one of signatures, or
/// one not told for what it is that may be one. An index holds no layer, and
/// so no signature.
fn read(listed: &Descriptor) -> bool {
    let kind = listed.artifact_type();
    signs(kind) || (untold(kind) && Form::of(listed.media_type()) != Some(Form::Index))
}

impl Signatures<'_> {
    /// Keeps the layers of `manifest` that hold a signature, to be read: of
    /// one `told` to be of signatures, and of one that says it is, or says no
    /// more than its layers do.
    fn keep(&mut self, manifest: &Manifest, told: bool) -> Result<(), Error> {
        // An index holds no layer, and so no signature.
        let Manifest::Image(image) = manifest else {
            return Ok(());
        };
        let kind = Some(image.listed_type());
        if !told && !signs(kind) && !untold(kind) {
            return Ok(());
        }
        for layer in image.layers() {
            let Some(form) = SignedForm::of(layer.media_type()) else {
                continue;
            };
            self.size = self.size.saturating_add(layer.size());
            if self.size > MOST_SIGNATURES_BYTES {
                return Err(Error::new(Kind::TooLong));
            }
            self.layers.push_back((form, layer.clone()));
        }
        let kept = self.found.len().saturating_add(self.layers.len());
        if kept > MOST_SIGNATURES {
            return Err(Error::new(Kind::TooMany));
        }
        Ok(())
    }

    /// Asks for the next layer, or the next manifest once there is none, or
    /// hands over what was found.
    fn go_on(&mut self) -> Result<Step<Vec<Signed>>, Error> {
        if let Some((_, layer)) = self.layers.front() {
            let stored = Stored::new(self.session, layer.digest(), Some(layer.size()))?;
            let first = stored.first();
            self.stage = Stage::Layer(stored);
            return Ok(Step::Send(first));
        }
        let Some(manifest) = self.manifests.pop_front() else {
            return Ok(Step::Done(std::mem::take(&mut self.found)));
        };
        self.told = signs(manifest.artifact_type());
        let digest = manifest.digest().clone();
        let reading = Reading::new(self.session, Ok(digest), Some(manifest.size()));
        let first = reading.first();
        self.stage = Stage::Listed(reading);
        Ok(Step::Send(first))
    }

    /// Goes on from `listed`, what refers to the subject: to cosign's tag of
    /// attestations, or, where the subject has none, to what was listed.
    fn listed(&mut self, listed: Vec<Descriptor>) -> Result<Step<Vec<Signed>>, Error> {
        let listed = listed.into_iter();
        self.manifests = listed.filter(read).collect();
        if self.manifests.len() > MOST_SIGNATURES {
            return Err(Error::new(Kind::TooMany));
        }
        let Some(tag) = cosign_tag(&self.subject, "att") else {
            return self.go_on();
        };
        let reading = Reading::new(self.session, Err(tag), None);
        let first = reading.first();
        self.stage = Stage::Tagged(reading);
        Ok(Step::Send(first))
    }
}

impl Flow for Signatures<'_> {
    type Output = Vec<Signed>;
    type Error = Error;

    fn start(&mut self) -> Request {
        match &self.stage {
            Stage::Listing(referring) => referring.first(),
            Stage::Tagged(reading) | Stage::Listed(reading) => reading.first(),
            Stage::Layer(stored) => stored.first(),
        }
    }

    /// # Errors
    ///
    /// As [`Referrers`](crate::Referrers), [`Fetch`](crate::Fetch) and
    /// [`Blob`](crate::Blob) fail, [`Kind::TooMany`] where there are more
    /// than [`MOST_SIGNATURES`], or as many manifests to read for them, and
    /// [`Kind::TooLong`] where they are longer
    /// together than [`MOST_SIGNATURES_BYTES`]. Whoever may push to the
    /// repository can cause either; the crate's own page says what an
    /// operator does then.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let told = self.told;
        match &mut self.stage {
            Stage::Listing(referring) => match referring.answer(self.session, response)? {
                Step::Send(request) => Ok(Step::Send(request)),
                Step::Done(listed) => self.listed(listed),
            },
            Stage::Tagged(reading) | Stage::Listed(reading) => {
                match reading.answer(self.session, response)? {
                    Step::Send(request) => return Ok(Step::Send(request)),
                    Step::Done(None) => {}
                    Step::Done(Some(fetched)) => {
                        // One that is listed too is read once.
                        self.manifests
                            .retain(|listed| listed.digest() != fetched.digest());
                        self.keep(fetched.manifest(), told)?;
                    }
                }
                self.go_on()
            }
            Stage::Layer(stored) => {
                let bytes = match stored.answer(self.session, response)? {
                    Step::Send(request) => return Ok(Step::Send(request)),
                    Step::Done(bytes) => bytes,
                };
                if let Some(((form, layer), bytes)) = self.layers.pop_front().zip(bytes) {
                    self.found.push(Signed { form, layer, bytes });
                }
                self.go_on()
            }
        }
    }
}

#[cfg(test)]
mod tests;
