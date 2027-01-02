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

    /// Writes `value` to the row `name`, whatever is there.
    ///
    /// # Errors
    ///
    /// When the store could not be reached or does not hold such a value.
    fn set(&self, name: &str, value: &[u8]) -> Result<(), StoreError>;

    /// Deletes the row `name`, whatever is there.
    ///
    /// # Errors
    ///
    /// When the store could not be reached.
    fn delete(&self, name: &str) -> Result<(), StoreError>;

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
    /// Only a row that was there when it was held is held to what was read. Spin's
    /// built-in store writes one that was not whatever is there by then.
    ///
    /// # Errors
    ///
    /// When the store could not be reached or does not hold such a value.
    fn swap(&self, held: Self::Held, value: Vec<u8>) -> Result<bool, StoreError>;

    /// Makes the row `name` where there is none, holding the host's count of
    /// nothing, and leaves a count that is there as it is: the host's `increment`,
    /// by zero. It is the one call of the host that makes a row only where there is
    /// none.
    ///
    /// Spin's built-in store keeps a count as eight bytes, and fails a count where
    /// the row holds anything of another length. So this is asked only of a name
    /// that holds eight bytes whenever it holds anything.
    ///
    /// # Errors
    ///
    /// When the store could not be reached, or the row holds what the host does not
    /// read as a count.
    fn begin(&self, name: &str) -> Result<(), StoreError>;

    /// The name of every row.
    ///
    /// # Errors
    ///
    /// When the store could not be reached.
    fn names(&self) -> Result<Vec<String>, StoreError>;
}
