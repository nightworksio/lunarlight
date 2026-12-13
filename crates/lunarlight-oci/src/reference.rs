//! An image reference, `ghcr.io/owner/app:1.2@sha256:…`, read as Docker and
//! every registry client read one.

use std::fmt;
use std::net::Ipv6Addr;

use lunarlight_http::base::{bracketed, host_and_port};
use lunarlight_version::{Limits as TagLimits, MOST_TAG_BYTES, Tag};

use crate::digest::Digest;
use crate::error::{Error, Kind};

/// The most bytes a reference's name may have, its registry and its
/// repository together, as the reference grammar bounds it. The bound holds
/// with Docker Hub's names filled in, `docker.io/library/` where it names
/// none, so that every name read writes back within it.
pub const MOST_NAME: usize = 255;

/// The most bytes of a reference read: the longest name, tag and digest,
/// with their separators. A reference is checked against this before it is
/// read.
pub const MOST_REFERENCE: usize = 1024;

/// Docker Hub, as a reference names it: an image named without a registry
/// is on it.
pub const DOCKER_HUB: &str = "docker.io";

/// Another name of Docker Hub, which references written for older clients
/// carry.
const DOCKER_HUB_INDEX: &str = "index.docker.io";

/// Where Docker Hub keeps the images it publishes itself, which a name of
/// one part on it stands for.
const OFFICIAL: &str = "library/";

/// The tag a reference that names neither a tag nor a digest stands for.
pub const LATEST: &str = "latest";

/// An image reference: a registry, a repository in it, and the tag or the
/// digest of one of its manifests, where it names them.
///
/// Read as Docker reads one. A first part before a `/` is the registry
/// where it has a `.` or a `:` in it, is `localhost`, or has a capital
/// letter; otherwise the image is on Docker Hub, `docker.io`, and a name of
/// one part there is one of Docker Hub's own, under `library/`. So
/// `alpine` is `docker.io/library/alpine`, and `index.docker.io` is
/// `docker.io` too, in any case, as a host name carries none. Any other
/// registry is held as it is written, so that the reference writes back
/// as itself: `Registry/app` names the registry `Registry`, which
/// `registry/app` does not.
///
/// A reference that names a digest is pinned to the content of that
/// digest, whatever its tag says; one that names neither is asked for by
/// [`LATEST`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Reference {
    registry: String,
    repository: String,
    tag: Option<Tag>,
    digest: Option<Digest>,
}

impl Reference {
    /// `text` read as an image reference.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] for no text, [`Kind::TooLong`] past
    /// [`MOST_REFERENCE`] or a name past [`MOST_NAME`] once Docker Hub's
    /// names are filled in, and
    /// [`Kind::BadRegistry`], [`Kind::BadRepository`], [`Kind::BadTag`],
    /// [`Kind::BadDigest`] or [`Kind::UnsupportedAlgorithm`] for the part
    /// that is not written as the grammar says.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.is_empty() {
            return Err(Error::new(Kind::Empty));
        }
        if text.len() > MOST_REFERENCE {
            return Err(Error::new(Kind::TooLong));
        }
        let (named, digest) = match text.split_once('@') {
            Some((named, digest)) => (named, Some(Digest::parse(digest)?)),
            None => (text, None),
        };
        let last = named.rfind('/').map_or(0, |slash| slash.saturating_add(1));
        let (name, tag) = match named.get(last..).and_then(|tail| tail.find(':')) {
            Some(colon) => {
                let at = last.saturating_add(colon);
                let tag = named.get(at.saturating_add(1)..).unwrap_or_default();
                (named.get(..at).unwrap_or_default(), Some(tag_of(tag)?))
            }
            None => (named, None),
        };
        let (registry, repository) = split(name)?;
        if registry
            .len()
            .saturating_add(1)
            .saturating_add(repository.len())
            > MOST_NAME
        {
            return Err(Error::new(Kind::TooLong));
        }
        Ok(Self {
            registry,
            repository,
            tag,
            digest,
        })
    }

    /// The registry, as a reference names it: a host with any port, such as
    /// `docker.io` or `localhost:5000`.
    #[must_use]
    pub fn registry(&self) -> &str {
        &self.registry
    }

    /// The repository in the registry, such as `library/alpine`.
    #[must_use]
    pub fn repository(&self) -> &str {
        &self.repository
    }

    /// The tag, where it names one.
    #[must_use]
    pub const fn tag(&self) -> Option<&Tag> {
        self.tag.as_ref()
    }

    /// The digest, where it names one.
    #[must_use]
    pub const fn digest(&self) -> Option<&Digest> {
        self.digest.as_ref()
    }

    /// What its manifest is asked for by: its digest where it names one,
    /// which pins it, else its tag, else [`LATEST`].
    #[must_use]
    pub fn target(&self) -> String {
        match (&self.digest, &self.tag) {
            (Some(digest), _) => digest.to_string(),
            (None, Some(tag)) => tag.to_string(),
            (None, None) => LATEST.to_owned(),
        }
    }

    /// The same image, pinned to `digest`: what a tag resolved to, kept so
    /// that the next pull gets the same content.
    #[must_use]
    pub fn pinned(&self, digest: Digest) -> Self {
        Self {
            digest: Some(digest),
            ..self.clone()
        }
    }
}

