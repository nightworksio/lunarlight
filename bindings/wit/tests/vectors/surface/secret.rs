//! `secret`, over the component.

use lunarlight_bridge::secret as bridge;

use super::Handle;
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

    pub fn bound_to_listed(self, hosts: &str, plain: bool) -> Result<Self, NotAHost> {
        let given: Vec<String> = serde_json::from_str(hosts).unwrap();
        Ok(Self {
            handle: Box::leak(Box::new(self.handle.bound_to(&given, plain)?)),
            here: self.here.bound_to_listed(hosts, plain).unwrap(),
        })
    }

    pub fn with_expires(self, expires: f64) -> Self {
        Self {
            handle: Box::leak(Box::new(self.handle.with_expires(expires))),
            here: self.here.with_expires(expires),
        }
    }
}

/// The secrets of `secrets` that are here.
pub(super) fn here<'a>(secrets: &[&'a Secret]) -> Vec<&'a bridge::Secret> {
    secrets.iter().map(|secret| &secret.here).collect()
}
