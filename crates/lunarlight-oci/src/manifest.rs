//! A manifest, read: an index of platforms, or one image with its config
//! and its layers.

use std::collections::BTreeMap;

use lunarlight_http::MediaReading;
use serde::{Deserialize, Serialize};

use crate::digest::Digest;
use crate::error::{Error, Kind};
use crate::media::{self, Form};
use crate::platform::{self, Platform};

/// The most bytes of a manifest read: what the distribution specification
/// asks every registry to take, so no registry holds a longer one.
pub const MOST_MANIFEST: usize = 4 << 20;

/// The annotation an index marks the attestations it lists with, beside
/// the images they attest.
const REFERENCE_TYPE: &str = "vnd.docker.reference.type";

/// What points at content: its media type, its digest and its length, and
/// what an index or an artifact says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Descriptor {
    media_type: String,
    digest: Digest,
    size: u64,
    platform: Option<Platform>,
    annotations: BTreeMap<String, String>,
    artifact_type: Option<String>,
}

impl Descriptor {
    /// The descriptor of `bytes`, of `media_type`: their SHA-256 digest
    /// and their length, for content about to be pushed.
    #[must_use]
    pub fn of(media_type: &str, bytes: &[u8]) -> Self {
        Self::addressed(media_type, Digest::sha256(bytes), bytes)
    }

    /// The descriptor of `bytes`, of `media_type`, addressed by `digest`,
    /// which the caller has checked is theirs: a blob mounted by a digest
    /// of another algorithm keeps it.
    pub(crate) fn addressed(media_type: &str, digest: Digest, bytes: &[u8]) -> Self {
        Self {
            media_type: media_type.to_owned(),
            digest,
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            platform: None,
            annotations: BTreeMap::new(),
            artifact_type: None,
        }
    }

    /// The same descriptor, of the artifact type `artifact_type`, with
    /// `annotations`: what a registry lists a manifest as among the
    /// referrers of another.
    pub(crate) fn referring(
        mut self,
        artifact_type: &str,
        annotations: BTreeMap<String, String>,
    ) -> Self {
        self.artifact_type = Some(artifact_type.to_owned());
        self.annotations = annotations;
        self
    }

    /// The same descriptor, annotated with `name` set to `value`.
    #[must_use]
    pub fn annotated(mut self, name: &str, value: &str) -> Self {
        self.annotations.insert(name.to_owned(), value.to_owned());
        self
    }

    /// The media type of what it points at.
    #[must_use]
    pub fn media_type(&self) -> &str {
        &self.media_type
    }

    /// The digest of what it points at.
    #[must_use]
    pub const fn digest(&self) -> &Digest {
        &self.digest
    }

    /// How many bytes what it points at has.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }

    /// The platform an index says the image it points at runs on, where it
    /// says one.
    #[must_use]
    pub const fn platform(&self) -> Option<&Platform> {
        self.platform.as_ref()
    }

    /// Its annotations, by name.
    #[must_use]
    pub const fn annotations(&self) -> &BTreeMap<String, String> {
        &self.annotations
    }

    /// The type of the artifact it points at, where it says one.
    #[must_use]
    pub fn artifact_type(&self) -> Option<&str> {
        self.artifact_type.as_deref()
    }

    /// Whether an index's entry stands for an image of a platform, and not
    /// for an attestation of one: it carries no reference type, and no
    /// platform of `unknown`.
    fn image(&self) -> bool {
        !self.annotations.contains_key(REFERENCE_TYPE)
            && self
                .platform
                .as_ref()
                .is_none_or(|platform| !platform.unknown())
    }

    /// `written` read, its digest held to the grammar.
    fn read(written: WrittenDescriptor) -> Result<Self, Error> {
        Ok(Self {
            media_type: written.media_type,
            digest: Digest::parse(&written.digest)?,
            size: written.size,
            platform: written.platform.map(Platform::from),
            annotations: written.annotations.unwrap_or_default(),
            artifact_type: written.artifact_type,
        })
    }
}

/// An index: a manifest for each platform, and what else it lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    media_type: String,
    manifests: Vec<Descriptor>,
    annotations: BTreeMap<String, String>,
}

impl Index {
    /// Its media type, OCI's or Docker's.
    #[must_use]
    pub fn media_type(&self) -> &str {
        &self.media_type
    }

    /// Every entry it lists, in its order, attestations among them.
    #[must_use]
    pub fn manifests(&self) -> &[Descriptor] {
        &self.manifests
    }

    /// Its annotations, by name.
    #[must_use]
    pub const fn annotations(&self) -> &BTreeMap<String, String> {
        &self.annotations
    }

