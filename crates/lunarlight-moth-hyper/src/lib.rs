//! What every native host of Moth does alike: an application served by
//! `hyper` over `tokio` on the connections a listener accepts, its scheduled
//! jobs fired on tokio's timer, the queues polled, the host's own lines, and
//! its stop. It stands below the native hosts, so that each is built over it
//! and none names another.
//!
//! [`Server`] is a native process that opens nothing for its application,
//! and serves it as the module [`serve`] says.
//!
//! A host that opens more, such as a database, or that answers its
//! platform's own calls, builds its process from the parts: [`Opening`],
//! [`Terms`], [`Notes`], [`jobs::spawned`], [`polling::poll`] and
//! [`serve::listening`].
//!
//! # What is here
//!
//! - [`Server`], a process that serves a request, a stream, a WebSocket and
//!   a scheduled job, and polls the queue it is handed.
//! - [`Connections`], how the connections of its clients are held,
//!   [`Full`], what becomes of one that finds no place,
//!   [`PerClient`](lunarlight_native::clients::PerClient), how
//!   many places one may take, and [`Protocols`], what
//!   they may speak.
//! - [`Beside`], a listener beside the process's own, [`At`] an address or a
//!   listener there is, and [`ToTls`], where a redirect sends a request on to.
//! - [`Queued`], a sink for the application's lines that writes them on a
//!   thread of its own, and loses those its output does not take in time.
//! - [`Wakes`], where the jobs the answers and the jobs of an application wake
//!   are left, each to be run at its instant; and [`jobs::Turns`], which of the
//!   processes of an application runs a job, and where its wakes are kept.
//! - [`TokioTimer`], tokio's timer behind the clock's `Timer` port, and
//!   [`HostError`], why a process did not serve.
//! - [`Ahead`], what answers a platform's own calls on the port its clients'
//!   requests arrive on, before the application, which
//!   [`Opening::ahead`] serves.
//!
//! # Features
//!
//! - `tls`, TLS the process ends itself: `Tls`, for a process clients reach
//!   with no proxy in front. Off by default.
//! - `host`, the errors of a host that opens a database, its egress and its
//!   queues' table, which [`HostError`] holds where it is on.
//! - `testing`, the module `testing`, what the tests of a host built over
//!   this crate share with its own.
//! - `problem`, a `HostError` that explains itself as a
//!   `lunarlight_problem::Problem`. Off by default.
//!
//! # Its place
//!
//! It is a crate the hosts of one runtime share, on Moth's shared line: its
//! row in the architecture table lists `http`, `hyper`, `hyper-util`,
//! `tokio` and, for its TLS, `tokio-rustls`. It names `moth`, `moth-queue`,
//! whose consumers it says it runs, `queue`, whose backlog it polls, and the
//! kit's native adapters. It names no host.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod ahead;
mod body;
mod clients;
mod connection;
mod connections;
mod doors;
mod error;
pub mod jobs;
mod notes;
mod open;
mod places;
pub mod polling;
#[cfg(feature = "problem")]
mod problem;
mod queued;
mod redirecting;
pub mod serve;
mod server;
mod socket;
mod stalled;
pub mod task;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod timer;
#[cfg(feature = "tls")]
mod tls;
mod wakes;

pub use ahead::Ahead;
pub use connections::{Connections, Full, GRACE, Protocols, Terms};
pub use doors::{At, Beside, Door, Opening};
pub use error::HostError;
pub use notes::{Notes, Sink};
pub use queued::Queued;
pub use redirecting::ToTls;
pub use server::Server;
pub use timer::TokioTimer;
#[cfg(feature = "tls")]
pub use tls::{ClientCertificate, Tls};
pub use wakes::Wakes;
