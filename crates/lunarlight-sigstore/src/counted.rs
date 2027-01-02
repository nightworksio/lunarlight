//! What a check lets count, where a caller takes less than all that is read
//! here: which bundles, which entries of a log, and whose word for when.

/// Whose word says when a signature was made, as
/// [`Check::timed_by`](crate::Check::timed_by) takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TimeSource {
    /// A timestamp authority's, over the signature itself (RFC 3161).
    Authority,
    /// A transparency log's: the moment it signed that it took the entry
    /// at, which a Rekor v2 log never says.
    Log,
}

impl TimeSource {
    /// Every source read here.
    pub const ALL: [Self; 2] = [Self::Authority, Self::Log];

    /// Its name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Authority => "authority",
            Self::Log => "log",
        }
    }
}

/// What an entry of a transparency log is of: its kind, and the version of
/// that kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EntryKind {
    /// A `hashedrekord` 0.0.1: a signature over bytes, as a Rekor v1 log
    /// writes it.
    HashedRekordV1,
    /// A `hashedrekord` 0.0.2: a signature over bytes or over an envelope,
    /// as a Rekor v2 log writes each.
    HashedRekordV2,
    /// A `dsse` 0.0.1: an envelope, by the digest of its payload.
    Dsse,
    /// An `intoto` 0.0.2: an envelope of an in-toto statement.
    Intoto,
}

impl EntryKind {
    /// Every kind read here.
    pub const ALL: [Self; 4] = [
        Self::HashedRekordV1,
        Self::HashedRekordV2,
        Self::Dsse,
        Self::Intoto,
    ];

    /// Its name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::HashedRekordV1 => "hashedrekord_v1",
            Self::HashedRekordV2 => "hashedrekord_v2",
            Self::Dsse => "dsse",
            Self::Intoto => "intoto",
        }
    }
}

/// The form a signature travels in: a version of the bundle, or none where
/// cosign keeps its parts in annotations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BundleVersion {
    /// What cosign keeps in a layer's annotations, which is no bundle of any
    /// version: an entry comes with a promise and never with a proof.
    Annotations,
    /// Version 0.1, whose entry may come with a promise alone.
    V0_1,
    /// Version 0.2, each of whose entries comes with a proof.
    V0_2,
    /// Version 0.3, whose certificate comes alone, without those above it.
    V0_3,
}

impl BundleVersion {
    /// Every version read here.
    pub const ALL: [Self; 4] = [Self::Annotations, Self::V0_1, Self::V0_2, Self::V0_3];

    /// Its name, as a vector writes it: the version's number, or
    /// `annotations`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Annotations => "annotations",
            Self::V0_1 => "0.1",
            Self::V0_2 => "0.2",
            Self::V0_3 => "0.3",
        }
    }

    /// The version the media type `media_type` names.
    pub(crate) fn of(media_type: &str) -> Option<Self> {
        match media_type {
            "application/vnd.dev.sigstore.bundle+json;version=0.1" => Some(Self::V0_1),
            "application/vnd.dev.sigstore.bundle+json;version=0.2" => Some(Self::V0_2),
            "application/vnd.dev.sigstore.bundle+json;version=0.3"
            | "application/vnd.dev.sigstore.bundle.v0.3+json" => Some(Self::V0_3),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
