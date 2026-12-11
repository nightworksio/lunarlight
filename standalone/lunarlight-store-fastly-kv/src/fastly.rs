//! The calls to Fastly. This file compiles only for a Compute service.

use fastly::kv_store::{InsertMode, KVStore, KVStoreError};
use lunarlight_store::StoreError;

use crate::items::{Item, Items, Write};

/// A KV store that is linked to the service.
pub struct Fastly {
    store: KVStore,
    name: String,
}

impl Fastly {
    /// Opens the store that the service has as `name`.
    ///
    /// # Errors
    ///
    /// When the service has no such store.
    pub fn open(name: &str) -> Result<Self, StoreError> {
        let named = |error: StoreError| {
            let reason = format!("the KV store {name}: {}", error.reason());
            error.with_reason(reason)
        };
        // The host answers a store the service does not have with an error
        // that quotes its name, and the library's type leaves room for none
        // as well: either is the one refusal.
        let store = match KVStore::open(name) {
            Ok(Some(store)) => store,
            Ok(None) | Err(KVStoreError::StoreNotFound(_)) => {
                return Err(named(StoreError::refused("the service has no such store")));
            }
            Err(error) => return Err(named(failed(error))),
        };
        Ok(Self {
            store,
            name: name.to_owned(),
        })
    }
}

impl Items for Fastly {
    fn name(&self) -> &str {
        &self.name
    }

    fn read(&self, name: &str) -> Result<Option<Item>, StoreError> {
        let mut found = match self.store.lookup(name) {
            Ok(found) => found,
            Err(KVStoreError::ItemNotFound) => return Ok(None),
            Err(error) => return Err(failed(error)),
        };
        let metadata = found.metadata().unwrap_or_default();
        Ok(Some(Item {
            metadata: String::from_utf8_lossy(&metadata).into_owned(),
            generation: found.current_generation(),
            value: found.take_body_bytes(),
        }))
    }

    fn write(&self, name: &str, write: Write) -> Result<bool, StoreError> {
        let mut insert = self.store.build_insert();
        // An item that is written with no metadata keeps none.
        if !write.metadata.is_empty() {
            insert = insert.metadata(&write.metadata);
        }
        insert = match write.replaces {
            Some(generation) => insert.if_generation_match(generation),
            None => insert.mode(InsertMode::Add),
        };
        if let Some(kept) = write.kept {
            insert = insert.time_to_live(kept);
        }
        match insert.execute(name, write.value) {
            Ok(()) => Ok(true),
            Err(KVStoreError::ItemPreconditionFailed | KVStoreError::ItemNotFound) => Ok(false),
            Err(error) => Err(failed(error)),
        }
    }

    fn names(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        let mut list = self.store.build_list();
        if !prefix.is_empty() {
            list = list.prefix(prefix);
        }
        let mut names = Vec::new();
        for page in list.iter() {
            names.extend(page.map_err(failed)?.into_keys());
        }
        Ok(names)
    }
}

/// Which side failed. The library's own account of it is fixed text, with no name and
/// no value in it.
fn failed(error: KVStoreError) -> StoreError {
    match error {
        KVStoreError::TooManyRequests => StoreError::unavailable(
            "Fastly allows one write per second to each key, so try again in a second",
        ),
        KVStoreError::Unexpected(_) => StoreError::unavailable(error),
        _ => StoreError::refused(error),
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::FailedKind;

    use super::*;

    #[test]
    fn a_write_too_many_may_be_tried_again() {
        let error = failed(KVStoreError::TooManyRequests);
        assert_eq!(error.failed(), FailedKind::Unavailable);
        assert!(error.reason().contains("try again in a second"), "{error}");
    }

    #[test]
    fn what_will_fail_again_is_refused() {
        for error in [KVStoreError::InvalidKey, KVStoreError::ItemPayloadTooLarge] {
            assert_eq!(failed(error).failed(), FailedKind::Refused);
        }
    }

    #[test]
    fn a_store_the_service_does_not_have_is_refused_by_its_name() {
        let error = Fastly::open("no-such-store").err().unwrap();
        assert_eq!(error.failed(), FailedKind::Refused);
        assert_eq!(
            error.reason(),
            "the KV store no-such-store: the service has no such store"
        );
    }
}
