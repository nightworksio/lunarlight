//! The server an application mounts: who it is, where it listens, and the
//! tools it lists.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_http::local::Listening;
use lunarlight_mcp::{Info, Limits, Server, Tool};
use lunarlight_moth::{Incoming, Wiring};
use lunarlight_moth_contract::Described;

use crate::about::About;
use crate::call::{Call, Called};
use crate::error::{McpError, McpErrorKind};

/// The schema of the arguments of a tool that takes none, which is the
/// object with no member, as the protocol recommends one is written.
const NOTHING: &str = r#"{"type":"object","additionalProperties":false}"#;

/// The most bytes of a tool's name, as the protocol asks.
const MOST_NAME: usize = 128;

/// The tools of an application whose context is `C`, which
/// [`Mounted::mcp`](crate::Mounted::mcp) mounts at a route.
///
/// Each part is handed over by name: who the server is, within which limits
/// it reads, and where it listens, which a request's `Host` and `Origin`
/// are held to. Without that last a page anyone visits reaches a server on
/// their own machine by a name it rebinds to it, so no server is made
/// without it.
pub struct Mcp<C> {
    pub(crate) server: Server,
    pub(crate) tools: Vec<Listed<C>>,
    pub(crate) wiring: Wiring,
    pub(crate) listening: Listening,
    pub(crate) origins: Vec<String>,
}

/// What calls a tool.
type Erased<C> = Box<dyn Fn(&str, &Incoming, &Arc<C>) -> Called + Send + Sync>;

/// A tool the server lists.
pub(crate) struct Listed<C> {
    pub(crate) name: String,
    /// What calls it, with arguments the server has held to its schema.
    pub(crate) call: Erased<C>,
}

/// The tools it lists, by name.
impl<C> fmt::Debug for Mcp<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tools: Vec<&str> = self.tools.iter().map(|tool| tool.name.as_str()).collect();
        f.debug_struct("Mcp")
            .field("tools", &tools)
            .field("listening", &self.listening)
            .field("origins", &self.origins)
            .finish_non_exhaustive()
    }
}

impl<C: 'static> Mcp<C> {
    /// A server that is `info`, reads within `limits`, and listens at
    /// `listening`, with no tool yet.
    ///
    /// A post of `2025-03-26` may call as many tools as `limits` take in a
    /// batch, eight unless they say, and each is counted by the rate limits
    /// that hold the route. So a limit whose burst is less than that refuses a
    /// whole batch.
    ///
    /// `listening` is what the application gives `App::listening`: behind a
    /// proxy that ends TLS, the name and the port its clients reach.
    #[must_use]
    pub const fn new(info: Info, limits: Limits, listening: Listening) -> Self {
        Self {
            server: Server::new(info, limits),
            tools: Vec::new(),
            wiring: Wiring::nothing(),
            listening,
            origins: Vec::new(),
        }
    }

    /// The same, telling an assistant how its tools are used together with
    /// `instructions`.
    #[must_use]
    pub fn instructions(mut self, instructions: &str) -> Self {
        self.server = self.server.instructions(instructions);
        self
    }

    /// The same, whose list of tools a client may keep for `time`: it changes
    /// only as the application is deployed anew. A server that is not told
    /// lets a client keep none.
    #[must_use]
    pub fn fresh_for(mut self, time: Duration) -> Self {
        self.server = self.server.fresh_for(time);
        self
    }

    /// The same, called by the pages of `origin` too, written as a browser
    /// sends it, `https://inspector.example`, besides those it is served
    /// with. Such a page reads the answer only where the application's CORS
    /// lets it.
    #[must_use]
    pub fn origin(mut self, origin: &str) -> Self {
        self.origins.push(origin.to_owned());
        self
    }

    /// The same, listing the tool `about`, which `call` answers.
    ///
    /// Its arguments' schema is that of its [`Input`](crate::Input)'s type,
    /// and what it promises that of its [`Structured`](crate::Structured)'s.
    ///
    /// ```
    /// use lunarlight_http::local::Listening;
    /// use lunarlight_mcp::{Info, Limits};
    /// use lunarlight_moth_contract::Typed;
    /// use lunarlight_moth_mcp::{About, Input, Mcp};
    /// use serde::Deserialize;
    ///
    /// #[derive(Deserialize)]
    /// struct City {
    ///     city: String,
    /// }
    ///
    /// impl Typed for City {
    ///     const NAME: &str = "City";
    ///     const SCHEMA: &str = r#"{"type": "object", "properties": {"city": {"type": "string"}}, "required": ["city"]}"#;
    /// }
    ///
    /// async fn forecast(Input(City { city }): Input<City>) -> String {
    ///     format!("It rains in {city}.")
    /// }
    ///
    /// let info = Info::new("weather", "1.0.0");
    /// let tools: Mcp<()> = Mcp::new(info, Limits::new(), Listening::here(8080))
    ///     .tool(About::reads("forecast", "Says the weather in a city."), forecast)?;
    /// # drop(tools);
    /// # Ok::<(), lunarlight_moth_mcp::McpError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`McpErrorKind::Name`] where its name is not one a tool has,
    /// [`McpErrorKind::Schema`] where one of the two types has no schema of
    /// an object, and [`McpErrorKind::Unlisted`] where a tool of its name is
    /// listed, or as many as the limits take.
    pub fn tool<F, Args>(mut self, about: About, call: F) -> Result<Self, McpError>
    where
        F: Call<C, Args>,
    {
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
        let input = match F::takes() {
            Some(described) => document(&described)?,
            None => NOTHING.to_owned(),
        };
        let mut tool = Tool::new(&name, &input)
            .asserting_formats()
            .description(&description)
            .hints(hints);
        if let Some(title) = &title {
            tool = tool.title(title);
        }
        if let Some(described) = F::promises() {
            tool = tool.output(&document(&described)?);
        }
        self.server = self
            .server
            .tool(tool)
            .map_err(|error| McpError::of(McpErrorKind::Unlisted, &name, error))?;
        self.wiring = self.wiring.and(F::wiring());
        let call = Arc::new(call);
        self.tools.push(Listed {
            name,
            call: Box::new(move |arguments, incoming, context| {
                <F as Call<C, Args>>::call(&call, arguments, incoming, context)
            }),
        });
        Ok(self)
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
