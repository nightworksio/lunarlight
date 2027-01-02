//! `Lunarlight\OpenId\…`: the component, over its crate.
//!
//! A token, and the nonce, the access token and the code issued with it,
//! are each held as `secret`'s secret, which nothing prints, and handed to
//! the crate as one: no credential is written into JSON or copied into a
//! text of its own on the way.
//!
//! `Rules`, `Screened` and `IdToken` are its classes. `Rules` holds a token
//! to the rules a caller states and checks it with the issuer's keys as it
//! publishes them into an `IdToken`, or screens it with no key into a
//! `Screened`. An `IdToken` names its id and until when it holds, which a
//! store that takes each token once remembers it by. A refusal is a
//! `Refused`, of the same reason in every language, with its `Timing`
//! where a time is not accepted.
//!
//! The crate is handed the pure implementation of the ports of `crypto`,
//! which answers at once, so each of its futures is ready once polled.

mod enums;
mod refused;
pub(crate) mod refusing;
mod rules;
mod token;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;

use crate::failure;
use crate::identity::Classes;

pub(crate) use enums::{Reason, Timing};
pub(crate) use refused::Refused;
pub(crate) use rules::{Rules, Screened};
pub(crate) use token::IdToken;

/// What every signature is checked with: the pure implementation of the
/// ports, taking an RSA key from the size every implementation of the
/// engine takes one. `webhook` checks with it too.
pub(crate) fn verifier() -> RustCrypto<()> {
    RustCrypto::verifying().taking_rsa_from(lunarlight_openid::FEWEST_RSA_BITS)
}

/// The moment the caller's clock, or PHP's, told just before the call, as
/// the crate reads the time. A PHP value is not `Sync`, so the crate cannot
/// hold the caller's clock, and it is asked once, before the crate is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct At(pub(crate) Timestamp);

impl lunarlight_clock::Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// What `future`, one of the crate's, answers when it is polled once, its
/// refusal thrown as `refused` makes it. The crate is handed ports that
/// answer at once, so a future that waits would wait for ever: it is an
/// `Error` no call makes.
///
/// # Errors
///
/// What `refused` makes of the refusal, and that `Error`.
pub(crate) fn at_once<T, E>(
    future: impl Future<Output = Result<T, E>>,
    refused: impl FnOnce(E) -> PhpException,
) -> Result<T, PhpException> {
    let mut answered = None;
    if let std::task::Poll::Ready(answer) = lunarlight_port::poll_once(future) {
        answered = Some(answer.map_err(refused));
    }
    answered
        .ok_or((
            "the engine waited for an answer",
            "its ports answer at once",
        ))
        .map_err(failure::unmet)?
}

/// What a dump shows in place of a credential: the redaction a secret with
/// no name shows.
const REDACTED: &str = lunarlight_secret::REDACTED;

/// What a dump shows of a class that holds credentials: each of `shown`,
/// none of which is one, and in place of each of `held` its redaction.
/// `webhook`'s classes are dumped by it too.
///
/// # Errors
///
/// Memory for the array.
pub(crate) fn dumped(
    shown: &[(&str, Option<&str>)],
    held: &[&str],
) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut dump = ZendHashTable::new();
    for (name, value) in shown {
        dump.insert(*name, *value)?;
    }
    for name in held {
        dump.insert(*name, REDACTED)?;
    }
    Ok(dump)
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<Refused>()
        .identity_class::<Rules>()
        .identity_class::<Screened>()
        .identity_class::<IdToken>()
}

/// What the component registers when PHP starts the extension: the enums
/// whose cases have methods.
///
/// # Errors
///
/// Where PHP refuses one, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    refusing::register::<Reason>()
}

/// The `Refused` the crate refused with, of its reason, with what it is
/// about and which time is not accepted, in the engine's words.
///
/// A refusal of a reason or a time PHP has no case for is an `Error` that
/// names its kind. The extension's cases are declared from the crate's own,
/// so no build of its own crate makes one.
fn refusal(refused: lunarlight_openid::TokenError) -> PhpException {
    use lunarlight_openid::TokenError as Engine;

    let kind = refused.kind();
    let what = match &refused {
        Engine::Malformed { what } | Engine::WrongClaim { what } => Some(what.clone()),
        _ => None,
    };
    let timing = match &refused {
        Engine::OutsideTolerance { timing } => Timing::try_from(timing.name()).map(Some),
        _ => Ok(None),
    };
    let reason = Reason::try_from(refused.kind()).ok();
    let case = reason.zip(timing.ok());
    case.map(|(reason, timing)| refusing::thrown::<Refused>(reason, what, timing, refused))
        .ok_or(kind)
        .unwrap_or_else(failure::uncased)
}
