//! Moth's SQL: statements an application writes by hand, with typed
//! parameters, and versioned migrations, over the store's `Sql` port, so
//! over every database a host has one for.
//!
//! No query is built for the application: what it asks is the SQL it wrote.
//!
//! A feature crate is a part an application may leave out, so it names
//! Moth's core, whose application it adds its migrations to, the
//! components, and no other crate of Moth, builds for both wasm32 targets,
//! and reaches no runtime and no driver; each host hands it its database
//! through the port.
//!
//! Its row in the architecture table lists no outside crate.
//!
//! What is here:
//!
//! - [`Database`], which runs a statement over a [`Sql`] and reads its
//!   rows back as types of the application's: [`rows`](Database::rows),
//!   [`optional`](Database::optional), [`one`](Database::one),
//!   [`change`](Database::change), and [`together`](Database::together)
//!   for statements in one transaction, each a [`Bound`].
//! - [`Param`] and [`Params`], the Rust types a statement's values are
//!   bound as, and [`Field`] and [`Row`], those its rows are read as, with
//!   [`SqlError`], why a statement was not run or its rows not read.
//! - [`Migration`] and [`Migrations`], the versioned migrations an
//!   application carries, each with the [`checksum`] of its text, read
//!   from files embedded by [`migrations!`], with [`SetError`].
//! - [`Migrator`], which runs them under a lease, once, however many
//!   copies of the application start together, records them in a table of
//!   its own, and says where each stands; with [`Ddl`], [`Repair`],
//!   [`State`], [`Entry`], [`Migrated`], [`Applied`] and
//!   [`MigrationError`].
//! - [`AppSql`], through which a Moth application runs its migrations as
//!   it starts, `app.migrate(migrator, migrations)`, after the steps they
//!   need, `app.before_migrations(name, work)`, and keeps both as its
//!   [`Migrating`]: each [`Step`], and each list with its runner, a
//!   [`Listed`], which a program's commands run, read and repair.
//!
//! # One text for every dialect
//!
//! A statement names its parameters `$1`, `$2` and on, as Postgres does,
//! whatever the database: SQLite, Cloudflare D1 and Spin's SQLite are
//! handed them as `?1`, `?2`.
//!
//! A `$` in a string, a quoted name, a comment or a body between dollar
//! quotes is text. Each value is given for a parameter the statement names
//! and each parameter it names has a value, or the statement is refused
//! before it is sent, so a statement is refused alike on every host.
//!
//! Whatever else of the SQL differs between the dialects is the
//! application's to write so that both read it, or to write twice by
//! [`Database::dialect`].
//!
//! # Migrations
//!
//! A migration is a version, a name, and a text of statements, each ended
//! by a `;`. A program carries them as files named for both, as
//! `0001_notes.sql`, embedded as it is built. Each list has a history, its
//! name, so that the application and each part of it with tables of its
//! own keep their lists side by side in one database.
//!
//! A run takes the list's lease, reads the record, and runs each migration
//! that has not run, in the order of their versions, each in a
//! transaction of its own that records it. It refuses to run any where:
//!
//! - one that ran was changed, which its checksum, a SHA-256, tells and
//!   its name says;
//! - one ran that the program does not list;
//! - one that has not run is below one that has, unless the runner is told
//!   to run such a one, by [`Migrator::out_of_order`], with the others in
//!   the order of their versions;
//! - one begins or ends a transaction of its own, which would end the one
//!   it runs in.
//!
//! A migration that fails is rolled back with its record where the
//! database rolls back a change of its layout, as Postgres and SQLite do.
//!
//! A runner told that its database keeps such a change, by [`Ddl::Kept`],
//! records a migration as begun before it runs it, and one that fails
//! stops every run until someone has looked at what it left and repaired
//! it.
//!
//! What runs migrations is the program: as it starts, before it serves,
//! through [`AppSql::migrate`], and from a command an operator types, which
//! reads the lists the application keeps. Both call [`Migrator::run`],
//! whose future is `Send`, as a port's is, on a clone of the one runner the
//! application was given, so the runner and the steps before it are
//! written once.
//!
//! With the `problem` feature, on by default as Moth's core has it, each
//! error explains itself as a `lunarlight_problem::Problem` under the
//! application's code, its own sentence the detail, and a fault of the
//! database as the store explains it.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod app;
mod database;
mod migration;
mod migrator;
#[cfg(feature = "problem")]
mod problem;
mod value;

pub use app::{AppSql, Listed, Migrating, Step};
pub use database::{Bound, Database, SqlError};
pub use lunarlight_store::{Answer, Dialect, Sql, Value};
pub use migration::{Migration, Migrations, SetError, checksum};
pub use migrator::{Applied, Ddl, Entry, Migrated, MigrationError, Migrator, Repair, State};
pub use value::{Field, Param, Params, Row};
