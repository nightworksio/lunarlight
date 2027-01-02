//! `secret`, over the component.

use lunarlight_bridge::secret as bridge;

use super::{Handle, Instant, handed};
use crate::caller::nightworksio::lunarlight::secret::NotAHost;

/// A secret in the component, and the same one here for what no type of the
/// world says.
pub struct Secret {
    pub(super) handle: &'static Handle,
    pub(super) here: bridge::Secret,
}

impl Secret {
    pub fn new(value: &[u8], name: Option<&str>) -> Self {
        Self {
            // A test's handles live as long as it does.
            handle: Box::leak(Box::new(Handle::new(value, name))),
            here: bridge::Secret::new(value, name),
        }
    }

    /// A secret the component made, and the same one here.
    pub fn made(handle: Handle) -> Self {
        let here = bridge::Secret::new(&handle.expose(), handle.name().as_deref());
        Self {
            // A test's handles live as long as it does.
            handle: Box::leak(Box::new(handle)),
            here,
        }
    }

    /// Its value, as the component exposes it.
    pub fn expose(&self) -> Vec<u8> {
        self.handle.expose()
    }

    pub fn bound_to_listed(self, hosts: &str, plain: bool) -> Result<Self, NotAHost> {
        let given: Vec<String> = serde_json::from_str(hosts).unwrap();
        Ok(Self {
            handle: Box::leak(Box::new(self.handle.bound_to(&given, plain)?)),
            here: self.here.bound_to_listed(hosts, plain).unwrap(),
        })
    }

    pub fn with_expires(self, expires: Instant) -> Self {
        Self {
            handle: Box::leak(Box::new(self.handle.with_expires(handed(expires)).unwrap())),
            here: self.here.with_expires(expires),
        }
    }
}

/// The secrets of `secrets` that are here.
pub(super) fn here<'a>(secrets: &[&'a Secret]) -> Vec<&'a bridge::Secret> {
    secrets.iter().map(|secret| &secret.here).collect()
}

/// What the component answered of a credential it made: the JSON a runner
/// reads, which names each secret by its place, and the secrets.
pub struct Answer {
    json: String,
    secrets: Vec<Secret>,
}

impl Answer {
    pub fn of(json: &serde_json::Value, secrets: Vec<Secret>) -> Self {
        Self {
            json: json.to_string(),
            secrets,
        }
    }

    pub fn json(&self) -> &str {
        &self.json
    }

    pub fn secrets(&self) -> &[Secret] {
        &self.secrets
    }
}
