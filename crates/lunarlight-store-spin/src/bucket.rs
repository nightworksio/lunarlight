//! What is asked of a key-value store of a component's host.

use lunarlight_store::StoreError;

/// The rows of one store, as a component's host keeps them. A port of its own, so
/// that all but the calls to the host runs, and is tested, anywhere.
pub trait Bucket: Sync {
    /// A row as it was read, for the one write that replaces what was read.
    type Held;

    /// What the row `name` holds, if there is one.
    ///
    /// # Errors
    ///
    /// When the store could not be reached.
    fn get(&self, name: &str) -> Result<Option<Vec<u8>>, StoreError>;

    /// What the row `name` holds, if there is one, and the hold on it that
    /// [`swap`](Bucket::swap) writes with.
    ///
    /// # Errors
    ///
    /// When the store could not be reached.
    fn hold(&self, name: &str) -> Result<(Option<Vec<u8>>, Self::Held), StoreError>;

    /// Writes `value` to the row that is `held`, and answers whether it did: not
    /// where the row holds something else than it did when it was held.
    ///
    /// # Errors
    ///
    /// When the store could not be reached or does not hold such a value.
    fn swap(&self, held: Self::Held, value: Vec<u8>) -> Result<bool, StoreError>;

    /// The name of every row.
    ///
    /// # Errors
    ///
    /// When the store could not be reached.
    fn names(&self) -> Result<Vec<String>, StoreError>;
}
