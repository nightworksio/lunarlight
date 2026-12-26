//! Objects written in parts, for one too large to be held whole.

use std::fmt;
use std::time::SystemTime;

use crate::ObjectsError;

lunarlight_port::port! {
    /// What a store of [`Objects`](crate::Objects) that takes an object in
    /// parts does: S3's multipart upload, and R2's.
    ///
    /// The parts stand nowhere a reader looks until they are joined, and the
    /// object is then there whole, in place of whatever was. An upload that is
    /// neither joined nor let go of is kept, and paid for, until it is swept.
    ///
    /// Every part but the last is [`part_bytes`](Self::part_bytes) long, as
    /// R2 asks and S3 allows, and they are numbered from one.
    pub trait PartedObjects: Sync {
        /// How many bytes every part but the last is.
        fn part_bytes(&self) -> usize => part_bytes_erased;

        /// Begins an upload to `key`, and answers what the store calls it.
        ///
        /// # Errors
        ///
        /// The store's refusal.
        fn begin(&self, key: &str) -> impl Future<Output = Result<String, ObjectsError>> + Send => begin_boxed;

        /// Puts `contents` as the part `number` of `upload` to `key`, and
        /// answers the tag the store gave it.
        ///
        /// # Errors
        ///
        /// The store's refusal, as of an upload it does not know.
        fn put_part(
            &self,
            key: &str,
            upload: &str,
            number: u16,
            contents: Vec<u8>,
        ) -> impl Future<Output = Result<String, ObjectsError>> + Send => put_part_boxed;

        /// Joins the parts of `upload` to `key`, whose `tags` are in the order
        /// of their numbers, into the object at `key`.
        ///
        /// # Errors
        ///
        /// The store's refusal, after which the object that was there is there
        /// still. Of an answer that never came, the caller does not know.
        fn join(
            &self,
            key: &str,
            upload: &str,
            tags: &[String],
        ) -> impl Future<Output = Result<(), ObjectsError>> + Send => join_boxed;

        /// Lets go of `upload` to `key`, and of every part of it.
        ///
        /// # Errors
        ///
        /// The store's refusal.
        fn let_go(
            &self,
            key: &str,
            upload: &str,
        ) -> impl Future<Output = Result<(), ObjectsError>> + Send => let_go_boxed;

        /// The uploads to a key that begins with `prefix` that were neither
        /// joined nor let go of, those after `after` where one is given, in the
        /// store's order and as many as it names in one answer: none once there
        /// are no more. An empty `prefix` is every upload of the store,
        /// whichever program began it.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Unsupported`](crate::FilesErrorKind::Unsupported)
        /// where the store names none, and its refusal otherwise.
        fn unfinished(
            &self,
            prefix: &str,
            after: Option<Unfinished>,
        ) -> impl Future<Output = Result<Vec<Unfinished>, ObjectsError>> + Send => unfinished_boxed;
    }
    /// [`PartedObjects`] as a trait object: every `PartedObjects` is one.
    pub trait DynPartedObjects;
}

/// An upload in parts that was neither joined nor let go of.
#[derive(Clone, PartialEq, Eq)]
pub struct Unfinished {
    /// The key it is to.
    pub key: String,
    /// What the store calls it.
    pub upload: String,
    /// When it was begun.
    pub begun: SystemTime,
}

/// When it was begun alone: a key may say whose a file is.
impl fmt::Debug for Unfinished {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unfinished")
            .field("begun", &self.begun)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upload_left_unfinished_shows_no_key() {
        let unfinished = Unfinished {
            key: "ada/letter".to_owned(),
            upload: "u1".to_owned(),
            begun: SystemTime::UNIX_EPOCH,
        };
        let begun = SystemTime::UNIX_EPOCH;
        assert_eq!(
            format!("{unfinished:?}"),
            format!("Unfinished {{ begun: {begun:?}, .. }}")
        );
    }
}
