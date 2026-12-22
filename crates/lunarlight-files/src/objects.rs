//! A store of whole objects by key, a bucket, and why it did not do what it
//! was asked.

use std::fmt;
use std::future::ready;
use std::time::SystemTime;

use lunarlight_secret::withheld::Quoted;

use crate::{Below, FilesError, FilesErrorKind};

lunarlight_port::port! {
    /// Whole objects by key, in a store with no directories: a bucket of
    /// S3's or of R2's.
    ///
    /// A key is any text the store takes, `/` in it or not; the store
    /// gives `/` no meaning, so `a/b` and `a/` are two keys, neither of
    /// which needs the other. An object is written whole or not at all, so a
    /// reader is answered the old object or the new one. That is all a
    /// store of objects promises, and [`ObjectFiles`](crate::ObjectFiles)
    /// builds files below a directory over it.
    ///
    /// A reference to an implementation, a `Box` of one and an `Arc` of one
    /// are each one, and so is a `dyn DynObjects`.
    pub trait Objects: Sync {
        /// What `key` holds, where it holds at most `most` bytes; nothing
        /// where the store holds no object at it.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::TooLarge`] where it holds more than `most`, and
        /// the store's refusal otherwise.
        fn get(
            &self,
            key: &str,
            most: u64,
        ) -> impl Future<Output = Result<Option<Vec<u8>>, ObjectsError>> + Send => get_boxed;

        /// Whether the store holds an object at `key`, read without reading
        /// what it holds.
        ///
        /// # Errors
        ///
        /// The store's refusal.
        fn exists(&self, key: &str) -> impl Future<Output = Result<bool, ObjectsError>> + Send => exists_boxed;

        /// Puts `contents` at `key`, whole, in place of whatever object was
        /// there.
        ///
        /// # Errors
        ///
        /// The store's refusal, which leaves any object there as it was.
        fn put(
            &self,
            key: &str,
            contents: Vec<u8>,
        ) -> impl Future<Output = Result<(), ObjectsError>> + Send => put_boxed;

        /// Puts `contents` at `key`, whole, only where the store holds no
        /// object at it, and answers whether it did. The store decides in
        /// one step, so of two writers that ask at once one is answered
        /// `true`, and an object already there is left as it is.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Unsupported`] where the store has no write that
        /// is refused by an object already there: a look and then a put is
        /// two steps, and is not done in its place. The store's refusal
        /// otherwise, after which the caller does not know whether the
        /// object was put.
        fn put_absent(
            &self,
            key: &str,
            contents: Vec<u8>,
        ) -> impl Future<Output = Result<bool, ObjectsError>> + Send => put_absent_boxed {
            let _ = (key, contents);
            ready(Err(ObjectsError::unsupported(NO_PUT_ABSENT)))
        }

        /// When the object at `key` was last put, as the store tells it;
        /// nothing where the store holds no object at it.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Unsupported`] where the store tells no time,
        /// and the store's refusal otherwise.
        fn modified(
            &self,
            key: &str,
        ) -> impl Future<Output = Result<Option<SystemTime>, ObjectsError>> + Send => modified_boxed {
            let _ = key;
            ready(Err(ObjectsError::unsupported(NO_MODIFIED)))
        }

        /// Takes the object at `key` away, where there is one.
        ///
        /// # Errors
        ///
        /// The store's refusal.
        fn delete(&self, key: &str) -> impl Future<Output = Result<(), ObjectsError>> + Send => delete_boxed;
    }
    /// [`Objects`] as a trait object: every `Objects` is one.
    pub trait DynObjects;
}

/// What a store that has no conditional put says.
const NO_PUT_ABSENT: &str = "the store has no put that an object already there refuses";

/// What a store that tells no time says.
const NO_MODIFIED: &str = "the store does not tell when an object was put";

/// Why a store of objects did not do what it was asked: an object larger
/// than the read takes, what the store cannot do in one step, or the
/// store's refusal, in its own words.
///
/// It names no key, which may say whose a file is, and quotes the store's
/// words as a [`Quoted`], so a credential that reached them is taken out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectsError {
    reason: FilesErrorKind,
    detail: Quoted,
}

impl ObjectsError {
    /// The store refused for `reason`, saying `detail`, which may be empty.
    #[must_use]
    pub fn new(reason: FilesErrorKind, detail: impl fmt::Display) -> Self {
        Self {
            reason,
            detail: Quoted::new(detail),
        }
    }

    /// The store refused, or could not be reached, saying `detail`.
    #[must_use]
    pub fn refused(detail: impl fmt::Display) -> Self {
        Self::new(FilesErrorKind::Refused, detail)
    }

    /// The store cannot do what was asked in one step, as `detail` says.
    #[must_use]
    pub fn unsupported(detail: impl fmt::Display) -> Self {
        Self::new(FilesErrorKind::Unsupported, detail)
    }

    /// The object holds more than `most` bytes.
    #[must_use]
    pub fn too_large(most: u64) -> Self {
        let unit = if most == 1 { "byte" } else { "bytes" };
        Self::new(
            FilesErrorKind::TooLarge,
            format_args!("the read takes at most {most} {unit}"),
        )
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> FilesErrorKind {
        self.reason
    }

    /// The error's kind, in `snake_case`: the name of its reason.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// What the store said, without any credential it quoted; empty where
    /// it said nothing.
    #[must_use]
    pub fn detail(&self) -> &str {
        self.detail.as_str()
    }

    /// The same refusal, of the file at `path`.
    pub(crate) fn at(&self, path: &Below) -> FilesError {
        FilesError::new(self.reason, path, self.detail())
    }
}

impl fmt::Display for ObjectsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.reason.said())?;
        if !self.detail().is_empty() {
            write!(f, ": {}", self.detail)?;
        }
        Ok(())
    }
}

impl std::error::Error for ObjectsError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_names_its_reason_and_the_store_s_words_at_a_path() {
        let refused = ObjectsError::refused("S3 answered 403, AccessDenied");
        assert_eq!(refused.reason(), FilesErrorKind::Refused);
        assert_eq!(refused.kind(), "refused");
        assert_eq!(
            refused.to_string(),
            "the platform refused: S3 answered 403, AccessDenied"
        );
        let path = Below::new("state/kept.json").unwrap();
        let at = refused.at(&path);
        assert_eq!((at.kind(), at.path()), ("refused", "state/kept.json"));
        assert_eq!(at.detail(), "S3 answered 403, AccessDenied");
        let large = ObjectsError::too_large(4);
        assert_eq!(large.kind(), "too_large");
        assert_eq!(large.detail(), "the read takes at most 4 bytes");
        assert_eq!(
            ObjectsError::too_large(1).detail(),
            "the read takes at most 1 byte"
        );
        let unsupported = ObjectsError::unsupported("no conditional put");
        assert_eq!(unsupported.reason(), FilesErrorKind::Unsupported);
        assert_eq!(
            unsupported.to_string(),
            "it cannot be done here in one step: no conditional put"
        );
        let bare = ObjectsError::new(FilesErrorKind::Escaped, "");
        assert_eq!(
            bare.to_string(),
            "a link or something other than a plain file stands on the way"
        );
    }

    #[test]
    fn a_credential_the_store_quoted_is_taken_out() {
        let login = "hunter2-correct-horse-battery";
        let error =
            ObjectsError::refused(format_args!("https://ada:{login}@files.example refused"));
        let said = format!("{error} {error:?}");
        assert!(!said.contains(login), "{said}");
    }
}
