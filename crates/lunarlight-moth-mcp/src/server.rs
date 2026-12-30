//! The server an application mounts: who it is, where it listens, and the
//! tools it lists.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_http::local::Listening;
use lunarlight_mcp::typed::{About, McpError};
use lunarlight_mcp::{Info, Limits, Server};
use lunarlight_moth::{Incoming, Wiring};

use crate::call::{Call, Called};

/// The tools of an application whose context is `C`, which
/// [`AppMcp::mcp`](crate::AppMcp::mcp) mounts at a route.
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
    /// Its arguments' schema is that of its [`Input`](lunarlight_mcp::typed::Input)'s type,
    /// and what it promises that of its [`Structured`](lunarlight_mcp::typed::Structured)'s.
    ///
    /// ```
    /// use lunarlight_http::local::Listening;
    /// use lunarlight_mcp::{Info, Limits};
    /// use lunarlight_mcp::typed::{About, Input};
    /// use lunarlight_moth_mcp::Mcp;
    /// use lunarlight_typed::Typed;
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
    /// # Ok::<(), lunarlight_mcp::typed::McpError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The [`McpError`] of a tool whose name is not one, of a type that has no
    /// schema of an object, or of a tool there is no room for, as
    /// [`Server::typed`] says.
    pub fn tool<F, Args>(mut self, about: About, call: F) -> Result<Self, McpError>
    where
        F: Call<C, Args>,
    {
        let name = about.name().to_owned();
        let (takes, promises) = (F::takes(), F::promises());
        self.server = self
            .server
            .typed(about, takes.as_ref(), promises.as_ref())?;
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

#[cfg(test)]
mod tests;
