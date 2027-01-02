//! Moth on a native process: requests served by `hyper` over `tokio`, the
//! store in Postgres or a SQLite file, the kit's native egress, a timer for
//! scheduled jobs, and the queues polled from a table of the database.
//!
//! [`Host`] is what an application's `main` builds, or [`Server`] where it
//! needs no database.
//!
//! [`Host::open`] opens the database its [`Config`] names, through
//! `lunarlight-store-postgres` or `lunarlight-store-sqlite`, chosen where
//! the process is deployed and not where it is built, and builds the egress
//! from the configuration's policy: requests through
//! `lunarlight-egress-reqwest`, connections through
//! `lunarlight-egress-tokio`.
//!
//! The application's context is made of what the host hands out, the
//! application is built over it, and [`Host::serve`] runs it until the
//! process is told to stop.
//!
//! ```no_run
//! use lunarlight_moth::{App, Holds, Part};
//! use lunarlight_moth_tokio::{Config, Host, Store};
//! use lunarlight_secret::EnvSecrets;
//!
//! /// The application's context: the database the host opened.
//! struct Context {
//!     store: Store,
//! }
//!
//! impl Holds<Store> for Context {
//!     fn part(&self) -> Store {
//!         self.store.clone()
//!     }
//! }
//!
//! async fn health(Part(_store): Part<Store>) -> &'static str {
//!     "ok"
//! }
//!
//! #[tokio::main(flavor = "current_thread")]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let config = Config::from_secrets(&EnvSecrets::from_env()).await?;
//!     let host = Host::open(config).await?;
//!     let context = Context { store: host.store() };
//!     let app = App::new(context).get("/health", health)?;
//!     host.serve(app).await?;
//!     Ok(())
//! }
//! ```
//!
//! # What the host does
//!
//! - **It starts the application before it serves.** The application is
//!   given the machine's source of random bytes for its requests' ids, and
//!   its start steps run, its migrations among them; one that fails ends
//!   the process's serving before any request is answered.
//! - **It reads each body within the application's limit.** A byte past
//!   the limit at most, so that the application refuses the request as too
//!   large, and none of a body whose `Content-Length` announces more. A
//!   body that cannot be read is the application's to refuse, `400`, and so
//!   is one that has not arrived in time, `408`; neither reaches a handler.
//! - **It speaks HTTP/1.1**, and HTTP/2 on the same port where
//!   [`Protocols`] names it, in plain text, unless it is given a `Tls`: a
//!   proxy in front of the process ends TLS otherwise.
//! - **It bounds its connections**, as [`Connections`] says, whether or not
//!   anyone tuned it: 512 at a time, of which 256 may hold a stream or a
//!   WebSocket. The next one waits for a place, and is accepted once one is
//!   given back; one more stream or WebSocket is answered `503`. A
//!   client has thirty seconds to send a request's head, which is how long a
//!   connection stays idle too, and thirty to send its body; one that reads
//!   nothing of its answer for thirty is let go of. A connection is kept for
//!   five minutes, and for as long as it holds a stream or a WebSocket.
//! - **It listens in more than one place** where it is given a [`Beside`]: the
//!   application on another address, a redirect of plain text to TLS by
//!   [`ToTls`], or an application of its own, such as the health routes alone,
//!   which is answered however many clients the process has.
//! - **It bounds the places of one client** where `lunarlight-native`'s
//!   `PerClient` is set, and leaves it to the proxy in front otherwise. A client is an IPv4 address or a network of
//!   IPv6, and past its bound a connection is closed as it is accepted. Behind
//!   a proxy the application trusts, each request counts for the client the
//!   proxy names, and one more is answered `429`.
//! - **It puts the client beside each request**, a `lunarlight_moth::Peer`:
//!   the address that connected, or, where [`Config`] or `App::trusting`
//!   names the proxies in front of the process, the client they name in the
//!   one header they write. A header from any other address is never read.
//! - **It holds a connection open** for a route of `App::events` or
//!   `App::socket`, so it serves an `App<C, Held>` as it serves any other.
//!   A stream of events is written as its publishers hand it events, on
//!   tokio's timer, with a comment line each heartbeat it is quiet. A
//!   request upgraded to a WebSocket is served on over its connection in
//!   HTTP/1.1: its work reads a message as it asks for one, so a client
//!   that sends faster is held back by the connection's own window; a ping
//!   is answered as it is read, a client silent for `lunarlight_moth::PING`
//!   is pinged and one silent as long again is let go of, and a message
//!   longer than the route takes closes the socket with `1009`.
//! - **It fires the application's scheduled jobs**, those of
//!   `App::schedule`, each at the instants its schedule fires, read on the
//!   machine's wall clock once a minute at least, so that a clock set right
//!   or a machine that slept moves a job by no more than that. Two runs of
//!   one job never overlap, and a run is handed the instant it was due at.
//!   A job of `App::schedule_at` is looked at once it starts, once it ran
//!   and once a minute, and runs at the moment the application names, so
//!   one named sooner meanwhile runs within a minute of it.
//!   `Host` keeps its jobs in `lunarlight-ledger`'s tables, laid out as it
//!   starts, and of the processes that share its database the one that
//!   claims a run there runs it, for the last instant it missed or the
//!   moment named; `Server`, which keeps no database, runs each itself.
//! - **It runs a job an answer or a job wakes**, at the instant its
//!   [`Wake`](lunarlight_moth::Wake) names, as [Wakes](#wakes) says.
//! - **It streams a body** its handler reads, or writes, piece by piece, as
//!   `hyper` has it. A connection past its life is kept until that body
//!   ended, and no longer than the time `Limits::reading` or
//!   `Limits::writing` gives it, whatever its client takes of it. In
//!   HTTP/1.1 an answer still under way then ends its connection, with a
//!   line that says so; in HTTP/2 others share it, and its life ends it.
//! - **It polls the application's queues**, those it consumes through
//!   `lunarlight-moth-queue`'s `AppQueues`, kept in a table of its
//!   database, from a timer: at once again where a poll took a whole
//!   batch, and after a pause otherwise.
//! - **It stops when it is told,** by `SIGTERM` or ctrl-c: no connection is
//!   accepted after, no job or poll begins, and the requests, the jobs and
//!   the poll under way are given the configuration's grace before they are
//!   cut; a stream of events ends, and a WebSocket is closed with `1001`,
//!   which its work hears as it next receives. What the application keeps
//!   to do once it has answered, such as a mail or spans to send, is done
//!   after, for what is left of the grace and five seconds more. The work a
//!   handler leaves through a `Leave` starts as soon as it is left, and each
//!   piece the stop leaves undone is named in the notes and told so, within
//!   five seconds more: a process takes up to its grace and ten seconds to
//!   stop.
//! - **It keeps files below a directory**, through `lunarlight-files-std`,
//!   which follows no link on the way and lands each write whole. Each call
//!   is done on tokio's threads for blocking work, so a disk's wait holds no
//!   thread that answers requests.
//! - **It says what it does** as a `lunarlight_log::Line`, each passed
//!   through a redactor by the core's `host_line`, on the process's
//!   standard error unless it is told where.
//!   A job or a poll that panics ends that run alone, and is noted. The
//!   application's own lines are written where it names a sink with
//!   `App::log`, as each host leaves them: [`Queued`] writes them, as text
//!   or as JSON lines, on a thread of its own, so that an output that takes
//!   them slowly holds no request up.
//! - **It outlives a panic.** A handler that panics is answered `500` by
//!   the application, and no other request of its connection is touched.
//!   What the panic said is written through the application's redactor, in
//!   place of what the standard library writes of it as it is, unless the
//!   application is `App::keeping_panic_hook`. A build with
//!   `panic = "abort"` ends the process instead, its connections with it.
//!
//! # What is here
//!
//! - [`Config`], how a process runs, made in code or read through the `Reader`
//!   of `lunarlight-settings` that reads the application's own settings, so
//!   that one error tells of both; [`Backend`], its database, and
//!   `lunarlight-store`'s
//!   [`Unaddressed`](lunarlight_store::address::Unaddressed), why an address
//!   names none; [`Polling`], how its queues are polled, their messages
//!   claimed as `lunarlight-queue`'s [`Claims`](lunarlight_queue::Claims) says.
//! - [`Connections`], how the connections of its clients are held,
//!   [`Full`], what becomes of one that finds no place,
//!   `lunarlight-native`'s `PerClient`, how many places one may take,
//!   and [`Protocols`], what they may speak; [`trusted_proxies`], the proxies
//!   in front of the process.
//! - [`Host`], the process opened, with what it hands an application:
//!   [`Store`], its database behind the store's `Sql` port, a key-value
//!   store over it, [`HttpEgress`] and [`SocketEgress`], its
//!   [`TableQueue`], [`TokioFiles`], the files below a directory of the
//!   machine, the machine's clock and randomness, and [`TokioTimer`];
//!   and [`HostError`], why it did not open or serve.
//! - [`Server`], a process that opens nothing: it serves a request, a stream,
//!   a WebSocket and a scheduled job as `Host` does, where
//!   [`listen_address`] says or on any other address. It polls the queues it
//!   is handed, in a key-value store or in its memory, and refuses an
//!   application that consumes a queue where it is handed none.
//! - [`Beside`], a listener beside the process's own, [`At`] an address or a
//!   listener there is, and [`ToTls`], where a redirect sends a request on to.
//! - [`Queued`], a sink for the application's lines that writes them on a
//!   thread of its own, and loses those its output does not take in time.
//!
//! # Wakes
//!
//! A handler leaves a job to be run at an instant by putting a
//! [`Wake`](lunarlight_moth::Wake) on its answer, and a job by answering one,
//! as [`Done`](lunarlight_moth::Done) says. Work left through a `Leave` wakes one
//! alike.
//!
//! - **Every instant is kept.** A job woken for two is run at each, the soonest
//!   first, however far off. The clock is read again once a minute while it
//!   waits, as for a schedule.
//! - **One run does what every wake by then asked for.** Those that came while
//!   the job ran are one more run, handed the last of their instants. A job
//!   woken as its schedule or its moment is due runs once, for that.
//! - **An instant that has passed is run at once.** The run is handed the
//!   instant the wake was left at.
//! - **A run that fails is not run again for its wake.** It runs as its
//!   schedule, its moment or another wake says. A job that fails leaves none.
//! - **`Host` holds each wake in its database** before it sends the answer, so
//!   one of the processes that share it runs the job, and no other does. The
//!   process that answered waits for the instant itself, and each finds what
//!   another left as it starts and once a minute: a wake whose process ended is
//!   run within a minute of its instant. One that could not be written is not
//!   run, and a line of the host's says so. A run is claimed as it begins, so one
//!   that is cut as its process ends is not run again, as one of a schedule is
//!   not.
//! - **`Server` keeps its wakes in its memory**, and runs each itself. One whose
//!   instant has not come as the process stops is lost, and named in its notes;
//!   one that crashes names none. A job that must run then names its moment with
//!   `App::schedule_at`, which is asked as the process starts.
//! - **A wake left while the process stops is not run by it**, as no job begins
//!   then: `Host` holds it for the next process.
//!
//! # A bot's session beside it
//!
//! The `gateway` feature, off by default, is the `gateway` module: a
//! Discord bot's session or a Slack app's served to its handler beside the
//! application until the process stops, as `lunarlight-gateway`'s drivers
//! carry them. Discord's is suspended as it stops, and what another session
//! takes it up from is answered; Slack's is ended.
//!
//! # A smaller build
//!
//! The `host` feature is `Host` with its [`Config`], the store, the egress,
//! the files and the queues it opens. It is on by default. A server that
//! opens nothing takes the crate without default features, and builds
//! [`Server`] alone, with neither SQLite, Postgres nor the outgoing clients.
//!
//! With the `problem` feature, which is off by default, a `HostError` explains
//! itself as a `lunarlight_problem::Problem`.
//!
//! # TLS without a proxy
//!
//! The `tls` feature is `Tls`, off by default: a process behind a proxy has
//! its TLS ended there, and builds nothing of it. `Tls::from_files` shows the
//! certificate in a file and reads it again each minute, so one that was
//! renewed is shown with no restart. `Tls::new` takes one the application has
//! from elsewhere, and `Tls::show` puts another in its place. `Server::tls`,
//! `Host::tls` and `Beside::tls` serve over it.
//!
//! A handshake has as long as a request's head, in the place of its
//! connection. HTTP/2 is offered only where [`Protocols`] names it.
//! `Tls::clients` asks each client for a certificate that the application's
//! own authorities signed, which a handler takes as a `ClientCertificate`.
//!
//! # Its place
//!
//! A host crate turns its own request into an `http` crate `Request`, and a
//! `Response` back into its own, and gives the application what its host
//! has.
//!
//! It is the one kind of Moth crate that names a runtime. It stands on
//! `moth-hyper`, what every native host does alike: the connections served
//! by `hyper` over `tokio`, the jobs fired, the queues polled and the stop.
//! Its row in the architecture table lists `http`, `hyper`, `hyper-util`,
//! `tokio` and `tokio-rustls`, the crates that serving is written in.
//!
//! It names `moth`, `moth-hyper`, `moth-queue`, whose consumers it says it
//! runs, `queue`, whose table it polls, and the kit's native adapters,
//! `files-std` among them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(feature = "host")]
mod config;
#[cfg(feature = "host")]
mod files;
#[cfg(feature = "gateway")]
pub mod gateway;
#[cfg(feature = "host")]
mod host;
mod listen;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod proxies;
#[cfg(feature = "host")]
mod store;
#[cfg(test)]
mod testing;
#[cfg(feature = "host")]
mod turns;

#[cfg(feature = "host")]
pub use config::{Backend, Config, Polling};
#[cfg(feature = "host")]
pub use files::TokioFiles;
#[cfg(feature = "host")]
pub use host::{Host, HttpEgress, SocketEgress, TableQueue};
pub use listen::{LISTEN, PORT, listen_address};
pub use lunarlight_moth_hyper::{
    At, Beside, Connections, Full, HostError, Protocols, Queued, Server, ToTls, TokioTimer,
};
#[cfg(feature = "tls")]
pub use lunarlight_moth_hyper::{ClientCertificate, Tls};
pub use proxies::{FORWARDED_HEADER, TRUSTED_PROXIES, trusted_proxies};
#[cfg(feature = "host")]
pub use store::Store;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// what a setting of the server has to be into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
