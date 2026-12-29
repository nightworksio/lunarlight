//! `Lunarlight\OAuth\…`: OAuth 2.0 as values, over the crate. A client's
//! token requests, written as `http`'s requests and their answers read; a
//! browser's authorization with its state and PKCE; a device's codes and
//! its polling; a revocation; an issuer's metadata; and an API's side: its
//! own metadata, the challenge it answers with, and the access tokens it
//! takes, checked against their issuer's keys or asked of its issuer.
//! Under `Vendors\`, what the services that write OAuth their own way need.
//!
//! Nothing here opens a connection: the caller's client sends each request.
//! A provider's keys, an issuer's metadata kept and an introspection are
//! fetched inside the engine, so their checks are handed the caller's
//! client as a callable (`sending`).
//!
//! Every token, code, secret and assertion is a `Secret`, and leaves
//! through a method alone: no printing of PHP's shows any of them.

mod access;
mod assertion;
mod authorization;
mod client;
mod device;
mod discovery;
mod error;
mod forge;
mod grant;
mod introspection;
mod kept_metadata;
mod keys;
mod posting;
mod refused;
mod resource;
mod revocation;
mod sending;
mod token;
mod vendors;

use std::time::Duration;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::prelude::*;

use crate::identity::Classes;
use crate::number::{count, whole};

pub(crate) use access::{AccessToken, AccessTokens, TokenForm};
pub(crate) use assertion::Assertion;
pub(crate) use authorization::{Authorization, State, Verifier};
pub(crate) use client::Client;
pub(crate) use device::{Device, DeviceAuthorization, Polling};
pub(crate) use discovery::Metadata;
pub(crate) use error::{OAuthError, Reason};
pub(crate) use forge::{Forge, Instance, TokenInfo};
pub(crate) use grant::{Encoding, Exchange, Grant, Preview, TokenType};
pub(crate) use introspection::Introspector;
pub(crate) use kept_metadata::ProviderMetadata;
pub(crate) use keys::ProviderKeys;
pub(crate) use refused::{Refused, RefusedKind};
pub(crate) use resource::{BearerChallenge, BearerFault, ProtectedResource};
pub(crate) use revocation::Revocation;
pub(crate) use token::{Held, Token};
pub(crate) use vendors::{Auth0, Google, Keycloak, Microsoft, Okta, Tenant, TenantKind};

/// The classes and enums of the component. `WellKnown`, whose cases have
/// methods, and `Cloud`, whose case `Public` is a word of PHP's, are
/// registered when PHP starts the extension (`startup`).
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Reason>()
        .enumeration::<RefusedKind>()
        .enumeration::<BearerFault>()
        .enumeration::<Encoding>()
        .enumeration::<TenantKind>()
        .enumeration::<Forge>()
        .identity_class::<OAuthError>()
        .identity_class::<Refused>()
        .identity_class::<Client>()
        .identity_class::<TokenType>()
        .identity_class::<Exchange>()
        .identity_class::<Grant>()
        .identity_class::<Preview>()
        .identity_class::<Token>()
        .identity_class::<Held>()
        .identity_class::<Assertion>()
        .identity_class::<Verifier>()
        .identity_class::<State>()
        .identity_class::<Authorization>()
        .identity_class::<DeviceAuthorization>()
        .identity_class::<Device>()
        .identity_class::<Polling>()
        .identity_class::<Revocation>()
        .identity_class::<Metadata>()
        .identity_class::<ProviderKeys>()
        .identity_class::<ProviderMetadata>()
        .identity_class::<TokenForm>()
        .identity_class::<AccessTokens>()
        .identity_class::<AccessToken>()
        .identity_class::<Introspector>()
        .identity_class::<ProtectedResource>()
        .identity_class::<BearerChallenge>()
        .identity_class::<Tenant>()
        .identity_class::<Microsoft>()
        .identity_class::<Google>()
        .identity_class::<Keycloak>()
        .identity_class::<Auth0>()
        .identity_class::<Okta>()
        .identity_class::<Instance>()
        .identity_class::<TokenInfo>()
}

/// Registers the enums `register` leaves to PHP's start.
///
/// # Errors
///
/// Where PHP refuses an enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    discovery::startup()?;
    vendors::startup()
}

/// `given` seconds PHP set, as the time it is: a lifetime, a margin or a
/// wait an engine is told.
///
/// # Errors
///
/// A `ValueError` where it is below zero.
fn seconds(given: i64) -> Result<Duration, PhpException> {
    count(given, "a number of seconds").map(Duration::from_secs)
}

/// `time` in whole seconds, as PHP is told a lifetime or a wait in a
/// setting: what is below a second is left out, as each language leaves
/// it out.
fn whole_seconds(time: Duration) -> i64 {
    whole(time.as_secs())
}

/// `given`, a count PHP set of `what`, as the count it is.
///
/// # Errors
///
/// A `ValueError` that names `what` where it is below zero.
fn number_of(given: i64, what: &str) -> Result<usize, PhpException> {
    count(given, what)
}
