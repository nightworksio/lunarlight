//! Why a repository's files were not taken.

use lunarlight_crypto::CryptoError;
use lunarlight_http::{ServiceAnswer, UnansweredKind};
use lunarlight_said::Message;
use lunarlight_store::StoreError;

use crate::messages;

/// What was wrong.
///
/// What is refused is refused whole: the file is not kept, and what was
/// trusted before it is trusted still.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The address of the metadata or of the targets is not one other
    /// addresses are below.
    BadUrl,
    /// The file is not the JSON its role is written as.
    Malformed,
    /// The file is written by another major version of the specification
    /// than the one read here, which is the first.
    SpecVersion,
    /// A key is listed under an id that is not the hash of it, where the
    /// repository is read with
    /// [`Repository::only_hashed_key_ids`](crate::Repository::only_hashed_key_ids).
    KeyId,
    /// Fewer of the role's keys signed the file than the role asks for.
    Signature,
    /// Fewer of the role's keys were found to have signed the file than the
    /// role asks for, and the verifier would not check one of them, as
    /// [`Error::crypto`] says.
    Unverifiable,
    /// The file is older than the one trusted before it, or lists an older
    /// one, or a root is not the next after the one that vouches for it.
    Rollback,
    /// The file has expired, so newer ones may be kept from this client.
    Freeze,
    /// The file is not the one the file above it lists, by its version, its
    /// length or its hash, or a role is not listed at all: files of two
    /// repositories, or of two moments of one, stand side by side.
    Mix,
    /// The file is longer than is read.
    TooLong,
    /// More roots follow the one that was trusted than are followed at a
    /// time. Each root that was followed is kept, and the next renewal goes
    /// on from the last of them.
    TooManyRoots,
    /// More roles were asked about a target than are at a time.
    TooManyRoles,
    /// The path is not one of a target: a part of it is empty, `.` or `..`,
    /// or it has a backslash, so that it could lead out of where the targets
    /// are.
    BadPath,
    /// No role that is trusted with the path lists a target there.
    NoTarget,
    /// The target's bytes are not of the length and the hashes it is listed
    /// with.
    WrongTarget,
    /// A file is listed with no hash that is computed here: SHA-256,
    /// SHA-384 and SHA-512 are.
    UnknownHash,
    /// The repository answered with a status that is no file.
    Answered,
    /// Nothing answered, as the client's [`UnansweredKind`] says.
    Unanswered(UnansweredKind),
    /// The store the files are kept in did not do what it was asked, as
    /// [`Error::store`] says.
    Store,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::BadUrl => "bad_url",
            Self::Malformed => "malformed",
            Self::SpecVersion => "spec_version",
            Self::KeyId => "key_id",
            Self::Signature => "signature",
            Self::Unverifiable => "unverifiable",
            Self::Rollback => "rollback",
            Self::Freeze => "freeze",
            Self::Mix => "mix",
            Self::TooLong => "too_long",
            Self::TooManyRoots => "too_many_roots",
            Self::TooManyRoles => "too_many_roles",
            Self::BadPath => "bad_path",
            Self::NoTarget => "no_target",
            Self::WrongTarget => "wrong_target",
            Self::UnknownHash => "unknown_hash",
            Self::Answered => "answered",
            Self::Unanswered(_) => "unanswered",
            Self::Store => "store",
        }
    }
}

impl Kind {
    const fn message(self) -> Message<'static> {
        match self {
            Self::BadUrl => messages::kind_bad_url(),
            Self::Malformed => messages::kind_malformed(),
            Self::SpecVersion => messages::kind_spec_version(),
            Self::KeyId => messages::kind_key_id(),
            Self::Signature => messages::kind_signature(),
            Self::Unverifiable => messages::kind_unverifiable(),
            Self::Rollback => messages::kind_rollback(),
            Self::Freeze => messages::kind_freeze(),
            Self::Mix => messages::kind_mix(),
            Self::TooLong => messages::kind_too_long(),
            Self::TooManyRoots => messages::kind_too_many_roots(),
            Self::TooManyRoles => messages::kind_too_many_roles(),
            Self::BadPath => messages::kind_bad_path(),
            Self::NoTarget => messages::kind_no_target(),
            Self::WrongTarget => messages::kind_wrong_target(),
            Self::UnknownHash => messages::kind_unknown_hash(),
            Self::Answered => messages::kind_answered(),
            Self::Unanswered(_) => messages::kind_unanswered(),
            Self::Store => messages::kind_store(),
        }
    }
}