    /// The entries that are images of a platform, in its order: those it
    /// lists beside them for an attestation, marked by a reference type or
    /// a platform of `unknown`, left out.
    pub fn images(&self) -> impl Iterator<Item = &Descriptor> {
        self.manifests.iter().filter(|entry| entry.image())
    }

    /// The platform of each of its images, in its order.
    pub fn platforms(&self) -> impl Iterator<Item = &Platform> {
        self.images().filter_map(Descriptor::platform)
    }

    /// The first of its images that is for `platform`: the same operating
    /// system, architecture and variant, each in the form
    /// [`Platform`] matches it in.
    #[must_use]
    pub fn choose(&self, platform: &Platform) -> Option<&Descriptor> {
        self.images()
            .find(|entry| entry.platform.as_ref() == Some(platform))
    }
}

/// One image, or an artifact: its config and its layers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    media_type: String,
    artifact_type: Option<String>,
    config: Descriptor,
    layers: Vec<Descriptor>,
    subject: Option<Descriptor>,
    annotations: BTreeMap<String, String>,
}

impl Image {
    /// Its media type, OCI's or Docker's.
    #[must_use]
    pub fn media_type(&self) -> &str {
        &self.media_type
    }

    /// The type of artifact it is, where it says one.
    #[must_use]
    pub fn artifact_type(&self) -> Option<&str> {
        self.artifact_type.as_deref()
    }

    /// Its config: for an image, when it was made and how it runs.
    #[must_use]
    pub const fn config(&self) -> &Descriptor {
        &self.config
    }

    /// Its layers, in their order.
    #[must_use]
    pub fn layers(&self) -> &[Descriptor] {
        &self.layers
    }

    /// The manifest it refers to, where it is an artifact about another,
    /// such as a signature.
    #[must_use]
    pub const fn subject(&self) -> Option<&Descriptor> {
        self.subject.as_ref()
    }

    /// Its annotations, by name.
    #[must_use]
    pub const fn annotations(&self) -> &BTreeMap<String, String> {
        &self.annotations
    }
}

/// A manifest: an index, or an image.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Manifest {
    /// An index of manifests.
    Index(Index),
    /// One image, or an artifact, boxed as it is the larger by far.
    Image(Box<Image>),
}

impl Manifest {
    /// `body` read as a manifest, which a registry answered with
    /// `content_type`, where it named one, read as `reading` says.
    ///
    /// Its form is the media type the body names, else the one the answer
    /// names where that is a manifest's, else its shape: a list of
    /// manifests without a config is an index, and one with a config an
    /// image. Docker's first schema, and anything else that names another
    /// media type, is not read.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLong`] past [`MOST_MANIFEST`], [`Kind::Malformed`] where
    /// it is not the JSON a manifest is, [`Kind::UnknownMediaType`] where
    /// it is of a media type or schema version this does not read, and the
    /// kind of a digest in it that is not one.
    pub fn read(
        body: &[u8],
        content_type: Option<&str>,
        reading: MediaReading,
    ) -> Result<Self, Error> {
        if body.len() > MOST_MANIFEST {
            return Err(Error::new(Kind::TooLong));
        }
        let written: Written =
            lunarlight_json::strict::from_slice(body).map_err(|_| Error::new(Kind::Malformed))?;
        if written.schema_version != 2 {
            return Err(Error::new(Kind::UnknownMediaType));
        }
        let answered = content_type
            .and_then(|answered| media::essence(answered, reading))
            .filter(|essence| Form::of(essence).is_some());
        let (media_type, form) = match (&written.media_type, answered) {
            (Some(declared), _) => (declared.clone(), Form::of(declared)),
            (None, Some(essence)) => {
                let form = Form::of(&essence);
                (essence, form)
            }
            (None, None) => shaped(&written),
        };
        let annotations = written.annotations.unwrap_or_default();
        match form {
            Some(Form::Index) => Ok(Self::Index(Index {
                media_type,
                manifests: descriptors(written.manifests.ok_or_else(malformed)?)?,
                annotations,
            })),
            Some(Form::Image) => Ok(Self::Image(Box::new(Image {
                media_type,
                artifact_type: written.artifact_type,
                config: Descriptor::read(written.config.ok_or_else(malformed)?)?,
                layers: descriptors(written.layers.unwrap_or_default())?,
                subject: written.subject.map(Descriptor::read).transpose()?,
                annotations,
            }))),
            None => Err(Error::new(Kind::UnknownMediaType)),
        }
    }

    /// What it is: an index or an image.
    #[must_use]
    pub const fn form(&self) -> Form {
        match self {
            Self::Index(_) => Form::Index,
            Self::Image(_) => Form::Image,
        }
    }

    /// Its media type.
    #[must_use]
    pub fn media_type(&self) -> &str {
        match self {
            Self::Index(index) => index.media_type(),
            Self::Image(image) => image.media_type(),
        }
    }

