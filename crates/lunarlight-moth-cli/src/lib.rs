//! Moth's commands: the same application built as a command-line program,
//! for migrations, administration and a tool's own commands.
//!
//! It is a tool that drives an application, so it stands on the hosts'
//! line: it names `moth`, the components and the feature crates whose
//! commands it runs, the migrations of `moth-sql` among them.
//!
//! It is a core crate all the same, so it builds for both wasm32 targets
//! and reaches no runtime: it reads the arguments it is handed, and answers
//! what it has to say as text, which the application's `main` writes.
//!
//! The outside crates its row in the architecture table lists are `clap`,
//! which reads the command line, and `jiff`, which reads the instant a job
//! is run for. What it writes, a project to start from, goes through the
//! files port.
//!
//! ```
//! use std::task::Poll;
//!
//! use lunarlight_moth::App;
//! use lunarlight_moth_cli::{Cli, clap};
//! use lunarlight_testkit::StoppedClock;
//!
//! async fn hello() -> &'static str {
//!     "hello"
//! }
//!
//! let app = App::new(()).get("/hello", hello)?;
//! let greet = clap::Command::new("greet")
//!     .about("Greets someone")
//!     .arg(clap::Arg::new("who").required(true));
//! let cli = Cli::new("notes", app, StoppedClock::default()).command(greet, |_, matches| async move {
//!     let who = matches.try_get_one::<String>("who")?.cloned().unwrap_or_default();
//!     Ok::<_, clap::parser::MatchesError>(format!("hello, {who}"))
//! })?;
//!
//! let Poll::Ready(outcome) = lunarlight_port::poll_once(cli.run(["notes", "greet", "Ada"])) else {
//!     return Err("a command that answers at once answers when it is first polled".into());
//! };
//! assert_eq!(outcome.code(), 0);
//! assert_eq!(outcome.out(), "hello, Ada\n");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # A program
//!
//! An application's `main` builds its context from what its host hands out,
//! builds the application over it, and hands both to a [`Cli`], with the
//! host's serving, [`Cli::serve`], and each command of its own,
//! [`Cli::command`].
//!
//! The migrations it runs are those the application keeps: each list given
//! once, with its runner, to `moth-sql`'s `AppSql::migrate`, and each step
//! before them to `AppSql::before_migrations`, which its start and the
//! program's commands both read.
//!
//! It then runs the command the program's arguments name, writes what it
//! came to, and ends with its code.
//!
//! On a native process, whose migrations run as it starts and from `notes
//! migrate run` alike, through one runner over the host's database and the
//! leases in its `lunarlight_kv`:
//!
//! ```text
//! let host = Host::open(Config::from_secrets(&EnvSecrets::from_env()).await?).await?;
//! let migrations = migrations!("notes", "migrations", ["0001_notes.sql"])?;
//! let leases = Leases::new(host.kv("leases"), host.clock(), vec!["migrations".to_owned()], LIFETIME)?;
//! let kv = host.kv("leases");
//! let app = App::new(Context { store: host.store() })
//!     .before_migrations("leases", move || {
//!         let kv = kv.clone();
//!         async move { kv.lay_out().await }
//!     })
//!     .migrate(Migrator::new(host.store(), leases, host.timer(), "notes-1"), migrations)?
//!     .get("/health", health)?;
//! let outcome = Cli::new("notes", app, host.clock())
//!     .serve(move |app| host.serve(app))
//!     .run(std::env::args_os())
//!     .await;
//! std::io::stdout().write_all(outcome.out().as_bytes())?;
//! std::io::stderr().write_all(outcome.err().as_bytes())?;
//! Ok(ExitCode::from(outcome.code()))
//! ```
//!
//! # The commands
//!
//! Each is offered where the program has something for it to act on, and
//! each name is the program's whether it is offered or not, so that no
//! command of the application's takes one ([`RESERVED`]):
//!
//! - `serve`: the application handed to the host's serving, which starts
//!   it and serves it until the process is told to stop. A program that
//!   serves serves where it is named no command.
//! - `routes`: each route, its method and its path template, and last the
//!   application's fallback, where it has one.
//! - `jobs` and `job NAME [--at INSTANT]`: each scheduled job with the next
//!   instant it is due at; and the application started and one job run
//!   once, for the instant given in RFC 3339 or for the clock's now.
//! - `letters list`, `letters again QUEUE ID` or `--all`, and `letters
//!   forget QUEUE ID --yes`, where the application says where its messages
//!   set aside are, with `moth-queue`'s `AppQueues::keep_letters`: each
//!   with why it was set aside, tried or sent again, and let go of, without
//!   starting it. A message's text is shown with `--text` alone, through
//!   the redactor, and nothing is let go of without `--yes`. With the
//!   `queue` feature, on by default.
//! - `migrate run`, `migrate status` and `migrate repair VERSION --undone`
//!   or `--done`, each with `--history` to name one list, where the
//!   application keeps lists of `moth-sql`'s migrations: run, read and
//!   repaired through the runner that runs them as the application starts,
//!   after the steps before them, without starting it. A run that stops
//!   says, before why, the migrations it ran of that list, which are kept.
//!   With the `sql` feature, on by default.
//! - Each command of the application's own: the application started, and
//!   the command handed its context and what `clap` read of its arguments.
//!
//! A command that does what it was asked ends with `0`, and says its answer
//! on the standard output.
//!
//! One that failed ends with `1`, and says why on the standard error, the
//! words of the error and of each beneath it, which may quote what it
//! connected to, through a redactor: the application's, given with
//! [`Cli::redactor`], or one of the rules that ship.
//!
//! A command line that is not one of the program's ends with `2`, as `clap`
//! says it.
//!
//! # A project to start from
//!
//! [`moth`] is a program of its own, which stands before any application:
//! its one command, `new NAME [--host HOST]`, writes a small, complete
//! project into a directory named for it, through the files port.
//!
//! The project is an API that keeps notes: a group of routes behind a
//! middleware, a body held to its type, notes kept in a key-value store, a
//! test that asks the application with no server, and the contract its
//! clients are held to.
//!
//! `--host` names what serves it: `tokio`, a native process, the default;
//! `workers`; `spin`; `lambda`; or `fastly`. The application is the same
//! file on each, and the host's glue and the files it deploys from are
//! written beside it.
//!
//! The name is the project's directory and its crate at once, so it is one
//! both take on every platform, as [`Starter::new`] says. A directory of
//! that name that holds something is left as it is, and every file is
//! written below the project's own.
//!
//! The crate's example `moth` is that program over the directory it is run
//! in, as `cargo install --example moth` installs it.
//!
//! # What is here
//!
//! - [`Cli`], the program, and [`Outcome`], what a command came to.
//! - [`CommandError`], why a command cannot be added, and [`RESERVED`],
//!   the names of the program's own commands.
//! - [`moth`], the program that starts a project; [`Starter`], the project
//!   it writes, for a [`StarterHost`]; [`StarterError`], why one is not
//!   written; and [`MOST_NAME_BYTES`], the longest name one takes.
//! - [`clap`], re-exported, whose `Command` an application writes its own
//!   commands with and whose `ArgMatches` it reads them from.
//!
//! With the `problem` feature, on by default as Moth's core has it, a
//! [`CommandError`] and a [`StarterError`] each explain themselves as a
//! `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod cli;
mod error;
#[cfg(feature = "queue")]
mod letters;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod outcome;
#[cfg(feature = "problem")]
mod problem;
#[cfg(feature = "sql")]
mod sql;
mod starter;

/// The reader of the command line, whose `Command` an application writes
/// its own commands with, and whose `ArgMatches` it reads them from: the
/// one this crate reads them with.
pub use clap;
pub use cli::Cli;
pub use error::{CommandError, RESERVED};
pub use outcome::Outcome;
pub use starter::{MOST_NAME_BYTES, Starter, StarterError, StarterHost, moth};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application says in
/// its reader's language why a command is not added, or a project not written.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
