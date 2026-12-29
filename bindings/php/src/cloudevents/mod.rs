//! `Lunarlight\CloudEvents\…`: an event as CloudEvents 1.0 writes one,
//! read from JSON, a batch and HTTP and written as each, over the crate.
//!
//! An event shows its id and its type. A source, an extension and the data
//! may each hold a login, a signed address or what a producer keeps to
//! itself, so they are behind methods, and a refusal names an attribute and
//! never its value. A message's headers are `http`'s.
//!
//! The trace an event is a part of is in its extensions `traceparent` and
//! `tracestate`, texts that `trace`'s `SpanContext::received()` reads as it
//! reads the headers of the same names.

mod errors;
mod event;
mod limits;
mod message;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use errors::{CloudEventError, DataKind, Mode, Reason};
pub(crate) use event::{Data, Event};
pub(crate) use limits::Limits;
pub(crate) use message::{Message, Received};

use crate::cases;
use crate::identity::Classes;

/// The classes of the component. Its enums are registered when PHP starts
/// the extension, as `startup` says.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<CloudEventError>()
        .identity_class::<Limits>()
        .identity_class::<Data>()
        .identity_class::<Event>()
        .identity_class::<Message>()
        .identity_class::<Received>()
}

/// Registers the component's enums, whose cases are named as every
/// language names them.
///
/// # Errors
///
/// Where PHP refuses an enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::plain::<Reason>()?;
    cases::plain::<Mode>()?;
    cases::plain::<DataKind>()
}
