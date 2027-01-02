//! Tools by their types: each a function that takes a type of the
//! application's and gives one.

use std::collections::HashMap;
use std::fmt;
use std::future::{Future, ready};
use std::pin::Pin;
use std::task::{Context, Poll};

use lunarlight_mcp::typed::{About, Gives, Input, McpError, ToolError};
use lunarlight_mcp::{Ask, Limits, Outcome, Server, ToolResult};
use lunarlight_port::Boxed;
use lunarlight_secret::Secret;
use lunarlight_typed::{Described, Typed};
use serde::de::DeserializeOwned;

use crate::caller::Caller;
use crate::note::{Note, named};

/// What calls a tool.
type Erased = Box<dyn Fn(&str, Limits, Caller) -> Calling + Send + Sync>;

/// What a tool is doing as it is called: a future that can be sent, of what
/// it gives, which the server waits for.
///
/// A tool is the application's own code and no port of the outside world,
/// with a `Dyn…` twin and forwards, so its future is a type of its own.
pub struct Calling(Boxed<'static, Result<ToolResult, ToolError>>);

impl Calling {
    /// The calling `future` does.
    #[must_use]
    pub fn new(
        future: impl Future<Output = Result<ToolResult, ToolError>> + Send + 'static,
    ) -> Self {
        Self(Box::pin(future))
    }
}

impl Future for Calling {
    type Output = Result<ToolResult, ToolError>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        self.0.as_mut().poll(context)
    }
}

/// A future shows nothing of what it does.
impl fmt::Debug for Calling {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Calling").finish_non_exhaustive()
    }
}

/// A tool of a program.
///
/// Every function that returns a future, a closure among them, is one that
/// takes nothing, an [`Input`], a [`Caller`], or the two in that order, and
/// answers anything that [`Gives`]. What else it needs, a closure holds.
pub trait Call<Args>: Send + Sync + 'static {
    /// The type of its arguments, where it takes any.
    fn takes() -> Option<Described>;

    /// The type of what it gives, where it promises one.
    fn promises() -> Option<Described>;

    /// The tool as it runs with `arguments`, a JSON object that met its
    /// schema, read within `limits`, for `caller`.
    fn call(&self, arguments: &str, limits: Limits, caller: Caller) -> Calling;
}

/// What `run` gives, once it is done.
fn given(run: impl Future<Output: Gives> + Send + 'static) -> Calling {
    Calling::new(async move { run.await.given() })
}

impl<F, Fut> Call<()> for F
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output: Gives> + Send + 'static,
{
    fn takes() -> Option<Described> {
        None
    }

    fn promises() -> Option<Described> {
        <Fut::Output as Gives>::promises()
    }

    fn call(&self, _: &str, _: Limits, _: Caller) -> Calling {
        given(self())
    }
}

impl<F, Fut> Call<(Caller,)> for F
where
    F: Fn(Caller) -> Fut + Send + Sync + 'static,
    Fut: Future<Output: Gives> + Send + 'static,
{
    fn takes() -> Option<Described> {
        None
    }

    fn promises() -> Option<Described> {
        <Fut::Output as Gives>::promises()
    }

    fn call(&self, _: &str, _: Limits, caller: Caller) -> Calling {
        given(self(caller))
    }
}

impl<F, Fut, T> Call<(Input<T>,)> for F
where
    F: Fn(Input<T>) -> Fut + Send + Sync + 'static,
    Fut: Future<Output: Gives> + Send + 'static,
    T: Typed + DeserializeOwned,
{
    fn takes() -> Option<Described> {
        Some(Described::of::<T>())
    }

    fn promises() -> Option<Described> {
        <Fut::Output as Gives>::promises()
    }

    fn call(&self, arguments: &str, limits: Limits, _: Caller) -> Calling {
        match Input::read(arguments, limits.json()) {
            Ok(input) => given(self(input)),
            Err(error) => Calling::new(ready(Err(error))),
        }
    }
}

impl<F, Fut, T> Call<(Input<T>, Caller)> for F
where
    F: Fn(Input<T>, Caller) -> Fut + Send + Sync + 'static,
    Fut: Future<Output: Gives> + Send + 'static,
    T: Typed + DeserializeOwned,
{
    fn takes() -> Option<Described> {
        Some(Described::of::<T>())
    }

    fn promises() -> Option<Described> {
        <Fut::Output as Gives>::promises()
    }

    fn call(&self, arguments: &str, limits: Limits, caller: Caller) -> Calling {
        match Input::read(arguments, limits.json()) {
            Ok(input) => given(self(input, caller)),
            Err(error) => Calling::new(ready(Err(error))),
        }
    }
}

