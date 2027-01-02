//! What is asked of a store of Fastly's.

use std::time::Duration;

use lunarlight_store::StoreError;

/// An item as it was read.
pub struct Item {
    /// Its value.
    pub value: Vec<u8>,
    /// The text kept beside the value.
    pub metadata: String,
    /// What changes with every write of the item.
    pub generation: u64,
}

/// An item to write.
#[non_exhaustive]
pub struct Write {
    /// Its value.
    pub value: Vec<u8>,
    /// The text to keep beside the value.
    pub metadata: String,
    /// How long it is kept. For ever where this is `None`.
    pub kept: Option<Duration>,
    /// The generation of the item it replaces. `None` makes an item where there is
    /// none.
    pub replaces: Option<u64>,
}

/// The items of one store, as Fastly keeps them. A port of its own, so that all but
/// the calls to Fastly runs, and is tested, anywhere.
pub trait Items: Sync {
    /// The store's name, which every error of it says.
    fn name(&self) -> &str;

    /// The item `name`, if there is one.
    ///
    /// # Errors
    ///
    /// When the store could not be reached.
    fn read(&self, name: &str) -> Result<Option<Item>, StoreError>;

    /// Writes the item `name`, and answers whether it did: not where the item is
    /// another than `write` replaces.
    ///
    /// # Errors
    ///
    /// When the store could not be reached, allows no write yet, or does not hold such
    /// an item.
    fn write(&self, name: &str, write: Write) -> Result<bool, StoreError>;

    /// The names that start with `prefix`.
    ///
    /// # Errors
    ///
    /// When the store could not be reached.
    fn names(&self, prefix: &str) -> Result<Vec<String>, StoreError>;
}