lunarlight_said::says!(Kind);

/// Which of a repository's files an [`Error`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum File {
    /// The root, which says who signs the other three.
    Root,
    /// The timestamp, which says which snapshot is the latest.
    Timestamp,
    /// The snapshot, which says which targets files there are.
    Snapshot,
    /// The targets file the root vouches for.
    Targets,
    /// The targets file of a role another targets file trusts with some
    /// paths.
    Delegated,
    /// A target itself.
    Target,
}

impl File {
    /// Its name, in `snake_case`, the same whatever a message says.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Root => "root",
            Self::Timestamp => "timestamp",
            Self::Snapshot => "snapshot",
            Self::Targets => "targets",
            Self::Delegated => "delegated",
            Self::Target => "target",
        }
    }
}

impl File {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Root => messages::file_root(),
            Self::Timestamp => messages::file_timestamp(),
            Self::Snapshot => messages::file_snapshot(),
            Self::Targets => messages::file_targets(),
            Self::Delegated => messages::file_delegated(),
            Self::Target => messages::file_target(),
        }
    }
}

lunarlight_said::says!(File);

/// Whose own reason an error has beneath it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Beneath {
    /// The verifier's.
    Crypto(CryptoError),
    /// The store's.
    Store(StoreError),
}

/// Why a repository's files were not taken: its [`Kind`], the [`File`] it
/// is about, and what the repository, the verifier or the store said where
/// one of them did.
///
/// It holds nothing of what a file says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    file: Option<File>,
    answered: ServiceAnswer,
    beneath: Option<Box<Beneath>>,
}

lunarlight_http::answers!(Error.answered:
    status,
    most,
    unanswered_by,
);

lunarlight_http::answers!(Error.answered where
    unanswered => Kind::Unanswered,
    too_long => Kind::TooLong,
);

impl Error {
    /// An error of `kind` alone.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            file: None,
            answered: ServiceAnswer::NONE,
            beneath: None,
        }
    }

    /// The repository answered `status`, which is no file.
    pub(crate) fn status_of(status: u16) -> Self {
        Self {
            answered: ServiceAnswer::of(status),
            ..Self::new(Kind::Answered)
        }
    }

    /// The verifier would not check a signature that counts, as `error`
    /// says.
    pub(crate) fn unverifiable(error: CryptoError) -> Self {
        Self {
            beneath: Some(Box::new(Beneath::Crypto(error))),
            ..Self::new(Kind::Unverifiable)
        }
    }

    /// The same error, about `file`, where it is about none yet.
    pub(crate) fn about(mut self, file: File) -> Self {
        self.file = self.file.or(Some(file));
        self
    }

    /// What was wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What was wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason).
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The file it is about, where it is about one: an address that is
    /// none is about no file.
    #[must_use]
    pub const fn file(&self) -> Option<File> {
        self.file
    }

    /// Why the verifier would not check a signature, where that is the
    /// reason.
    #[must_use]
    pub fn crypto(&self) -> Option<&CryptoError> {
        match self.beneath.as_deref() {
            Some(Beneath::Crypto(error)) => Some(error),
            _ => None,
        }
    }

    /// Why the store did not do what it was asked, where that is the
    /// reason.
    #[must_use]
    pub fn store(&self) -> Option<&StoreError> {
        match self.beneath.as_deref() {
            Some(Beneath::Store(error)) => Some(error),
            _ => None,
        }
    }
}

impl From<Kind> for Error {
    fn from(kind: Kind) -> Self {
        Self::new(kind)
    }
}

impl From<StoreError> for Error {
    fn from(error: StoreError) -> Self {
        Self {
            beneath: Some(Box::new(Beneath::Store(error))),
            ..Self::new(Kind::Store)
        }
    }
}

impl Error {
    /// The file, the reason, then what the repository, the verifier or the
    /// store said.
    fn message(&self) -> Message<'static> {
        let mut said = self.answered.around(&self.kind);
        if let Some(file) = self.file {
            said = messages::of_file(&file, &said).into_owned();
        }
        match self.beneath.as_deref() {
            Some(Beneath::Crypto(error)) => messages::because(&said, error).into_owned(),
            Some(Beneath::Store(error)) => messages::because(&said, error).into_owned(),
            None => said,
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self.beneath.as_deref() {
            Some(Beneath::Crypto(error)) => Some(error),
            Some(Beneath::Store(error)) => Some(error),
            None => self.answered.source(),
        }
    }
}

#[cfg(test)]
mod tests;
