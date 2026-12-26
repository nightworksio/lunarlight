//! Objects read a range at a time, for one too large to be held whole.

use crate::{ObjectsError, Version};

lunarlight_port::port! {
    /// What a store of [`Objects`](crate::Objects) that answers part of one
    /// does: S3, and R2.
    ///
    /// A store that holds an object to a condition as it reads it, and so
    /// answers no byte of one that was put in its place, is one. A look at the
    /// object before each range is two steps, and is no such promise.
    pub trait RangedObjects: Sync {
        /// How many bytes of an object are asked for at once, at most: one at
        /// least.
        fn piece_bytes(&self) -> u64 => piece_bytes_erased;

        /// Which version the object at `key` is, read without reading what it
        /// holds; nothing where the store holds none.
        ///
        /// # Errors
        ///
        /// The store's refusal, as where it tells no version.
        fn stored(
            &self,
            key: &str,
        ) -> impl Future<Output = Result<Option<Version>, ObjectsError>> + Send => stored_boxed;

        /// The `length` bytes from the byte `first` of the object at `key`,
        /// where it is the one with the entity tag `tag`: every one of them and
        /// no other. They are in it, and `length` is not nothing.
        ///
        /// # Errors
        ///
        /// [`FilesErrorKind::Changed`](crate::FilesErrorKind::Changed) where
        /// another object, or none, is at the key, and the store's refusal
        /// otherwise.
        fn get_piece(
            &self,
            key: &str,
            tag: &str,
            first: u64,
            length: u64,
        ) -> impl Future<Output = Result<Vec<u8>, ObjectsError>> + Send => get_piece_boxed;
    }
    /// [`RangedObjects`] as a trait object: every `RangedObjects` is one.
    pub trait DynRangedObjects;
}
