//! `Lunarlight\Socket\…`: a WebSocket's values, over the crate. The
//! frames a client or a server reads and writes, the codes a close
//! carries, how a socket is opened and where its URL leads, and a dial,
//! with no connection of their own.
//!
//! A message, a handshake's URL and its headers' values may each carry a
//! credential. A handshake holds them as `SecretText`, and what arrived is
//! behind `data()` and shown by its length alone. A refusal names its
//! fault, never the bytes or the text it read.

mod dial;
mod errors;
mod frames;
mod handshake;
mod received;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use dial::Dial;
#[cfg(feature = "egress")]
pub(crate) use dial::listed;
pub(crate) use errors::{
    FrameError, FrameFault, NotADial, NotADialKind, NotASocket, NotASocketKind, Opcode,
};
pub(crate) use frames::{Arrived, Close, Frame, Frames};
pub(crate) use handshake::{Handshake, Place};
pub(crate) use received::{Received, ReceivedKind};

use crate::cases;
use crate::identity::Classes;

/// The most bytes of one message read where nothing says otherwise, as
/// the crate reads them.
const MESSAGE: usize = lunarlight_socket::Handshake::MESSAGE;

/// The classes of the component. Its enums are registered when PHP starts
/// the extension, as `startup` says.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<FrameError>()
        .identity_class::<NotASocket>()
        .identity_class::<NotADial>()
        .identity_class::<Arrived>()
        .identity_class::<Frames>()
        .identity_class::<Frame>()
        .identity_class::<Close>()
        .identity_class::<Place>()
        .identity_class::<Handshake>()
        .identity_class::<Dial>()
        .identity_class::<Received>()
}

/// Registers the component's enums, whose cases are named as every
/// language names them.
///
/// # Errors
///
/// Where PHP refuses an enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let steps: &[fn() -> ext_php_rs::error::Result<()>] = &[
        cases::plain::<FrameFault>,
        cases::plain::<NotASocketKind>,
        cases::plain::<NotADialKind>,
        cases::plain::<Opcode>,
        cases::plain::<ReceivedKind>,
    ];
    steps.iter().try_for_each(|step| step())
}
