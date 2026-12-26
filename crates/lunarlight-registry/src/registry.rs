//! The registries whose packages are read, and where each answers.

use lunarlight_version::Scheme;

use crate::limits::{
    MOST_METADATA_BYTES, MOST_PACKUMENT_BYTES, MOST_PAGE_BYTES, MOST_PROJECT_BYTES,
};

/// The npm registry, which serves every package's metadata, its
/// packument, at one path.
pub const NPM_API: &str = "https://registry.npmjs.org";

/// crates.io's API. Its crawler policy asks every request to say who sends
/// it, and refuses one that does not.
pub const CRATES_IO_API: &str = "https://crates.io/api/v1";

/// Packagist's Composer repository, which serves each package's metadata
/// as Composer 2 reads it. Private Packagist and Satis serve the same at
/// their own bases.
pub const PACKAGIST_API: &str = "https://repo.packagist.org";

/// Where packagist.org lists a vendor's packages, which its Composer
/// repository does not: where [`Api::public`](crate::Api::public) asks for
/// one, and nowhere another API does unless its caller says so.
pub const PACKAGIST_LISTING_API: &str = "https://packagist.org";

/// `PyPI`'s Simple API (PEP 503 and PEP 691). Any Python index serves the
/// same at its own base, such as `https://<host>/simple`.
pub const PYPI_API: &str = "https://pypi.org/simple";

/// Docker Hub's own API, which lists a repository's tags with when each was
/// pushed. The registry that serves its images, and lists its tags without
/// their times, is a container registry, which `lunarlight-oci` reads.
pub const HUB_API: &str = "https://hub.docker.com/v2";

/// A package registry whose versions are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Registry {
    /// The npm registry, or any registry that serves npm's packuments, such
    /// as Verdaccio or a mirror.
    Npm,
    /// crates.io.
    CratesIo,
    /// Packagist, or any Composer repository that serves its metadata at
    /// `/p2/`, such as Private Packagist.
    Packagist,
    /// `PyPI`, or any Python index serving its Simple API.
    PyPi,
    /// Docker Hub, whose tags are a repository's versions.
    DockerHub,
}

// `Registry::named`, the value whose name is the one asked for.
lunarlight_named::named!(Registry);

impl Registry {
    /// Every registry.
    pub const ALL: [Self; 5] = [
        Self::Npm,
        Self::CratesIo,
        Self::Packagist,
        Self::PyPi,
        Self::DockerHub,
    ];

    /// Its name, in lower case: `npm`, `crates-io`, `packagist`, `pypi` or
    /// `docker-hub`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Npm => "npm",
            Self::CratesIo => "crates-io",
            Self::Packagist => "packagist",
            Self::PyPi => "pypi",
            Self::DockerHub => "docker-hub",
        }
    }

    /// The API of its public instance.
    #[must_use]
    pub const fn public_api(self) -> &'static str {
        match self {
            Self::Npm => NPM_API,
            Self::CratesIo => CRATES_IO_API,
            Self::Packagist => PACKAGIST_API,
            Self::PyPi => PYPI_API,
            Self::DockerHub => HUB_API,
        }
    }

    /// The scheme its versions are written in, which says how two of them
    /// are ordered: npm's and crates.io's are Semantic Versioning's,
    /// Packagist's Composer's, `PyPI`'s PEP 440's, and Docker Hub's are tags.
    #[must_use]
    pub const fn scheme(self) -> Scheme {
        match self {
            Self::Npm | Self::CratesIo => Scheme::SemVer,
            Self::Packagist => Scheme::Composer,
            Self::PyPi => Scheme::Pep440,
            Self::DockerHub => Scheme::Tag,
        }
    }

    /// Whether it lists a package's versions page by page, the most recent
    /// first: crates.io and Docker Hub do, and the others answer every
    /// version at once.
    #[must_use]
    pub const fn pages(self) -> bool {
        matches!(self, Self::CratesIo | Self::DockerHub)
    }

    /// The most bytes of its answer read, where the caller sets no other:
    /// a package's whole metadata on npm, Packagist and `PyPI`, which runs to
    /// megabytes for a package of many versions, and a page elsewhere.
    #[must_use]
    pub const fn most_answer(self) -> usize {
        match self {
            Self::Npm => MOST_PACKUMENT_BYTES,
            Self::Packagist => MOST_METADATA_BYTES,
            Self::PyPi => MOST_PROJECT_BYTES,
            Self::CratesIo | Self::DockerHub => MOST_PAGE_BYTES,
        }
    }
}
