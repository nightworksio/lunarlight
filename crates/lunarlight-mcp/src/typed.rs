//! Tools by their types: a function's arguments read as a type of the
//! application's, what it gives written from one, and both listed by the schema
//! each type says.
//!
//! A [`Tool`] is listed with JSON Schemas written as text, a call comes with its
//! arguments as text, and an [`Outcome`](crate::Outcome) holds text again. Here
//! the application writes types in their place, each a
//! [`Typed`](lunarlight_typed::Typed) that serde reads or writes. How a tool
//! is called is its host's: a program on its standard streams hands it a
//! client, and a route of a web server what a request carries.
//!
//! - [`About`] is what a tool is listed as, made by what it does to the world,
//!   and [`Server::typed`] lists one by its types.
//! - [`Input`] is a call's arguments, read as a type.
//! - [`Gives`] is what a tool may answer with, a [`Structured`] value of a type
//!   among it, and [`ToolError`] why it failed, whose words no client reads
//!   unless the application says it may.
//! - [`McpError`] is why a tool is not listed.
//!
//! ```
//! use lunarlight_mcp::typed::{About, Gives, Input, Structured, ToolError};
//! use lunarlight_mcp::{Info, Limits, Server};
//! use lunarlight_typed::{Described, Typed};
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(Deserialize)]
//! struct City {
//!     city: String,
//! }
//!
//! impl Typed for City {
//!     const NAME: &str = "City";
//!     const SCHEMA: &str = r#"{"type":"object","properties":{"city":{"type":"string"}},"required":["city"]}"#;
//! }
//!
//! #[derive(Serialize)]
//! struct Forecast {
//!     rain: bool,
//! }
//!
//! impl Typed for Forecast {
//!     const NAME: &str = "Forecast";
//!     const SCHEMA: &str = r#"{"type":"object","properties":{"rain":{"type":"boolean"}},"required":["rain"]}"#;
//! }
//!
//! let about = About::reads("forecast", "Says the weather in a city.");
//! let (takes, gives) = (Described::of::<City>(), Described::of::<Forecast>());
//! let server = Server::new(Info::new("weather", "1.0.0"), Limits::new())
//!     .typed(about, Some(&takes), Some(&gives))?;
//!
//! // What the host does with a call's arguments, once the session held them
//! // to the schema.
//! let limits = server.limits().json();
//! let read = Input::read(r#"{"city":"Utrecht"}"#, limits);
//! let Input(City { city }) = read.map_err(|error| error.kind())?;
//! let given = Structured(Forecast { rain: city == "Utrecht" }).given();
//! assert!(given.is_ok());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use lunarlight_typed::Described;

use crate::server::{Server, Tool};

mod about;
mod error;
mod gives;
mod input;
#[cfg(feature = "problem")]
mod problem;
#[cfg(test)]
mod testing;

pub use about::About;
pub use error::{McpError, McpErrorKind};
pub use gives::{Gives, Structured, ToolError};
pub use input::Input;

/// The schema of the arguments of a tool that takes none, which is the
/// object with no member, as the protocol recommends one is written.
const NOTHING: &str = r#"{"type":"object","additionalProperties":false}"#;

/// The most bytes of a tool's name, as the protocol asks.
const MOST_NAME: usize = 128;

impl Server {
    /// The same server, offering the tool `about`, which takes a value of the
    /// type `takes`, or nothing, and gives one of the type `gives`, where it
    /// promises one.
    ///
    /// Its arguments are held to each `format` of their schema too.
    ///
    /// # Errors
    ///
    /// [`McpErrorKind::Name`] where its name is not one a tool has,
    /// [`McpErrorKind::Schema`] where one of the two types has no schema of
    /// an object, and [`McpErrorKind::Unlisted`] where a tool of its name is
    /// listed, or as many as the limits take.
    pub fn typed(
        self,
        about: About,
        takes: Option<&Described>,
        gives: Option<&Described>,
    ) -> Result<Self, McpError> {
        let About {
            name,
            title,
            description,
            hints,
        } = about;
        if !is_name(&name) {
            return Err(McpError::name(&name));
        }
        let document = |described: &Described| {
            let document = described.document();
            document.map_err(|error| McpError::of(McpErrorKind::Schema, &name, error))
        };
        let input = match takes {
            Some(described) => document(described)?,
            None => NOTHING.to_owned(),
        };
        let mut tool = Tool::new(&name, &input)
            .asserting_formats()
            .description(&description)
            .hints(hints);
        if let Some(title) = &title {
            tool = tool.title(title);
        }
        if let Some(described) = gives {
            tool = tool.output(&document(described)?);
        }
        self.tool(tool)
            .map_err(|error| McpError::of(McpErrorKind::Unlisted, &name, error))
    }
}

/// Whether `name` is one the protocol asks a tool to have, which a header
/// carries as it is.
fn is_name(name: &str) -> bool {
    let takes = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.');
    !name.is_empty() && name.len() <= MOST_NAME && name.bytes().all(takes)
}

#[cfg(test)]
mod tests;
