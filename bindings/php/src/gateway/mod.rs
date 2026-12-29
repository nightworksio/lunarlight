//! `Lunarlight\Gateway\…`: Discord's Gateway, under `Discord\`, and Slack's
//! Socket Mode, under `Slack\`, as sessions that do no I/O, over the crate.
//!
//! A session is told the time with each call, as a date, and each frame
//! its connection received, and answers the effects the caller carries
//! out, in their order: the WebSocket, the timer and Slack's request for a
//! connection are the caller's. A wait before connecting again is spread
//! by draws from the randomizer the session was made with, or PHP's own,
//! as `crypto` draws. The drivers that carry a session over a WebSocket
//! themselves are Rust's alone.
//!
//! Every token is a `Secret`, every frame that carries one a `SecretText`,
//! and a dispatch's data and an envelope's payload are methods: no printing
//! of PHP's shows any of them.

mod discord;
mod discord_effect;
mod error;
mod lost;
mod slack;
mod slack_effect;

use std::time::Duration;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_gateway::Error;

use crate::crypto::drawing_or;
use crate::failure;
use crate::http::HostNameError;
use crate::http::refusal::Refusal as _;
use crate::identity::Classes;
use crate::number::{count, ms};

pub(crate) use discord::{
    Identify, Resumable, Session as DiscordSession, Settings as DiscordSettings,
};
pub(crate) use discord_effect::{DiscordAct, DiscordEffect, Dispatch};
pub(crate) use error::{GatewayError, Reason};
pub(crate) use lost::{Limits, Lost, LostKind};
pub(crate) use slack::{Session as SlackSession, Settings as SlackSettings};
pub(crate) use slack_effect::{Envelope, SlackAct, SlackEffect};

/// The classes and enums of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Reason>()
        .enumeration::<LostKind>()
        .enumeration::<DiscordAct>()
        .enumeration::<SlackAct>()
        .identity_class::<GatewayError>()
        .identity_class::<Limits>()
        .identity_class::<Lost>()
        .identity_class::<Identify>()
        .identity_class::<DiscordSettings>()
        .identity_class::<Resumable>()
        .identity_class::<Dispatch>()
        .identity_class::<DiscordEffect>()
        .identity_class::<DiscordSession>()
        .identity_class::<SlackSettings>()
        .identity_class::<Envelope>()
        .identity_class::<SlackEffect>()
        .identity_class::<SlackSession>()
}

/// What `work` answers of a session, as it draws from `random`, the
/// randomizer the session was made with: its refusal thrown as a
/// `GatewayError`, with what the randomizer threw before it.
///
/// # Errors
///
/// What `work` refuses.
fn drawing<T>(
    random: Option<&Zval>,
    work: impl FnOnce() -> Result<T, Error>,
) -> Result<T, PhpException> {
    drawing_or(random, |_| work(), GatewayError::thrown)
}

/// `random`, the randomizer a session is made with, kept for every call
/// after: `null` or left out is PHP's own `random_bytes()`.
///
/// # Errors
///
/// A `TypeError` where it is no `Random\Randomizer`, refused as the session
/// is made rather than when it first draws.
fn randomizer(random: Option<&Zval>) -> Result<Option<Zval>, PhpException> {
    let random = random.filter(|random| !random.is_null());
    if let Some(random) = random {
        failure::randomizer(random)?;
    }
    Ok(random.map(Zval::shallow_clone))
}

/// `given` milliseconds, a wait PHP set.
///
/// # Errors
///
/// A `ValueError` that names `what` where it is below 0.
fn millis(given: i64, what: &str) -> Result<Duration, PhpException> {
    count(given, what).map(Duration::from_millis)
}

/// `given`, a number PHP handed over that the crate holds as `T`, which
/// holds from 0 to `most`.
///
/// # Errors
///
/// A `ValueError` that names `what` where it is outside them. It is made
/// before it is known to be needed, as a closure for it would be code no
/// number PHP hands over well runs.
fn ranged<T: TryFrom<i64>>(given: i64, what: &str, most: u64) -> Result<T, PhpException> {
    let outside = failure::value_error(format!("{what} is from 0 to {most}, not {given}"));
    T::try_from(given).or(Err(outside))
}

/// `given`, a WebSocket's close code.
///
/// # Errors
///
/// As `ranged`.
fn code(given: i64) -> Result<u16, PhpException> {
    ranged(given, "a close code", u16::MAX.into())
}

/// `given`, a Discord opcode.
///
/// # Errors
///
/// As `ranged`.
fn opcode(given: i64) -> Result<u8, PhpException> {
    ranged(given, "an opcode", u8::MAX.into())
}

/// `given`, a shard's number or a count of shards, which Discord holds in
/// 32 bits.
///
/// # Errors
///
/// As `ranged`.
fn shard(given: i64, what: &str) -> Result<u32, PhpException> {
    ranged(given, what, u32::MAX.into())
}

/// Each of `domains`, a list of texts, as a host name.
///
/// # Errors
///
/// A `TypeError` where one is no text, and a `HostNameError` where one is
/// no host name.
fn domains_of(domains: &ZendHashTable) -> Result<Vec<lunarlight_http::HostName>, PhpException> {
    domains
        .values()
        .map(|name| {
            let name = crate::http::text_of(name)?;
            lunarlight_http::HostName::new(&name).map_err(HostNameError::thrown)
        })
        .collect()
}
