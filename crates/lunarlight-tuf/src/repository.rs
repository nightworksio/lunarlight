//! Where a repository is, and the root it is trusted from.

use lunarlight_encoding::percent::{Kept, encode};
use lunarlight_http::{Base, Plain};

use crate::error::{Error, File, Kind};
use crate::kept::named;
use crate::key::Ids;
use crate::limits::Limits;
use crate::roles::{Root, Target};
use crate::signed::{Role, Signed};

/// What a target's path keeps as it is in a URL.
const PATH: Kept = Kept::UNRESERVED.with(b"/");

/// A TUF repository: where its metadata and its targets are, and the first
/// root, which the caller hands in and from which every other is followed.
///
/// The first root is what all trust comes from, so it is never fetched
/// here: it ships with the application, taken once by a person from where
/// its owner publishes it. It need not be the latest, and may have expired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    metadata: Base,
    targets: Base,
    /// The first root, read.
    pub(crate) first: Signed<Root>,
    pub(crate) limits: Limits,
    /// Which ids a file may list a key under.
    pub(crate) ids: Ids,
}

impl Repository {
    /// The repository whose metadata is below `metadata` and whose targets
    /// are below `targets`, trusted from `root`.
    ///
    /// Either address may be plain HTTP: every file is held to a signature
    /// or a hash, whoever carried it, so what an onlooker learns is which
    /// files were asked for.
    ///
    /// ```
    /// use lunarlight_tuf::{Error, Repository};
    ///
    /// fn sigstore(root: &[u8]) -> Result<Repository, Error> {
    ///     let at = "https://tuf-repo-cdn.sigstore.dev";
    ///     Repository::new(at, &format!("{at}/targets"), root)
    /// }
    /// # assert!(sigstore(b"{}").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where an address has a login, a query or a
    /// fragment, or is no HTTP address; and as the root is refused:
    /// [`Kind::Malformed`] or [`Kind::SpecVersion`]. Its signatures are
    /// checked as it is first used.
    pub fn new(metadata: &str, targets: &str, root: &[u8]) -> Result<Self, Error> {
        let base = |url: &str| Base::new(url, Plain::Allowed).map_err(|_| Kind::BadUrl);
        Ok(Self {
            metadata: base(metadata)?,
            targets: base(targets)?,
            first: Signed::read(root, Ids::Any)
                .map_err(|kind| Error::new(kind).about(File::Root))?,
            limits: Limits::new(),
            ids: Ids::Any,
        })
    }

    /// The same repository, where a file that lists a key under an id that
    /// is not the key's hash is refused: the SHA-256 of its canonical form,
    /// in lower-case hexadecimal.
    ///
    /// The specification takes any id that is unique in its file (TAP 12),
    /// and a key counts once whatever ids it is listed under, so the
    /// repository is followed either way. This is for one that holds itself
    /// to the older rule, where a file that breaks it is a sign of a tool
    /// gone wrong. Sigstore's eleventh root and the ones before it break it.
    ///
    /// ```
    /// use lunarlight_tuf::{Error, Repository};
    ///
    /// fn strict(at: &str, root: &[u8]) -> Result<Repository, Error> {
    ///     Repository::new(at, &format!("{at}/targets"), root)?.only_hashed_key_ids()
    /// }
    /// # assert!(strict("https://tuf.example", b"{}").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::KeyId`], about [`File::Root`], where the first root breaks
    /// the rule. Each file after it that does is refused as that too.
    pub fn only_hashed_key_ids(mut self) -> Result<Self, Error> {
        if self.first.role.unhashed() {
            return Err(Error::new(Kind::KeyId).about(File::Root));
        }
        self.ids = Ids::Hashed;
        Ok(self)
    }

    /// The same repository, read within `limits`.
    #[must_use]
    pub const fn within(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The part of a key of the store that is this repository's alone: the
    /// hash of where its metadata is.
    pub(crate) fn place(&self) -> String {
        named(self.metadata.as_str().trim_end_matches('/').as_bytes())
    }

    /// Where the file of the role `name` is: by its `version`, where it is
    /// asked for by one.
    pub(crate) fn metadata(&self, name: &str, version: Option<u64>) -> String {
        let name = encode(name.as_bytes(), Kept::UNRESERVED);
        let version = version.map_or_else(String::new, |version| format!("{version}."));
        below(&self.metadata, &format!("{version}{name}.json"))
    }

    /// Where `target` is: by its hash, where the repository is
    /// `consistent`.
    pub(crate) fn target(&self, target: &Target, consistent: bool) -> Result<String, Kind> {
        let hash = target.hashes().first()?;
        let path = encode(target.path().as_bytes(), PATH);
        if !consistent {
            return Ok(below(&self.targets, &path));
        }
        let file = path.rfind('/').map_or(0, |slash| slash.saturating_add(1));
        let (directory, file) = path.split_at_checked(file).unwrap_or(("", &path));
        Ok(below(&self.targets, &format!("{directory}{hash}.{file}")))
    }
}

/// The address of `file` below `base`.
fn below(base: &Base, file: &str) -> String {
    format!("{}/{file}", base.as_str().trim_end_matches('/'))
}
