//! Fastly's Config Store and Secret Store. This file compiles only for a
//! Compute service, and is proved by the example service, which
//! tests/viceroy.mjs serves in Viceroy.

use fastly::{ConfigStore, SecretStore};

use crate::settings::{Held, Stores, Unopened, text};

impl Held for ConfigStore {
    fn held(&self, name: &str) -> Result<Option<String>, String> {
        self.try_get(name).map_err(|error| error.to_string())
    }
}

impl Held for SecretStore {
    fn held(&self, name: &str) -> Result<Option<String>, String> {
        let Some(secret) = self.try_get(name).map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        let bytes = secret.try_plaintext().map_err(|error| error.to_string())?;
        text(&bytes).map(Some)
    }
}

impl Stores {
    /// The same, reading the Config Store the service is linked to as `name`:
    /// what is in it is in plain text to whoever manages the service.
    ///
    /// # Errors
    ///
    /// [`Unopened`] where the service is linked to none of the name.
    pub fn config(mut self, name: &str) -> Result<Self, Unopened> {
        let store = ConfigStore::try_open(name).map_err(|error| Unopened::new(name, error))?;
        self.config = Some(Box::new(store));
        Ok(self)
    }

    /// The same, reading the Secret Store the service is linked to as `name`.
    ///
    /// # Errors
    ///
    /// [`Unopened`] where the service is linked to none of the name.
    pub fn secrets(mut self, name: &str) -> Result<Self, Unopened> {
        let store = SecretStore::open(name).map_err(|error| Unopened::new(name, error))?;
        self.secrets = Some(Box::new(store));
        Ok(self)
    }
}
