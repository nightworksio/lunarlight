//! Which certificates a client accepts, as `lunarlight-native` makes them.

use lunarlight_egress::{Pin, Policy};
use lunarlight_native::Accepting;
use rustls::ClientConfig;

use crate::error::BuildError;

/// The pin of the certificate whose DER encoding is `der`.
#[must_use]
pub fn pin(der: &[u8]) -> Pin {
    Pin::new(lunarlight_native::pin(der))
}

/// TLS that accepts what `policy` does: the pinned certificates alone where
/// it pins any, and otherwise what the Mozilla roots or its own signed. It
/// shows the policy's identity to a service that asks who connects.
pub(crate) fn accepting(policy: &Policy) -> Result<ClientConfig, BuildError> {
    Ok(lunarlight_native::client(&Accepting::of(policy))?)
}

#[cfg(test)]
mod tests;