/// A server and the tools it lists, each a function by its types.
///
/// A tool is listed with the schema of the type it takes, and a call is held to
/// it before the function runs, each `format` too. What the function gives is
/// written from its type, and a failure is told as its [`ToolError`] says: one
/// that is hidden is a [`Note::Failed`] for the program's log, and its client
/// reads that the tool failed.
///
/// ```no_run
/// use lunarlight_mcp::typed::{About, Input, ToolError};
/// use lunarlight_mcp::{Info, Limits, Server};
/// use lunarlight_mcp_tokio::{Caller, Serve, Tools};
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
///     const SCHEMA: &str = r#"{"type":"object","properties":{"city":{"type":"string"}},"required":["city"]}"#;
/// }
///
/// async fn forecast(Input(City { city }): Input<City>, caller: Caller) -> Result<String, ToolError> {
///     caller.progress(1.0, Some(2.0), Some("Asking the station."));
///     match city.as_str() {
///         "" => Err(ToolError::shown("Name a city.")),
///         city => Ok(format!("It rains in {city}.")),
///     }
/// }
///
/// #[tokio::main(flavor = "current_thread")]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let server = Server::new(Info::new("weather", "1.0.0"), Limits::new());
///     let (server, answer) = Tools::new(server)
///         .tool(About::reads("forecast", "Says the weather in a city."), forecast)?
///         .into_parts();
///     Serve::new(server).stdio(answer).await?;
///     Ok(())
/// }
/// ```
pub struct Tools {
    server: Server,
    calls: HashMap<String, Erased>,
}

/// The names of its tools.
impl fmt::Debug for Tools {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut names: Vec<&str> = self.calls.keys().map(String::as_str).collect();
        names.sort_unstable();
        f.debug_struct("Tools")
            .field("tools", &names)
            .finish_non_exhaustive()
    }
}

impl Tools {
    /// The tools `server` is to list beside what it offers already.
    #[must_use]
    pub fn new(server: Server) -> Self {
        Self {
            server,
            calls: HashMap::new(),
        }
    }

    /// The same, listing the tool `about`, which `call` answers.
    ///
    /// # Errors
    ///
    /// The [`McpError`] of a tool whose name is not one, of a type that has no
    /// schema of an object, or of a tool there is no room for, as
    /// [`Server::typed`] says.
    pub fn tool<F, Args>(mut self, about: About, call: F) -> Result<Self, McpError>
    where
        F: Call<Args>,
    {
        let name = about.name().to_owned();
        let (takes, promises) = (F::takes(), F::promises());
        self.server = self
            .server
            .typed(about, takes.as_ref(), promises.as_ref())?;
        let call: Erased =
            Box::new(move |arguments, limits, caller| call.call(arguments, limits, caller));
        self.calls.insert(name, call);
        Ok(self)
    }

    /// The server, and what answers a call of its tools: the two a
    /// [`Serve`](crate::Serve) is given. Whatever else is asked fails, as the
    /// server offers nothing else unless it did before.
    pub fn into_parts(
        self,
    ) -> (
        Server,
        impl Fn(Ask, Caller) -> Boxed<'static, Outcome> + Send + Sync + 'static,
    ) {
        self.into_parts_or(|_, _| ready(Outcome::Failed))
    }

    /// The same, whatever is asked beside these tools answered by `other`: a
    /// resource, a prompt, and a tool the server listed before.
    pub fn into_parts_or<F, A>(
        self,
        other: F,
    ) -> (
        Server,
        impl Fn(Ask, Caller) -> Boxed<'static, Outcome> + Send + Sync + 'static,
    )
    where
        F: Fn(Ask, Caller) -> A + Send + Sync + 'static,
        A: Future<Output = Outcome> + Send + 'static,
    {
        let Self { server, calls } = self;
        let limits = server.limits();
        let answer = move |ask: Ask, caller: Caller| -> Boxed<'static, Outcome> {
            if let Ask::Tool { name, arguments } = &ask
                && let Some(call) = calls.get(name)
            {
                let given = call(arguments, limits, caller.clone());
                return Box::pin(told(given, named(&ask), caller));
            }
            Box::pin(other(ask, caller))
        };
        (server, answer)
    }
}

/// What `caller` is answered of `what`, a tool that gives `given`. A failure
/// whose words are not the client's is noted.
async fn told(given: Calling, what: String, caller: Caller) -> Outcome {
    let error = match given.await {
        Ok(result) => return Outcome::Tool(result),
        Err(error) => error,
    };
    if let Some(why) = error.error() {
        let why = Secret::new(why.to_string());
        caller.note(&Note::Failed { what, why });
    }
    Outcome::Tool(error.told())
}

#[cfg(test)]
mod tests;
