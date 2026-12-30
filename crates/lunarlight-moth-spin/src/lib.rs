//! Moth on Spin: an application answers the requests of Spin's HTTP
//! trigger, runs its scheduled jobs and its queues' consumers from Spin's
//! cron trigger, and keeps its state in Spin's SQLite or in a Postgres
//! server Spin reaches, as its configuration says.
//!
//! A host crate turns its own request into an `http` crate `Request`, and a
//! `Response` back into its own, and gives the application what its host
//! has. This one is built for `wasm32-wasip2`, where a Spin component runs,
//! over `wasi:http` through `wasip2` and over the world of Spin's cron
//! trigger through `wit-bindgen`, as the kit's Spin adapters are. Its row in
//! the architecture table lists `http`, `wasip2` and `wit-bindgen`.
//!
//! Spin is a host of `wasi:http` with more of its own: a request is answered
//! as every host of components answers one, through
//! `lunarlight-moth-wasi-http`, and its triggers, its databases and its
//! stores are given beside it.
//!
//! # A component
//!
//! A component is a function that says how it is run, one that builds the
//! application over its `Host`, and [`export!`] of the two, which exports
//! both of its entries:
//!
//! ```ignore
//! use lunarlight_moth::{App, RouteError};
//! use lunarlight_moth_spin::{Config, Host};
//! use lunarlight_secret::EnvSecrets;
//! use lunarlight_settings::Error;
//!
//! async fn config() -> Result<Config, Error> {
//!     Config::from_secrets(&EnvSecrets::from_env()).await
//! }
//!
//! fn app(host: &Host) -> Result<App<()>, RouteError> {
//!     App::new(()).log(host.log()).get("/hello", || async { "hello" })
//! }
//!
//! lunarlight_moth_spin::export!(app, config);
//! ```
//!
//! Spin makes a new instance of a component for each request and each tick,
//! so the function runs, and the application starts, each time: a start
//! step is cheap once it has run, as a migration that has run is one read.
//!
//! The host draws request ids from the machine's randomness.
//!
//! A component whose application could not be built or started answers
//! `503`, as `lunarlight_moth::Unserved` says, and writes why to its
//! standard error, which Spin keeps in its log; each line passes through
//! the application's redactor first, or one of the rules that ship where
//! there is no application.
//!
//! Its lines, and the application's through `Host::log`, are JSON lines, an
//! object each, for whatever gathers Spin's log to read their fields.
//!
//! A request's body is read as `lunarlight_moth::App::taken` reads one:
//! no further than one byte past the application's body limit, and not at
//! all where its `Content-Length` announces more, so that the application
//! refuses it `413` without the host holding it whole. One that breaks off
//! is the application's to refuse, as `lunarlight_moth::Refusal::Broken`.
//!
//! One that has not arrived in the time of `Limits::reading`, five minutes
//! unless you say, is refused as late, whether its client sends nothing more
//! or a byte at a time.
//!
//! A body its handler takes as a `BodyStream` is asked of the host a piece
//! at a time, and an answer of an `AnswerStream` is written to it so. Each
//! call waits in the host, and no longer than the time of `Limits::reading`
//! or of `Limits::writing` leaves it. An answer held whole is given up on by
//! the second as well, so a client that reads nothing holds no instance.
//!
//! Once its answer is sent, and once a tick has run, the component does the
//! work the application does once it has answered, through
//! `lunarlight_moth::App::afterwards`, as all that is held: the instance
//! ends when the entry returns, so nothing is kept for the next.
//!
//! A panic traps, as WebAssembly unwinds nothing: the instance ends, the
//! application answers nothing, and Spin answers the request `500` with a
//! body of its own. What the panic said is a line on the standard error
//! first, through the application's redactor, unless it is
//! `App::keeping_panic_hook`. Every other request has an instance of its
//! own, and is not touched.
//!
//! As an instance ends with its request, it holds no connection: no stream
//! of events is written after the answer, as nothing in the instance is left
//! to publish to it, and `wasi:http` upgrades no request to a WebSocket.
//!
//! The function [`export!`] is handed answers an `App<C>`, which holds
//! none, so an application with a route of `App::events` or `App::socket`,
//! an `App<C, Held>`, fails to build as a component, as it is compiled, and
//! not at its first request.
//!
//! # What the host hands the application
//!
//! `Host`, which exists only on `wasm32-wasip2`, holds the component's
//! configuration and hands over:
//!
//! - `sql`, the database, Spin's SQLite or a Postgres server, as
//!   `lunarlight-store-spin` reaches each;
//! - `queue`, the queue the application sends to, a table of that
//!   database, as `lunarlight-queue`'s `SqlQueue` keeps one;
//! - `kv_queue`, a queue in a key-value store of Spin's in its place, for a
//!   component with no database, as `lunarlight-queue`'s `KvQueue` keeps one;
//! - `egress`, outbound HTTP through `lunarlight-egress-wasi`,
//!   which Spin sends only to the hosts the manifest names under
//!   `allowed_outbound_hosts`;
//! - `kv`, a key-value store of Spin's, through
//!   `lunarlight-store-spin`;
//! - `files`, the kit's files port in a bucket of S3's or of a service
//!   that speaks its API, through `lunarlight-files-s3` over a client of
//!   `egress`: Spin has no store of files a component keeps;
//! - `clock`, `random` and `log`.
//!
//! # Its configuration
//!
//! The host reads no environment. It is handed a [`Config`] by the second
//! function [`export!`] names, before it opens anything, and a component
//! whose function answers none is not run.
//!
//! [`Config::from_secrets`] reads `lunarlight-store`'s
//! [`DATABASE_URL`](lunarlight_store::address::DATABASE_URL) from the secrets
//! it is handed, a component's environment through `lunarlight-secret`'s
//! `EnvSecrets` say: `postgres://…` or `postgresql://…` is a Postgres server,
//! and `sqlite:` and a label one of Spin's SQLite databases, whose own is
//! `sqlite:default`. An address that is not set is refused, by its name.
//!
//! [`Config::read`] asks for it through the `Reader` of `lunarlight-settings`
//! that reads the application's own settings, so that one error tells of
//! both.
//!
//! A component's variables, which `spin.toml` names and a vault may keep, are
//! `Variables`, secrets as the environment's are: `Reader::new(&Variables)`
//! reads the component's settings and the application's from them. The setting
//! `DATABASE_URL` is the variable `database_url`, as Spin names one in lower
//! case, and a setting whose name no variable has is told with the rest.
//!
//! An application that keeps its state in one database wherever it runs
//! names it with [`Config::new`]. Either way the function sets what else it
//! knows: how long SQLite is waited for, the certificate authority of its
//! own Postgres server, and how its queues are polled.
//!
//! # Its scheduled jobs and its queues
//!
//! Spin has no timer a component keeps and no queue of its own. Its cron
//! trigger calls the component on the schedule the manifest gives it, on
//! every instance of Spin that runs it:
//!
//! ```toml
//! [[trigger.cron]]
//! component = "app"
//! cron_expression = "0 * * * * *"
//! ```
//!
//! Each tick runs every job the application added with `App::schedule`
//! whose schedule fired since it last ran, then polls the queues it
//! consumes, which `lunarlight-moth-queue`'s `queue` adds.
//!
//! Which job is due is kept in a table of the database, `lunarlight_cron`,
//! by `lunarlight-ledger`, so that of the instances that tick at once one
//! runs each job.
//!
//! A job that fell behind runs once, for the last instant it missed; a job
//! the table does not know yet runs from its next instant on.
//!
//! A job of a moment, `App::schedule_at`, is looked at by each tick, and
//! runs for its moment once the application names it as come, once a tick
//! at most across the instances.
//!
//! A job an answer or a job wakes, a [`Wake`](lunarlight_moth::Wake), is held
//! in the database before the answer is sent, in `lunarlight-ledger`'s table
//! `lunarlight_wakes`, and runs at the first tick at or after its instant, once
//! however many instances tick. The component waits for no instant itself, so a
//! wake is as late as the trigger is rare.
//!
//! Those that have come are one run, handed the last of their instants; one due
//! with its schedule or its moment runs once, for that. A run that fails is not
//! run again for its wake, and a wake of a component with no cron trigger is
//! never run. Work left through a `Leave` wakes one alike.
//!
//! A queue is the table `lunarlight_queue`, which each tick polls a batch
//! at a time, again while a whole batch was due, as many rounds as
//! [`Polling`] allows, and which the application's start makes where it
//! consumes a queue or was handed one. A component handed a `kv_queue` has
//! that polled in its place, and both where it was handed both.
//!
//! The tick answers the trigger with what broke, each by its name alone.
//!
//! A job runs no more often than the trigger ticks, so the trigger's
//! schedule is at least as frequent as the most frequent job's: each
//! minute, at its first second, as above, for jobs of `lunarlight-schedule`,
//! whose finest field is the minute.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod config;

