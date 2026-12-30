//! Moth's SQL: an application's migrations, run as it starts, before it
//! serves, and kept in it for a command.
//!
//! The SQL itself is a component, `lunarlight-sql`, which a program takes
//! with no crate of Moth: a statement with typed parameters and the rows it
//! answers, a page of them, the rows of a test, a list of migrations and
//! the runner it runs through. An application names it for each of those,
//! and this crate for its migrations' place in its start.
//!
//! What is here:
//!
//! - [`AppSql`], through which an application runs its migrations as it
//!   starts, `app.migrate(migrator, migrations)`, after the steps they
//!   need, `app.before_migrations(name, work)`.
//! - With the `remote` feature, off by default, [`AppRemoteSql`], through which
//!   the host that holds the application's database answers its other
//!   hosts, `app.answer_remote_sql(template, server)`: a `POST` of the
//!   template handed to a `lunarlight_store::remote::Server`, which signs
//!   what it answers.
//! - [`Migrating`], both as the application keeps them: each [`Step`], and
//!   each list with its runner, a [`Listed`], which a program's commands
//!   run, read and repair.
//!
//! What runs migrations is the program: as it starts, before it serves,
//! and from a command an operator types, which reads the lists the
//! application keeps. Both run a clone of the one runner the application
//! was given, so the runner and the steps before it are written once.
//!
//! A feature crate is a part an application may leave out, so it names no
//! other feature crate, builds for both wasm32 targets, and reaches no
//! runtime and no driver. This one names Moth's core, whose application it
//! adds its migrations to, the engine, and the ports a runner is made of.
//! Its row in the architecture table lists `http` alone, the status of an
//! answer the remote route cannot send.
//!
//! With the `problem` feature, on by default as Moth's core has it, each
//! error of the engine explains itself as a `lunarlight_problem::Problem`
//! under the application's code.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod app;
#[cfg(feature = "remote")]
mod remote;

pub use app::{AppSql, Listed, Migrating, Step};
#[cfg(feature = "remote")]
pub use remote::AppRemoteSql;
