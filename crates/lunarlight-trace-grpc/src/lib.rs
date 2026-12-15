//! Layer 3, edges, runtime adapter: OTLP over gRPC for a native process, a
//! client of HTTP/2 over tokio and rustls that sends what
//! `lunarlight-trace` writes for its `Encoding::Grpc`.
//!
//! `lunarlight-trace` writes an export over gRPC as it writes any other:
//! a request of `lunarlight_http`'s, its body a gRPC frame of protobuf,
//! sent through the `Http` port. What it takes of the answer is what
//! gRPC says in the answer's trailers, `grpc-status` and `grpc-message`,
//! which no client of HTTP/1.1 hands back. [`Grpc`] is the client that
//! does: it speaks HTTP/2, and hands back an answer's trailers among its
//! headers, so a tracer, a meter and a logger send through it as they send
//! through any other client.
//!
//! ```no_run
//! use lunarlight_native::{Accepting, Roots};
//! use lunarlight_trace::{Endpoint, Signal};
//! use lunarlight_trace_grpc::Grpc;
//!
//! let grpc = Grpc::new(&Accepting::default())?;
//! let endpoint = Endpoint::grpc("https://collector.example:4317", Signal::Traces);
//! # let _ = (grpc, endpoint, Roots::default());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! What a request sent through it keeps:
//!
//! - **TLS where it says `https`**, as `lunarlight-native` makes it for
//!   every native adapter, offering HTTP/2 alone by ALPN. A request to an
//!   `http` address is sent in cleartext, over HTTP/2 with prior
//!   knowledge, as a collector beside the process takes it; where its
//!   address or a header of it holds a secret, as an endpoint's address
//!   always does, only to this machine's own loopback, as a secret leaves
//!   the machine only over TLS.
//! - **The addresses it is held to.** A request held to addresses
//!   connects to one of them and looks no name up.
//! - **Its bound.** An answer's body longer than the request reads is
//!   handed back without it, as the `Http` port has it.
//! - **One connection to each collector**, kept and used again by each
//!   request to it, and made again once the collector closes it.
//!
//! The connection's own work runs as a task of tokio's, so a request is
//! sent from within a runtime of tokio's.

#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects)]

mod body;
mod client;

pub use client::Grpc;
