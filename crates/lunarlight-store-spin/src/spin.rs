//! The calls to the host. This file compiles only for a component.

use std::fmt;

use lunarlight_store::{Current, StoreError};

use crate::bucket::Bucket;

/// The host's key-value interfaces, as `wit/` describes them.
mod host {
    wit_bindgen::generate!({ world: "bucket", path: "wit", generate_all });
}

use host::wasi::keyvalue::atomics::{self, Cas, CasError};
use host::wasi::keyvalue::store;

/// A key-value store that the component is given.
pub struct Spin(store::Bucket);

impl Spin {
    /// Opens the store that the component has as `label`. Spin's own is `default`.
    ///
    /// # Errors
    ///
    /// When the host has no such store, or the component's manifest does not name
    /// it under `key_value_stores`.
    pub fn open(label: &str) -> Result<Self, StoreError> {
        store::open(label).map(Self).map_err(failed)
    }
}

/// Of Spin's built-in store, by the source of Spin 4.4.0, as Spin promises
/// nothing of it in its documentation: a write is run on the one connection
/// the host has to its SQLite before it is answered, a read is read from there,
/// and nothing between the two keeps a value. The first write of a key in a
/// store Spin has over another service is refused, as the crate says, so there
/// is nothing in one to read late.
impl Current for Spin {}

impl Bucket for Spin {
    type Held = Cas;

    fn get(&self, name: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.0.get(name).map_err(failed)
    }

    fn set(&self, name: &str, value: &[u8]) -> Result<(), StoreError> {
        self.0.set(name, value).map_err(failed)
    }

    fn delete(&self, name: &str) -> Result<(), StoreError> {
        self.0.delete(name).map_err(failed)
    }

    /// The host holds the write to what `current` answered, so the row is read
    /// through the hold and not beside it.
    fn hold(&self, name: &str) -> Result<(Option<Vec<u8>>, Cas), StoreError> {
        let held = Cas::new(&self.0, name).map_err(failed)?;
        let there = held.current().map_err(failed)?;
        Ok((there, held))
    }

    fn swap(&self, held: Cas, value: Vec<u8>) -> Result<bool, StoreError> {
        match atomics::swap(held, &value) {
            Ok(()) => Ok(true),
            Err(CasError::CasFailed(_)) => Ok(false),
            Err(CasError::StoreError(error)) => Err(failed(error)),
        }
    }

    fn begin(&self, name: &str) -> Result<(), StoreError> {
        atomics::increment(&self.0, name, 0)
            .map(drop)
            .map_err(failed)
    }

    /// Spin answers every name at once. A host that answers them in parts is asked
    /// for each part.
    fn names(&self) -> Result<Vec<String>, StoreError> {
        let mut names = Vec::new();
        let mut cursor = None;
        loop {
            let part = self.0.list_keys(cursor.as_deref()).map_err(failed)?;
            names.extend(part.keys);
            cursor = part.cursor;
            if cursor.is_none() {
                return Ok(names);
            }
        }
    }
}

/// Which side failed. What the host says in its own words is what its store said,
/// and a store that is asked again may answer.
fn failed(error: store::Error) -> StoreError {
    match error {
        store::Error::NoSuchStore => StoreError::refused("the host has no such store"),
        store::Error::AccessDenied => StoreError::refused("the component is not given this store"),
        store::Error::Other(reason) => StoreError::unavailable(reason),
    }
}

/// The store is the application's, so nothing of it is shown.
impl fmt::Debug for Spin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Spin").finish_non_exhaustive()
    }
}
