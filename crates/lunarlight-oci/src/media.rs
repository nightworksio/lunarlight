//! The media types a registry and its client name manifests and blobs by.

use lunarlight_http::{MediaReading, MediaType};

/// An OCI image index: one manifest for each platform an image is built
/// for.
pub const OCI_INDEX: &str = "application/vnd.oci.image.index.v1+json";

/// An OCI image manifest: one image, or an artifact, with its config and
/// its layers.
pub const OCI_MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";

/// Docker's manifest list, the index of its second schema.
pub const DOCKER_LIST: &str = "application/vnd.docker.distribution.manifest.list.v2+json";

/// Docker's image manifest of its second schema.
pub const DOCKER_MANIFEST: &str = "application/vnd.docker.distribution.manifest.v2+json";

/// The empty descriptor's media type: the config of an artifact that needs
/// none.
pub const OCI_EMPTY: &str = "application/vnd.oci.empty.v1+json";

/// What the empty descriptor addresses: `{}`.
pub const EMPTY_JSON: &[u8] = b"{}";

/// The config of an image, which says how it runs.
pub const OCI_IMAGE_CONFIG: &str = "application/vnd.oci.image.config.v1+json";

/// The config of an image of Docker's second schema.
pub const DOCKER_IMAGE_CONFIG: &str = "application/vnd.docker.container.image.v1+json";

/// The artifact type cosign gives a signature it keeps as a referrer, and
/// the one the manifest under its `sha256-<hex>.sig` tag is read as, so
/// that a signature reads alike wherever it is kept.
pub const COSIGN_SIGNATURE: &str = "application/vnd.dev.cosign.artifact.sig.v1+json";

/// The artifact type cosign gives the attestations it keeps as a referrer,
/// the type of an in-toto statement.
pub const IN_TOTO: &str = "application/vnd.in-toto+json";

/// The artifact type a Sigstore bundle is kept as a referrer under, which
/// is its layer's media type too.
pub const SIGSTORE_BUNDLE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";

/// The media type of a layer that holds what cosign signs of an image, the
/// signature in the layer's annotations.
pub const COSIGN_PAYLOAD: &str = "application/vnd.dev.cosign.simplesigning.v1+json";

/// The media type of a layer that holds an attestation in an envelope of
/// DSSE's.
pub const DSSE_ENVELOPE: &str = "application/vnd.dsse.envelope.v1+json";

/// The media type of a blob being uploaded, which says nothing of what it
/// is: its manifest says that.
pub const OCTET_STREAM: &str = "application/octet-stream";

/// The indexes, OCI's and Docker's.
const INDEXES: [&str; 2] = [OCI_INDEX, DOCKER_LIST];

/// The image manifests, OCI's and Docker's.
const IMAGES: [&str; 2] = [OCI_MANIFEST, DOCKER_MANIFEST];

/// What a manifest is asked for as: an index or an image, of OCI or of
/// Docker's second schema. A registry that holds an image in another form
/// converts it, or answers that it has none.
pub const ACCEPT: &str = "application/vnd.oci.image.index.v1+json, application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.list.v2+json, application/vnd.docker.distribution.manifest.v2+json";

/// What a manifest is: an index of manifests, or one image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Form {
    /// An index, which lists a manifest for each platform.
    Index,
    /// An image, or an artifact, with its config and its layers.
    Image,
}

impl Form {
    /// The form a manifest of the media type `media_type` has, where it is
    /// one this reads; any parameters after a `;` and the case of the type
    /// aside. A text that is no media type, as http reads one strictly,
    /// has none.
    #[must_use]
    pub fn of(media_type: &str) -> Option<Self> {
        let essence = essence(media_type, MediaReading::Strict)?;
        if INDEXES.contains(&essence.as_str()) {
            Some(Self::Index)
        } else if IMAGES.contains(&essence.as_str()) {
            Some(Self::Image)
        } else {
            None
        }
    }

    /// The form's name, `index` or `image`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Index => "index",
            Self::Image => "image",
        }
    }
}

/// A media type without its parameters, in lower case, as http reads it
/// by `reading`: a type carries no case, and a `Content-Type` may add a
/// `charset`. Nothing where `media_type` is no media type.
pub(crate) fn essence(media_type: &str, reading: MediaReading) -> Option<String> {
    MediaType::read(media_type, reading).map(|parsed| parsed.essence().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_manifest_type_has_its_form() {
        assert_eq!(Form::of(OCI_INDEX), Some(Form::Index));
        assert_eq!(Form::of(DOCKER_LIST), Some(Form::Index));
        assert_eq!(Form::of(OCI_MANIFEST), Some(Form::Image));
        assert_eq!(Form::of(DOCKER_MANIFEST), Some(Form::Image));
        assert_eq!(
            Form::of(" Application/VND.OCI.image.index.v1+json; charset=utf-8"),
            Some(Form::Index)
        );
        assert_eq!(Form::of("application/json"), None);
        assert_eq!(
            Form::of("application/vnd.oci.image.index.v1+json; charset"),
            None
        );
        assert_eq!(Form::of(""), None);
        assert_eq!(
            Form::of("application/vnd.docker.distribution.manifest.v1+prettyjws"),
            None
        );
        assert_eq!(Form::Index.as_str(), "index");
        assert_eq!(Form::Image.as_str(), "image");
    }

    #[test]
    fn every_form_is_accepted() {
        for media_type in INDEXES.iter().chain(&IMAGES) {
            assert!(ACCEPT.contains(media_type), "{media_type}");
        }
        assert_eq!(ACCEPT.split(", ").count(), 4);
    }
}
