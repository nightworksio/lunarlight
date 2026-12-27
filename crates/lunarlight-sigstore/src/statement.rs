//! What an attestation says: an in-toto statement, the artifacts it is of
//! and what it says of them, and SLSA's provenance among what it may say.

use std::collections::BTreeMap;
use std::fmt;

use lunarlight_crypto::Hash;
use lunarlight_encoding::{decode_hex_lower, encode_hex};
use serde::Deserialize;
use serde_json::Value;

use crate::bundle::MOST_BUNDLE_BYTES;
use crate::read::{self, hash_named};

/// The types of a statement read: in-toto's first version and the one
/// before it, which name their members alike.
const STATEMENTS: [&str; 2] = [
    "https://in-toto.io/Statement/v1",
    "https://in-toto.io/Statement/v0.1",
];

/// The predicate type of SLSA's provenance, version 1.
pub const SLSA_PROVENANCE_V1: &str = "https://slsa.dev/provenance/v1";

/// The predicate type of SLSA's provenance, version 0.2.
pub const SLSA_PROVENANCE_V0_2: &str = "https://slsa.dev/provenance/v0.2";

/// The hashes an artifact is known by, by the name in-toto gives each.
const HASHES: [(&str, Hash); 3] = [
    ("sha256", Hash::Sha256),
    ("sha384", Hash::Sha384),
    ("sha512", Hash::Sha512),
];

/// What a signature is to be of: a file, an image or a package, known by
/// its digests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact(BTreeMap<String, String>);

impl Artifact {
    /// The artifact whose bytes are `bytes`, known by its SHA-256, SHA-384
    /// and SHA-512.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        let digests = HASHES.into_iter();
        Self(
            digests
                .map(|(name, hash)| (name.to_owned(), encode_hex(&hash.digest(bytes))))
                .collect(),
        )
    }

    /// The artifact whose digest is `digest`, written as a registry writes
    /// an image's: `sha256:` and 64 hexadecimal digits in lower case, or
    /// `sha384` or `sha512` with theirs. Nothing where it is not one.
    #[must_use]
    pub fn digested(digest: &str) -> Option<Self> {
        let (name, hex) = digest.split_once(':')?;
        let length = hash_named(name)?.length();
        if decode_hex_lower(hex)?.len() != length {
            return None;
        }
        Some(Self(BTreeMap::from([(name.to_owned(), hex.to_owned())])))
    }

    /// Whether `digests`, by the names of their hashes, are its: one at
    /// least by a hash it is known by, and none by such a hash another's.
    pub(crate) fn is(&self, digests: &BTreeMap<String, String>) -> bool {
        let mut known = false;
        for (name, own) in &self.0 {
            match digests.get(name) {
                None => {}
                Some(digest) if digest == own => known = true,
                Some(_) => return false,
            }
        }
        known
    }
}

/// An artifact a statement is of, or one a build was made from.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Resource {
    name: Option<String>,
    uri: Option<String>,
    #[serde(default)]
    digest: BTreeMap<String, String>,
}

impl Resource {
    /// Its name, which tells it from the others beside it and is no proof
    /// of what it is.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Where it is, where that is said.
    #[must_use]
    pub fn uri(&self) -> Option<&str> {
        self.uri.as_deref()
    }

    /// Its digests in hexadecimal, by the names of their hashes.
    #[must_use]
    pub const fn digests(&self) -> &BTreeMap<String, String> {
        &self.digest
    }
}

/// An in-toto statement: that something, the predicate, holds of some
/// artifacts, its subjects.
#[derive(Clone, PartialEq, Eq)]
pub struct Statement {
    subjects: Vec<Resource>,
    predicate_type: String,
    predicate: Value,
}

/// A statement as JSON writes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Written {
    #[serde(rename = "_type")]
    kind: String,
    subject: Vec<Resource>,
    predicate_type: String,
    predicate: Option<Value>,
}

impl Statement {
    /// The statement the payload `json` writes, of at least one subject,
    /// each with a digest.
    pub(crate) fn read(json: &[u8]) -> Option<Self> {
        let written: Written = read::json(json, MOST_BUNDLE_BYTES)?;
        let stated = STATEMENTS.contains(&written.kind.as_str())
            && !written.subject.is_empty()
            && written.subject.iter().all(|one| !one.digest.is_empty())
            && written.predicate.as_ref().is_none_or(Value::is_object);
        stated.then(|| Self {
            subjects: written.subject,
            predicate_type: written.predicate_type,
            predicate: written.predicate.unwrap_or_default(),
        })
    }

    /// Whether `artifact` is one of its subjects.
    pub(crate) fn is_of(&self, artifact: &Artifact) -> bool {
        self.subjects.iter().any(|one| artifact.is(&one.digest))
    }

    /// The artifacts it is of.
    #[must_use]
    pub fn subjects(&self) -> &[Resource] {
        &self.subjects
    }

    /// What kind of thing it says, as a URI. A caller that reads the
    /// predicate asks this first: a statement that is true of the artifact
    /// may still say something else of it than a build's provenance.
    #[must_use]
    pub fn predicate_type(&self) -> &str {
        &self.predicate_type
    }

    /// What it says, `null` where the type says it all.
    #[must_use]
    pub const fn predicate(&self) -> &Value {
        &self.predicate
    }

    /// The build it says the artifacts are of, where it is SLSA's
    /// provenance, version 1 or 0.2, and names its builder.
    #[must_use]
    pub fn provenance(&self) -> Option<Provenance> {
        Provenance::of(self)
    }
}

/// Shows its subjects and the type of what it says, which may be megabytes.
impl fmt::Debug for Statement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Statement")
            .field("subjects", &self.subjects.len())
            .field("predicate_type", &self.predicate_type)
            .finish_non_exhaustive()
    }
}

/// How an artifact was built, as SLSA's provenance says it.
///
/// It is the builder's own word. Whether the builder is one to believe is
/// said by who signed the statement, not by what stands in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    builder: String,
    build_type: String,
    materials: Vec<Resource>,
}

impl Provenance {
    /// The provenance `statement` holds.
    fn of(statement: &Statement) -> Option<Self> {
        let (builder, build_type, materials) = match statement.predicate_type.as_str() {
            SLSA_PROVENANCE_V1 => (
                "/runDetails/builder/id",
                "/buildDefinition/buildType",
                "/buildDefinition/resolvedDependencies",
            ),
            SLSA_PROVENANCE_V0_2 => ("/builder/id", "/buildType", "/materials"),
            _ => return None,
        };
        let text = |pointer| statement.predicate.pointer(pointer)?.as_str();
        let materials = match statement.predicate.pointer(materials) {
            None => Vec::new(),
            Some(written) => Vec::<Resource>::deserialize(written).ok()?,
        };
        Some(Self {
            builder: text(builder)?.to_owned(),
            build_type: text(build_type)?.to_owned(),
            materials,
        })
    }

    /// What built it, as a URI.
    #[must_use]
    pub fn builder(&self) -> &str {
        &self.builder
    }

    /// How it is built, as the URI of a template that says what the build's
    /// parameters mean.
    #[must_use]
    pub fn build_type(&self) -> &str {
        &self.build_type
    }

    /// What it was built from: the source, with its commit's digest, and
    /// what else the builder names.
    #[must_use]
    pub fn materials(&self) -> &[Resource] {
        &self.materials
    }
}

#[cfg(test)]
mod tests;
