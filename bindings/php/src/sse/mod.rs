//! `Lunarlight\Sse\…`: Server-Sent Events as the HTML standard defines
//! them, read from a connection's chunks within bounds, written so that
//! nothing in an event starts a field of its own, and the state a
//! reconnection resumes from, over the crate.
//!
//! A stream is taken as its bytes, however the transport cut them, as the
//! crate takes it. A text to be written, or an id to resume from, is read as
//! UTF-8, each piece that is none read as U+FFFD, as the crate's own reader
//! decodes a stream: an id that becomes one no header carries is refused as
//! the crate refuses it. An event's data is behind a method, as it may carry
//! a token, and a refusal holds a limit at most, nothing of the stream.

mod error;
mod parse;
mod reconnect;
mod write;

use ext_php_rs::builders::ModuleBuilder;

use crate::identity::Classes;

pub(crate) use error::{Reason, SseError};
pub(crate) use parse::{Event, Limits, Parser};
pub(crate) use reconnect::Reconnect;
pub(crate) use write::Frame;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Reason>()
        .identity_class::<SseError>()
        .identity_class::<Limits>()
        .identity_class::<Event>()
        .identity_class::<Reconnect>()
        .identity_class::<Parser>()
        .identity_class::<Frame>()
}

/// `text`, bytes PHP handed over, as the crate's text: UTF-8, each piece
/// that is none read as U+FFFD.
fn text(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

/// A wait of `milliseconds` PHP set, as a length of time.
///
/// # Errors
///
/// A `ValueError` where it is below zero.
fn wait(milliseconds: i64) -> Result<core::time::Duration, ext_php_rs::exception::PhpException> {
    let milliseconds = crate::number::count(milliseconds, "a wait in milliseconds")?;
    Ok(core::time::Duration::from_millis(milliseconds))
}