/// The reference in full: its registry, its repository, and its tag and
/// digest where it names them, so that it reads back as itself.
impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.registry, self.repository)?;
        if let Some(tag) = &self.tag {
            write!(f, ":{tag}")?;
        }
        if let Some(digest) = &self.digest {
            write!(f, "@{digest}")?;
        }
        Ok(())
    }
}

/// `text` read as a tag, read no further than the [`MOST_TAG_BYTES`] bytes of
/// ASCII the registry grammar bounds one at.
pub(crate) fn tag_of(text: &str) -> Result<Tag, Error> {
    Tag::read(text, &TagLimits::default().length(MOST_TAG_BYTES))
        .map_err(|_| Error::new(Kind::BadTag))
}

/// What a manifest is asked for by: a digest where `text` has a `:`, as no
/// tag does, and a tag otherwise.
pub(crate) fn target_of(text: &str) -> Result<Result<Digest, Tag>, Error> {
    if text.contains(':') {
        Digest::parse(text).map(Ok)
    } else {
        tag_of(text).map(Err)
    }
}

/// The registry and the repository `name` names, Docker Hub's names filled
/// in where it names none.
fn split(name: &str) -> Result<(String, String), Error> {
    let (registry, path) = match name.split_once('/') {
        Some((first, rest)) if names_a_registry(first) => {
            if !registry_written(first) {
                return Err(Error::new(Kind::BadRegistry));
            }
            (first, rest)
        }
        _ => (DOCKER_HUB, name),
    };
    if !repository_written(path) {
        return Err(Error::new(Kind::BadRepository));
    }
    let registry = if registry.eq_ignore_ascii_case(DOCKER_HUB)
        || registry.eq_ignore_ascii_case(DOCKER_HUB_INDEX)
    {
        DOCKER_HUB
    } else {
        registry
    };
    let repository = if registry == DOCKER_HUB && !path.contains('/') {
        format!("{OFFICIAL}{path}")
    } else {
        path.to_owned()
    };
    Ok((registry.to_owned(), repository))
}

/// Whether the first part of a name, before a `/`, is a registry and not
/// the first part of a repository on Docker Hub.
fn names_a_registry(first: &str) -> bool {
    first.contains(['.', ':'])
        || first == "localhost"
        || first.bytes().any(|byte| byte.is_ascii_uppercase())
}

/// Whether `registry` is a host with any port: a name of letters, digits and
/// inner dashes joined by dots, or an IPv6 address in brackets, then any
/// `:` and port.
///
/// The host and the port are read as `http`'s [`host_and_port`] reads every
/// authority, so a registry is reached at the port a client reads in it:
/// digits up to 65535, zeros before them among them.
fn registry_written(registry: &str) -> bool {
    let Ok((host, _)) = host_and_port(registry) else {
        return false;
    };
    match bracketed(host) {
        Some(address) => address.parse::<Ipv6Addr>().is_ok(),
        None => host.split('.').all(label),
    }
}

/// Whether `part` is one label of a host name: letters and digits, with
/// dashes only between them.
fn label(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('-')
        && !part.ends_with('-')
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Whether `path` is a repository as a registry names one: components
/// joined by `/`, each lower-case letters and digits parted by `.`, `_`,
/// `__` or one or more `-`, as the distribution specification's grammar
/// writes it.
///
/// A name in upper case is refused, as every registry refuses it: reading
/// one would move the refusal from here to the registry. A caller that
/// checks a name before it starts a [`Session`](crate::Session) asks this,
/// and the session asks the same.
///
/// ```
/// use lunarlight_oci::repository_written;
///
/// assert!(repository_written("library/alpine"));
/// assert!(repository_written("acme/app__x.y-z"));
/// assert!(!repository_written("Acme/app"));
/// assert!(!repository_written("acme//app"));
/// ```
#[must_use]
pub fn repository_written(path: &str) -> bool {
    !path.is_empty() && path.split('/').all(component)
}

/// Whether `part` is one component of a repository's path.
fn component(part: &str) -> bool {
    let alnum = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    let bytes = part.as_bytes();
    let (Some(&first), Some(&last)) = (bytes.first(), bytes.last()) else {
        return false;
    };
    if !alnum(first) || !alnum(last) {
        return false;
    }
    part.split(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        .all(|separator| {
            matches!(separator, "" | "." | "_" | "__") || separator.bytes().all(|byte| byte == b'-')
        })
}

#[cfg(test)]
mod tests;
