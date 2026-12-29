//! A store of whole objects by key, a bucket, and why it did not do what it
//! was asked.

use std::fmt;
use std::time::SystemTime;

use lunarlight_said::Message;

use crate::failed::{Detail, most_bytes};
use crate::{Below, FilesError, FilesErrorKind, Place};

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
        ) -> impl Future<Output = Result<bool, ObjectsError>> + Send => put_absent_boxed;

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
        ) -> impl Future<Output = Result<Option<SystemTime>, ObjectsError>> + Send => modified_boxed;

        /// Takes the object at `key` away, where there is one.
        ///
        /// # Errors
        ///
        /// The store's refusal.
        fn delete(&self, key: &str) -> impl Future<Output = Result<(), ObjectsError>> + Send => delete_boxed;

        /// The keys that begin with `prefix` and sort after `after`, in
        /// the order of their bytes, as many of them as the store names
        /// in one answer. An empty `after` is before every key.
        ///
        /// Where `deep` is `false`, a key that holds a `/` after the
        /// prefix is not named itself: what it begins with, up to and with
        /// that `/`, is named once among the answer's prefixes, as a
        /// directory is named for all that is below it.
        ///
        /// Where the store holds more than it named, the answer says
        /// after which key or prefix to ask on. A store may name a prefix
        /// again that it was asked to go on after, for the keys below it
        /// that sort after it, so `after` need be no key the store holds.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Unsupported`] where the store names no keys,
        /// and the store's refusal otherwise.
        fn list(
            &self,
            prefix: &str,
            after: &str,
            deep: bool,
        ) -> impl Future<Output = Result<Keys, ObjectsError>> + Send => list_boxed;

        /// What tells this store from every other its kind of
        /// implementation reaches: the bucket and where it is, as a URL of
        /// it says, or the name its host gave it. It is no secret.
        ///
        /// The cursor of a walk is bound to it, so one a walk of another
        /// bucket gave is refused here. Two stores that answer the same
        /// take each other's cursors.
        fn identity(&self) -> String => identity_erased;
    }
    /// [`Objects`] as a trait object: every `Objects` is one.
    pub trait DynObjects;
}

/// One answer of a store that names its keys: the keys, the prefixes that
/// stand for the keys below them, and where to ask on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keys {
    named: Vec<String>,
    prefixes: Vec<String>,
    more: Option<String>,
}

impl Keys {
    /// The answer that names `keys` and `prefixes`, each in the order of
    /// its bytes, and that is asked on after `more` where the store holds
    /// more: the last key or prefix it named.
    #[must_use]
    pub const fn new(keys: Vec<String>, prefixes: Vec<String>, more: Option<String>) -> Self {
        Self {
            named: keys,
            prefixes,
            more,
        }
    }

    /// The keys, in the order of their bytes.
    #[must_use]
    pub fn keys(&self) -> &[String] {
        &self.named
    }

    /// What the keys that were not named begin with, each ending in the
    /// `/` it was cut at, in the order of their bytes: none in an answer
    /// that names every key.
    #[must_use]
    pub fn prefixes(&self) -> &[String] {
        &self.prefixes
    }

    /// The key or the prefix to ask on after; nothing where the answer is
    /// the last.
    #[must_use]
    pub fn more(&self) -> Option<&str> {
        self.more.as_deref()
    }
}

/// Why a store of objects did not do what it was asked: an object larger
/// than the read takes, what the store cannot do in one step, a store that
/// could not be reached, or the store's refusal, in its own words.
///
/// It names no key, which may say whose a file is, and quotes the store's
/// words as a [`Quoted`](lunarlight_secret::withheld::Quoted), so a
/// credential that reached them is taken out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectsError {
    reason: FilesErrorKind,
    detail: Detail,
}

impl ObjectsError {
    /// The store refused for `reason`, saying `detail`, which may be empty.
    #[must_use]
    pub fn new(reason: FilesErrorKind, detail: impl fmt::Display) -> Self {
        Self {
            reason,
            detail: Detail::words(detail),
        }
    }

    /// The store refused, saying `detail`: asking again answers the same.
    #[must_use]
    pub fn refused(detail: impl fmt::Display) -> Self {
        Self::new(FilesErrorKind::Refused, detail)
    }

    /// The store could not be reached, or answered that it could not now,
    /// saying `detail`: asking again later may pass.
    #[must_use]
    pub fn unavailable(detail: impl fmt::Display) -> Self {
        Self::new(FilesErrorKind::Unavailable, detail)
    }

    /// The store cannot do what was asked in one step, as `detail` says.
    #[must_use]
    pub fn unsupported(detail: impl fmt::Display) -> Self {
        Self::new(FilesErrorKind::Unsupported, detail)
    }

    /// The object holds more than `most` bytes.
    #[must_use]
    pub fn too_large(most: u64) -> Self {
        Self {
            reason: FilesErrorKind::TooLarge,
            detail: most_bytes(most),
        }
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
        self.over(Place::Below(path))
    }

    /// The same refusal, of `place`: the root, or a directory below it.
    pub(crate) fn over(&self, place: Place<'_>) -> FilesError {
        FilesError::told(self.reason, place.as_str(), self.detail.clone())
    }
}

impl ObjectsError {
    fn message(&self) -> Message<'static> {
        self.detail.after(self.reason.message())
    }
}

lunarlight_said::says!(ObjectsError);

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
        let over = refused.over(Place::Root);
        assert_eq!((over.kind(), over.path()), ("refused", "."));
        assert_eq!(over.detail(), "S3 answered 403, AccessDenied");
        assert_eq!(refused.over(Place::Below(&path)), at);
        assert_eq!(
            lunarlight_said::Says::said(&refused).json(),
            r#"{"id":"files.with_words","arguments":{"refusal":{"id":"files.refused.refused","arguments":{}},"words":null}}"#
        );
        let large = ObjectsError::too_large(4);
        assert_eq!(large.at(&path), FilesError::too_large(&path, 4));
        assert_eq!(large.kind(), "too_large");
        assert_eq!(large.detail(), "the read takes at most 4 bytes");
        assert_eq!(
            ObjectsError::too_large(1).detail(),
            "the read takes at most 1 byte"
        );
        let unavailable = ObjectsError::unavailable("S3 answered 503, SlowDown");
        assert_eq!(unavailable.reason(), FilesErrorKind::Unavailable);
        assert_eq!(unavailable.kind(), "unavailable");
        assert_eq!(unavailable.detail(), "S3 answered 503, SlowDown");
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
    fn an_answer_names_its_keys_its_prefixes_and_where_to_ask_on() {
        let keys = Keys::new(
            vec!["a/b".to_owned()],
            vec!["a/c/".to_owned()],
            Some("a/c/".to_owned()),
        );
        assert_eq!(keys.keys(), ["a/b"]);
        assert_eq!(keys.prefixes(), ["a/c/"]);
        assert_eq!(keys.more(), Some("a/c/"));
        let last = Keys::default();
        assert_eq!(last, Keys::new(Vec::new(), Vec::new(), None));
        assert_eq!(last.more(), None);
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
