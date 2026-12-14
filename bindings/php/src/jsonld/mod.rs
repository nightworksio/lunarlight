//! `Lunarlight\JsonLd\…`: the JSON-LD a web page holds, found as a browser
//! finds it and walked within bounds, ISO 8601 durations read and written,
//! and JSON written into a script, over the crate.
//!
//! A page is taken as the bytes it was fetched as, and read as UTF-8 with
//! U+FFFD for what is not, as the crate reads a text. What a block says may
//! be anything a page holds, so a block and a node show where they are and
//! never what they say: their texts are methods, not properties, and a
//! refusal holds numbers at most.

mod duration;
mod options;
mod page;
mod script;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use duration::{Duration, DurationError, DurationReason};
pub(crate) use options::Options;
pub(crate) use page::{Block, Node, Page, Skipped, Stop};
pub(crate) use script::{JsonError, Script};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<DurationReason>()
        .class::<DurationError>()
        .class::<JsonError>()
        .class::<Options>()
        .class::<Block>()
        .class::<Stop>()
        .class::<Skipped>()
        .class::<Node>()
        .class::<Page>()
        .class::<Duration>()
        .class::<Script>()
}
