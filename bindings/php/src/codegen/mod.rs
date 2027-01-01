//! `Lunarlight\Codegen\…`: what a code generator writes for each language
//! it writes, over the crate: names cased as `Lunarlight\Named\Casing`
//! says and kept clear of each language's reserved words, string literals that read back as
//! exactly their text, lines indented with doc comments and comments that
//! nothing in their text can end early, and a client's types written from
//! a JSON Schema.
//!
//! A language and a place are enums, and what the crate asks of a language
//! is a method of its case, as `Language::Rust->
//! identifier(…)`, each registered by hand when PHP starts the extension
//! (`cases`). `Place` has a case named `Function`, a word of PHP's, which
//! `#[php_enum]` refuses, so its cases are registered by their names.
//!
//! A `Writer` is written a line at a time, as the crate's is, and each of
//! its calls answers the writer itself, so calls chain as they do in every
//! language. A `Generator` takes the schema's documents and reads them
//! through the schema crate inside the extension, as the crate's own
//! vectors read them, so PHP needs no schema of its own. A `Model` holds
//! those types read once, for what writes a client beside the generator:
//! their names, the objects a value of one may be, and which parts are
//! `Opened`, each by its place. A `Scope` holds the names of one scope as
//! the crate's does, and takes one a call at a time.

mod collided;
mod generate;
mod language;
mod model;
mod scope;
mod shown;
mod writer;

#[cfg(debug_assertions)]
pub(crate) use scope::no_bound;
#[cfg(debug_assertions)]
pub(crate) use writer::no_indent;

use std::fmt::Display;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::exception::PhpException;

pub(crate) use collided::{Collided, Collision};
pub(crate) use generate::{File, Generator, Unread};
pub(crate) use language::{Language, Place, Quote, Style};
pub(crate) use model::{Model, Opened};
pub(crate) use scope::{Named, Scope, Unnamed};
pub(crate) use shown::Shown;
pub(crate) use writer::{Indent, Writer};

use crate::cases;
use crate::identity::Classes;
// A casing is `named`'s, which a language takes to write an identifier in.
pub(crate) use crate::named::Casing;
use crate::thrown::Made;

/// `refusal` held by the object `hold` makes of it, in its own words, to be
/// thrown.
fn thrown<E: Display, T: RegisteredClass>(refusal: E, hold: fn(E) -> T) -> PhpException {
    let message = refusal.to_string();
    Made::new(hold(refusal), message).thrown()
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Quote>()
        .identity_class::<Style>()
        .identity_class::<Indent>()
        .identity_class::<Writer>()
        .identity_class::<File>()
        .identity_class::<Unread>()
        .identity_class::<Collision>()
        .identity_class::<Collided>()
        .identity_class::<Shown>()
        .identity_class::<Generator>()
        .identity_class::<Model>()
        .identity_class::<Opened>()
        .identity_class::<Named>()
        .identity_class::<Unnamed>()
        .identity_class::<Scope>()
}

/// Registers the enums whose cases have methods, and `Place`, whose cases
/// are registered by their names, when PHP starts the extension.
///
/// # Errors
///
/// Where PHP refuses one, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::plain::<Place>()?;
    language::startup()
}
