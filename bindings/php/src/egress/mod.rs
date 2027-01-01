//! `Lunarlight\Egress\…`: the policy every connection is held to, over the
//! crate: where a connection may lead, how long it may take, the proxy it
//! goes through and what its TLS trusts; and a dial judged by it, for the
//! application's own client to make.
//!
//! A proxy's URL may carry a password and an identity's key is a secret,
//! so each is held as the crate holds it, and a dump shows neither. A
//! refusal of a list or of a proxy says what is wrong and where, never
//! what the list or the URL says.

mod dialing;
mod errors;
mod inward;
mod policy;
#[cfg(feature = "egress-tokio")]
mod websocket;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use errors::{NotAHost, NotAPinList, NotAProxy, Outward, ProxyFault};
pub(crate) use inward::{Inward, InwardKind};
pub(crate) use policy::{Policy, ProxyAt};
#[cfg(feature = "egress-tokio")]
pub(crate) use websocket::{BuildError, BuildKind, WebSocket};

use crate::cases;
use crate::identity::Classes;

/// The classes of the component. Its enums are registered when PHP starts
/// the extension, as `startup` says.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    let module = module
        .identity_class::<NotAHost>()
        .identity_class::<NotAPinList>()
        .identity_class::<NotAProxy>()
        .identity_class::<Inward>()
        .identity_class::<ProxyAt>()
        .identity_class::<Policy>();
    #[cfg(feature = "egress-tokio")]
    let module = module
        .identity_class::<BuildError>()
        .identity_class::<WebSocket>();
    module
}

/// Registers the component's enums, whose cases are named as every
/// language names them.
///
/// # Errors
///
/// Where PHP refuses an enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::plain::<Outward>()?;
    cases::plain::<InwardKind>()?;
    #[cfg(feature = "egress-tokio")]
    cases::plain::<BuildKind>()?;
    cases::plain::<ProxyFault>()
}