    /// Its annotations, by name.
    #[must_use]
    pub const fn annotations(&self) -> &BTreeMap<String, String> {
        match self {
            Self::Index(index) => index.annotations(),
            Self::Image(image) => image.annotations(),
        }
    }
}

/// The error of a manifest that lacks what its form needs.
fn malformed() -> Error {
    Error::new(Kind::Malformed)
}

/// Every descriptor of `written` read.
fn descriptors(written: Vec<WrittenDescriptor>) -> Result<Vec<Descriptor>, Error> {
    written.into_iter().map(Descriptor::read).collect()
}

/// The media type and form a manifest that names neither has by its shape.
fn shaped(written: &Written) -> (String, Option<Form>) {
    match (&written.manifests, &written.config) {
        (Some(_), None) => (media::OCI_INDEX.to_owned(), Some(Form::Index)),
        (_, Some(_)) => (media::OCI_MANIFEST.to_owned(), Some(Form::Image)),
        (None, None) => (String::new(), None),
    }
}

/// A manifest as it is written.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Written {
    schema_version: u64,
    media_type: Option<String>,
    artifact_type: Option<String>,
    manifests: Option<Vec<WrittenDescriptor>>,
    config: Option<WrittenDescriptor>,
    layers: Option<Vec<WrittenDescriptor>>,
    subject: Option<WrittenDescriptor>,
    annotations: Option<BTreeMap<String, String>>,
}

/// A descriptor as it is written.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WrittenDescriptor {
    media_type: String,
    digest: String,
    size: u64,
    platform: Option<platform::Written>,
    annotations: Option<BTreeMap<String, String>>,
    artifact_type: Option<String>,
}

/// An artifact's manifest, to push: an OCI image manifest whose config is
/// the empty descriptor, its layers, and what it says of itself.
///
/// The config it names is [`EMPTY_JSON`](media::EMPTY_JSON), which is
/// pushed as a blob like each layer before the manifest is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    kind: String,
    layers: Vec<Descriptor>,
    subject: Option<Descriptor>,
    annotations: BTreeMap<String, String>,
}

impl Artifact {
    /// An artifact of the type `artifact_type`, with no layers yet.
    #[must_use]
    pub fn new(artifact_type: &str) -> Self {
        Self {
            kind: artifact_type.to_owned(),
            layers: Vec::new(),
            subject: None,
            annotations: BTreeMap::new(),
        }
    }

    /// The same artifact, with `layer` after its other layers.
    #[must_use]
    pub fn layer(mut self, layer: Descriptor) -> Self {
        self.layers.push(layer);
        self
    }

    /// The same artifact, about the manifest `subject`, as a signature or an
    /// attestation is.
    #[must_use]
    pub fn subject(mut self, subject: Descriptor) -> Self {
        self.subject = Some(subject);
        self
    }

    /// The same artifact, annotated with `name` set to `value`.
    #[must_use]
    pub fn annotated(mut self, name: &str, value: &str) -> Self {
        self.annotations.insert(name.to_owned(), value.to_owned());
        self
    }

    /// The descriptor of its config, the empty one.
    #[must_use]
    pub fn config() -> Descriptor {
        Descriptor::of(media::OCI_EMPTY, media::EMPTY_JSON)
    }

    /// Its manifest, as JSON, of the media type
    /// [`OCI_MANIFEST`](media::OCI_MANIFEST).
    #[must_use]
    pub fn manifest(&self) -> Vec<u8> {
        let shown = |descriptor: &Descriptor| Shown {
            media_type: descriptor.media_type.clone(),
            digest: descriptor.digest.to_string(),
            size: descriptor.size,
            annotations: descriptor.annotations.clone(),
            artifact_type: descriptor.artifact_type.clone(),
        };
        let manifest = ShownManifest {
            schema_version: 2,
            media_type: media::OCI_MANIFEST,
            artifact_type: &self.kind,
            config: shown(&Self::config()),
            layers: self.layers.iter().map(shown).collect(),
            subject: self.subject.as_ref().map(shown),
            annotations: self.annotations.clone(),
        };
        // Only a map whose keys are not text can fail to be written, and
        // every map here is keyed by text.
        serde_json::to_vec(&manifest).unwrap_or_default()
    }
}

/// An artifact's manifest as it is written.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownManifest<'a> {
    schema_version: u8,
    media_type: &'a str,
    artifact_type: &'a str,
    config: Shown,
    layers: Vec<Shown>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subject: Option<Shown>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    annotations: BTreeMap<String, String>,
}

/// A descriptor as it is written.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    media_type: String,
    digest: String,
    size: u64,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    annotations: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    artifact_type: Option<String>,
}

#[cfg(test)]
mod tests;
