//! `Lunarlight\JsonLd\…`: the JSON-LD a web page holds, found as a browser
//! finds it and walked within bounds, ISO 8601 durations read and written,
//! and JSON written into a script, over the crate.
//!
//! A page is taken as the bytes it was fetched as, held to the limits'
//! bytes before any of it is read, and read as UTF-8 with U+FFFD for what
//! is not, as the crate reads a text; a block's place and a stop's are told
//! in those bytes. What a block says may
//! be anything a page holds, so a block and a node show where they are and
//! never what they say: their texts are methods, not properties, and a
//! refusal holds numbers at most. A text that is not JSON, a script's or a
//! block's, is refused as `json` refuses it, with its `JsonError`.

mod duration;
mod limits;
mod node;
mod options;
mod page;
mod script;
mod stop;

#[cfg(debug_assertions)]
pub(crate) use duration::{nanoseconds_past, seconds_below};

use ext_php_rs::builders::ModuleBuilder;

use crate::identity::Classes;

pub(crate) use duration::{Duration, DurationError, DurationReason};
pub(crate) use limits::Limits;
pub(crate) use node::Node;
pub(crate) use options::Options;
pub(crate) use page::{Block, Page, Skipped};
pub(crate) use script::Script;
pub(crate) use stop::Stop;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<DurationReason>()
        .identity_class::<DurationError>()
        .identity_class::<Limits>()
        .identity_class::<Options>()
        .identity_class::<Block>()
        .identity_class::<Stop>()
        .identity_class::<Skipped>()
        .identity_class::<Node>()
        .identity_class::<Page>()
        .identity_class::<Duration>()
        .identity_class::<Script>()
}