pub use config::{Backend, Config, Polling};

// What the component's entries are made of, which compiles for a component
// and for the tests, which run them off it.
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod cron;
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod head;
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod start;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(test)]
mod testing;
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod variables;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod host;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod spin_variables;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use component::{scheduled, serve};
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use host::{Host, HostKvQueue, HostQueue, HostSql};
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use spin_variables::Variables;

/// What [`export!`] names, which is no part of the crate's API.
#[cfg(all(target_os = "wasi", target_env = "p2"))]
#[doc(hidden)]
pub mod __private {
    pub use wasip2;

    /// The world of Spin's cron trigger, whose one export is bound as a
    /// function that answers before it returns, as every call of the
    /// component's does.
    pub mod cron {
        wit_bindgen::generate!({
            world: "spin-cron",
            path: "wit",
            sync: true,
            pub_export_macro: true,
        });
    }
}

/// Exports a Spin component whose application `build` makes over its
/// `Host`: its HTTP handler, which `serve`s each request, and its cron
/// handler, which runs each tick as `scheduled` says.
///
/// `build` is a function of a `&Host` that answers the application, or an
/// error whose `Display` says why there is none. `configure` is a function
/// of nothing whose future answers the [`Config`] the host is opened with, or
/// an error whose `Display` says why there is none, naming what it was
/// not told and quoting none of it. Off `wasm32-wasip2` it is nothing, so a
/// crate that is a component also builds, and is tested, natively.
#[macro_export]
macro_rules! export {
    ($build:path, $configure:path) => {
        #[cfg(all(target_os = "wasi", target_env = "p2"))]
        const _: () = {
            use $crate::__private::cron::spin::cron::cron_types::{Error, Metadata};
            use $crate::__private::wasip2::exports::http::incoming_handler::{
                Guest, IncomingRequest, ResponseOutparam,
            };

            struct Component;

            impl Guest for Component {
                fn handle(request: IncomingRequest, out: ResponseOutparam) {
                    $crate::serve($configure, $build, &request, out);
                }
            }

            impl $crate::__private::cron::Guest for Component {
                fn handle_cron_event(_: Metadata) -> ::core::result::Result<(), Error> {
                    $crate::scheduled($configure, $build).map_err(Error::Other)
                }
            }

            $crate::__private::wasip2::http::proxy::export!(Component);
    $crate::__private::cron::export!(Component with_types_in $crate::__private::cron);
        };
    };
}

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// what a setting of the component has to be into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
