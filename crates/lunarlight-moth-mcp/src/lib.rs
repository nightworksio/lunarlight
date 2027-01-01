//! Moth, a feature crate: an application's tools for assistants, a server
//! of the Model Context Protocol mounted at a route.
//!
//! The protocol is `lunarlight-mcp`'s, which reads each message and writes
//! each answer. This crate joins it to an application: a tool is an
//! `async fn` that takes what a handler takes, its schema comes from the
//! types of its arguments as a contract's does, and a route answers for all
//! of them behind the application's own guard.
//!
//! - [`Mcp`] is the server: who it is, its limits, where it listens, and
//!   each tool the application lists with [`Mcp::tool`].
//! - [`About`](lunarlight_mcp::typed::About), `lunarlight-mcp`'s, is what
//!   a tool is listed as, made by what it does to the world: it
//!   [`reads`](lunarlight_mcp::typed::About::reads),
//!   [`adds`](lunarlight_mcp::typed::About::adds) or
//!   [`destroys`](lunarlight_mcp::typed::About::destroys).
//! - [`Input`](lunarlight_mcp::typed::Input) is a tool's arguments, read as
//!   a type of the application's, and
//!   [`Structured`](lunarlight_mcp::typed::Structured) a value of one that
//!   it gives. [`Call`] is what a tool is, and
//!   [`Gives`](lunarlight_mcp::typed::Gives) what it may answer with.
//! - [`ToolError`](lunarlight_mcp::typed::ToolError) is why a tool failed,
//!   whose words no client reads unless
//!   the application says it may.
//! - [`AppMcp::mcp`] mounts the server for any host, and
//!   [`AppMcp::mcp_streamed`] for one that holds a connection, where a tool
//!   tells its [`Progress`]. [`Anyone`] is the guard of a server that has
//!   none.
//! - [`McpError`](lunarlight_mcp::typed::McpError) is why a tool is not
//!   listed.
//!
//! ```
//! use std::sync::Arc;
//!
//! use lunarlight_http::local::Listening;
//! use lunarlight_mcp::typed::{About, Input, ToolError};
//! use lunarlight_mcp::{Info, Limits};
//! use lunarlight_moth::{App, Holds, Part, TestHost};
//! use lunarlight_moth_mcp::{Anyone, AppMcp, Mcp};
//! use lunarlight_testkit::answered;
//! use lunarlight_typed::Typed;
//! use serde::Deserialize;
//!
//! /// What the application holds: the cities where it rains.
//! struct Context {
//!     rainy: Arc<Vec<String>>,
//! }
//!
//! impl Holds<Arc<Vec<String>>> for Context {
//!     fn part(&self) -> Arc<Vec<String>> {
//!         Arc::clone(&self.rainy)
//!     }
//! }
//!
//! #[derive(Deserialize)]
//! struct City {
//!     city: String,
//! }
//!
//! impl Typed for City {
//!     const NAME: &str = "City";
//!     const SCHEMA: &str = r#"{"type": "object", "properties": {"city": {"type": "string"}}, "required": ["city"]}"#;
//! }
//!
//! async fn forecast(
//!     Input(City { city }): Input<City>,
//!     Part(rainy): Part<Arc<Vec<String>>>,
//! ) -> Result<&'static str, ToolError> {
//!     match city.as_str() {
//!         "" => Err(ToolError::shown("Name a city.")),
//!         city if rainy.iter().any(|rainy| rainy == city) => Ok("Rain."),
//!         _ => Ok("Sun."),
//!     }
//! }
//!
//! let info = Info::new("weather", "1.0.0");
//! let tools = Mcp::new(info, Limits::new(), Listening::here(8080))
//!     .tool(About::reads("forecast", "Says the weather in a city."), forecast)?;
//! let rainy = Arc::new(vec!["Utrecht".to_owned()]);
//! let app = App::new(Context { rainy }).mcp::<Anyone>("/mcp", tools)?;
//!
//! let call = concat!(
//!     r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"#,
//!     r#""name":"forecast","arguments":{"city":"Utrecht"},"_meta":{"#,
//!     r#""io.modelcontextprotocol/protocolVersion":"2026-07-28","#,
//!     r#""io.modelcontextprotocol/clientCapabilities":{}}}}"#,
//! );
//! let request = http::Request::post("/mcp")
//!     .header("host", "localhost:8080")
//!     .header("accept", "application/json, text/event-stream")
//!     .header("mcp-protocol-version", "2026-07-28")
//!     .header("mcp-method", "tools/call")
//!     .header("mcp-name", "forecast")
//!     .body(call.as_bytes().to_vec())?;
//! let host = answered(TestHost::start(app))??;
//! let answer = answered(host.answer(request))?;
//! assert_eq!(answer.status(), 200);
//! let said = std::str::from_utf8(answer.body())?;
//! assert!(said.contains(r#""content":[{"type":"text","text":"Rain."}]"#));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The revisions of the protocol
//!
//! One route serves `2026-07-28` and the three revisions before it, as the
//! client speaks. Neither has a session here: the current revision knows
//! none, and those before it let a server give none, which this one does as
//! what it offers never changes while it runs. So any instance answers any
//! post, and nothing is kept between two.
//!
//! The route takes a `POST` alone. A `GET`, by which a client of an older
//! revision asks to listen, is answered `405`, as the protocol has a server
//! that says nothing unasked answer it.
//!
//! # Who may call
//!
//! A post passes three guards before a tool runs, besides the
//! application's own:
//!
//! - **Where it was sent.** Its `Host` has to name where the server
//!   listens, and its `Origin`, where a browser sent one, that or an origin
//!   the server was given with [`Mcp::origin`]. A page that rebinds a name
//!   to a server on its visitor's machine is refused by it, `421` or `403`.
//! - **Who sent it.** The guard the server is mounted with is an extractor
//!   of the application's, `G` of [`AppMcp::mcp`]. An access token's check
//!   is an admission of the application's, whose extractor answers a post
//!   without one `401`, with the `WWW-Authenticate` that names where one is
//!   given (RFC 9728).
//! - **What they may do.** A tool's own extractors, asked as it is called:
//!   one that refuses answers the post in the tool's place, `403` say.
//!
//! # What a tool tells a client
//!
//! A tool that failed says that it did, `isError` in the protocol, and
//! nothing of why unless it failed with
//! [`ToolError::shown`](lunarlight_mcp::typed::ToolError::shown). Why goes
//! to the application's log, past its redactor, with the tool's name as
//! `gen_ai.tool.name`.
//!
//! Arguments off their schema are such a failure, one that names each place
//! and the keyword it does not meet, so an assistant mends its call.
//!
//! # Hosts
//!
//! [`AppMcp::mcp`] is served by every host, and answers each post with
//! JSON. [`AppMcp::mcp_streamed`] makes the application one that holds a
//! connection, an `App<C, Held>`, which a host that holds none does not
//! build with; and a tool that takes a [`Progress`] keeps an application
//! from starting whose server is mounted without a stream.
//!
//! A client that closes its connection cancels its call: the tool's future
//! is dropped where the host drops the answer it was working out.
//!
//! # Its place
//!
//! A feature crate is a part an application may leave out, builds for both
//! wasm32 targets, and reaches no runtime. This one names Moth's core and the
//! components. What a tool is listed as, takes and gives is `lunarlight-mcp`'s
//! `typed`, which an application names from that crate, so each type has
//! one name and a function without extractors is a tool of a program that
//! is no application of Moth's too.
//!
//! A type says its schema as `lunarlight-typed`'s
//! [`Typed`](lunarlight_typed::Typed).
//!
//! With the `problem` feature, on by default as Moth's core has it, an
//! [`McpError`](lunarlight_mcp::typed::McpError) explains itself as a `lunarlight_problem::Problem` under the
//! application's code.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod app;
mod call;
mod endpoint;
mod post;
mod progress;
mod server;
#[cfg(test)]
mod testing;

pub use app::{Anyone, AppMcp};
pub use call::{ByExtract, ByInput, Call, Called, First};
pub use progress::Progress;
pub use server::Mcp;
