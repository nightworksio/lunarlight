//! Layer 3, edges: statements an application writes by hand, with typed
//! parameters, and versioned migrations, over the store's `Sql` port, so
//! over every database a host has one for.
//!
//! No query is built for the application: what it asks is the SQL it wrote.
//! It reaches no driver: the program hands it its database through the
//! port.
//!
//! What is here:
//!
//! - [`Database`], which runs a statement over a [`Sql`] and reads its
//!   rows back as types of the application's: [`rows`](Database::rows),
//!   [`optional`](Database::optional), [`one`](Database::one),
//!   [`scalar`](Database::scalar) for one value,
//!   [`change`](Database::change), and [`together`](Database::together)
//!   for statements in one transaction, each a [`Bound`].
//!   A statement another component wrote, such as a queue's, is one of
//!   them as it is.
//! - [`Param`] and [`Params`], the Rust types a statement's values are
//!   bound as, and [`Field`] and [`Row`], those its rows are read as, with
//!   [`SqlError`], why a statement was not run or its rows not read.
//! - [`Named`], a struct of the application's read from a row by the
//!   names of its columns, each through [`Columns`]:
//!   [`rows_named`](Database::rows_named),
//!   [`optional_named`](Database::optional_named) and
//!   [`one_named`](Database::one_named).
//! - [`Offset`] and [`Keyset`], a page of a statement's rows by its
//!   number and by a signed cursor, answered as a [`Page`] and a
//!   [`Slice`], with [`CursorError`].
//! - [`Factory`], which makes the rows of a test from one description of
//!   a row, each value fixed, set by the test or made by a [`Draw`] from
//!   the `Random` port, and inserts them, with [`SeedError`].
//! - [`Migration`] and [`Migrations`], the versioned migrations an
//!   application carries, each with the [`checksum`] of its text, read
//!   from files embedded by [`migrations!`], with [`SetError`].
//! - [`Migrator`], which runs them under a lease, once, however many
//!   copies of the application start together, records them in a table of
//!   its own, and says where each stands; with [`Ddl`], [`Repair`],
//!   [`State`], [`Entry`], [`Migrated`], [`Applied`] and
//!   [`MigrationError`].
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
//! # Rows by the names of their columns
//!
//! A tuple reads a row by the order of its columns. A struct reads one by
//! their names, a line for each field, written by hand:
//!
//! ```
//! use lunarlight_sql::{Columns, Named, SqlError};
//!
//! struct Note {
//!     id: i64,
//!     owner: String,
//!     rank: Option<i32>,
//! }
//!
//! impl Named for Note {
//!     fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
//!         Ok(Self {
//!             id: columns.get("id")?,
//!             owner: columns.get("owner")?,
//!             rank: columns.get("rank")?,
//!         })
//!     }
//! }
//! ```
//!
//! The database is asked what it calls the columns of the rows it
//! answers, and a row is read by those names: the name a column is written
//! as, `id` of `notes.id`, the one it is given with `AS`, and each column
//! of a `*` by its own. So the order a statement lists its columns in is
//! none a struct depends on.
//!
//! Those lines are all a derive of `Named` writes, and this crate brings
//! none: a struct is read through public API alone.
//!
//! A name is compared whatever the case of its letters. An expression
//! given no name is called what each database likes, so one a field reads
//! is given a name with `AS`.
//!
//! Two columns of one name, as the `id` of each table of a join, are
//! refused where a field asks for that name, and read past where none
//! does. A field that names no column of the row, a `NULL` read as a type
//! that is no `Option`, and a value of another kind are each refused by
//! the column's name, and never by what it holds.
//!
//! # Pages
//!
//! A statement that pages is the application's, as every statement is,
//! and what it is bound with and answered as is here.
//!
//! - **By a page's number.** [`Offset`] holds a page's number and size to
//!   bounds, and gives what a `LIMIT $1 OFFSET $2` is bound with. Its
//!   [`Page`] carries the rows, the number, the size, a total where one
//!   was counted, and whether more follow.
//! - **By a cursor.** [`Keyset`] pages a query ordered by columns that
//!   together are unique, from where the page before ended. Its
//!   [`Slice`] carries the rows and the cursor of the next page.
//!
//! Each binds the `LIMIT` to one row more than a page holds, and reads
//! that row as more to follow, so no page needs a count of all rows.
//!
//! A cursor is the values the last row is ordered by and an HMAC-SHA256
//! of them under the application's key and the name of the query, in
//! base64url: a client can neither make nor change one, and one made for
//! another query is refused, each as a [`CursorError`]. It is signed and
//! not sealed: whoever holds one can read the values it orders by.
//!
//! A `Page` and a `Slice` are written as JSON through `serde`, as a
//! handler's answer is, and [`page_schema!`] and [`slice_schema!`] are
//! their JSON Schemas for a contract, by the name of the item's type.
//!
//! # Rows for a test
//!
//! A [`Factory`] holds the `INSERT` the application wrote and, for each
//! of its parameters in order, a name and what makes its value: the same
//! in every row, or made for each from the row's number and bytes drawn
//! through the `Random` port. A test says only the values it cares about,
//! by [`Factory::set`], and a name the factory has no column of is
//! refused, so a misspelt one is not passed over.
//!
//! A seeded source makes the same rows in every run. The rows are made
//! before anything is sent, and sent in one transaction, so a factory
//! serves a scripted database with no runtime as it serves SQLite in
//! memory.
//!
//! # Migrations
//!
//! A migration is a version, a name, and a text of statements, each ended by a
//! `;`. A program carries them as files named for both, as `0001_notes.sql`,
//! embedded as it is built. Each list has a history, its name, so that the
//! application and each part of it with tables of its own keep their lists side
//! by side in one database.
//!
//! `Histories` holds them, and refuses a second list of one history, which
//! would be run over the same record.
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
//! The record is the table `lunarlight_sql_migrations`, whose own layout
//! the store records under the history `lunarlight-sql`. A run reads no
//! other, so a database whose record is a table of another name has it
//! renamed before a program runs, and no migration is run twice:
//!
//! ```text
//! ALTER TABLE <the record> RENAME TO lunarlight_sql_migrations;
//! UPDATE lunarlight_migrations SET history = 'lunarlight-sql'
//!     WHERE history = '<the record's>';
//! ```
//!
//! A migration that fails is rolled back with its record where the database
//! rolls back a change of its layout, as Postgres and SQLite do. The error's
//! `Kept` says what is known of it: nothing was kept, it is begun, or, where
//! the record could not be read after, it is not known.
//!
//! A runner told that its database keeps such a change, by [`Ddl::Kept`],
//! records a migration as begun before it runs it, and one that fails
//! stops every run until someone has looked at what it left and repaired
//! it.
//!
//! Such a record says that a migration was begun, and not whether its runner
//! stopped or is running it still. A runner renews its lease between two
//! migrations and not while one runs, so the leases it is given live longer
//! than the longest migration: past a lease that lapsed another runner finds
//! the migration begun and says so, and it is repaired only once no runner
//! runs it.
//!
//! One repaired as undone while its runner goes on runs to its end with no
//! record of it, and that runner says so, as [`MigrationError::Moved`]: what it
//! changed is taken back before the migrations run again.
//!
//! What runs migrations is the program: as it starts, before it serves,
//! and from a command an operator types. Both call [`Migrator::run`],
//! whose future is `Send`, as a port's is, on a clone of one runner, so the
//! runner is written once.
//!
//! With the `problem` feature, which is off by default, each error explains
//! itself as a `lunarlight_problem::Problem` under the application's code,
//! its own sentence the detail, and a fault of the database as the store
//! explains it.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod database;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod migration;
mod migrator;
mod named;
mod page;
#[cfg(feature = "problem")]
mod problem;
mod seed;
mod value;

pub use database::{Bound, Database, SqlError};
pub use migration::{Histories, Migration, Migrations, SetError, checksum};
pub use migrator::{Applied, Ddl, Entry, Kept, Migrated, MigrationError, Migrator, Repair, State};
pub use named::{Columns, Named};
pub use page::{CursorError, Keyset, MOST_CURSOR, Offset, Page, Slice};
pub use seed::{Draw, Factory, SeedError};
pub use value::{Field, Param, Params, Row};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_store::{Answer, Dialect, Sql, Value};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a statement, a page, a factory or a migration did not do as asked into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
