//! Layer 3, edges, runtime adapter: the key-value port over the key-value store
//! Spin gives a component, and the SQL port over its SQLite and over a Postgres
//! server it reaches.
//!
//! # The key-value port
//!
//! ## Which store it is for
//!
//! **Spin's built-in store**: the SQLite store a component has as `default`
//! unless the runtime configuration says otherwise.
//!
//! There, of several writers that expect the same, one wins, whether they
//! make a key that never was, make one again that was deleted, replace a
//! value or delete it.
//!
//! A read there sees every write that was answered before it, so a [`SpinKv`]
//! over it is [`Current`](lunarlight_store::Current). That is read in the source of Spin 4.4.0, whose
//! documentation promises nothing of it, and is to be read again for another
//! version.
//!
//! `tests/component.rs` runs the suite of every key-value store in Spin
//! 4.4.0 over that store, lets several requests at once do each of the
//! four, and fails where one of those races has other than one winner.
//!
//! **Not the stores Spin has over Redis, Azure Cosmos DB and AWS
//! `DynamoDB`.** The cell of a key is made by the host's count, and is read
//! back as the eight bytes the built-in store keeps a count as.
//!
//! A store that keeps a count another way makes no key: the first write of
//! each is refused, as
//! [`FailedKind::Refused`](lunarlight_store::FailedKind::Refused), and
//! nothing is written without protection.
//!
//! By the source of Spin 4.4.0 the one over Redis keeps a count as text.
//! None of the three is run by the tests of this crate.
//!
//! ## How keys are paged
//!
//! The host answers the name of every row at once, in no order it promises. So a
//! page of the keys under a prefix is cut from the names, in the order of the keys'
//! parts, each compared byte by byte, and the cells of its own keys and of one past
//! them are read.
//!
//! A deleted key keeps its cell, which is read and passed over: it takes no place on
//! the page, and a page is full while there are keys left.
//!
//! ## How a write is made
//!
//! A key is two rows. Its **cell**, under the name of the key, is eight bytes: the
//! versionstamp of its value, or zeros where it has none. Its **value** is a row of
//! its own, whose name ends with that versionstamp.
//!
//! - **A write is a swap of the cell.** The value is written to a new row first,
//!   which nothing reads yet. Then the cell is written with the host's
//!   compare-and-swap, which writes only where the cell still holds what was read.
//!   Of the writers that read one cell, one swaps it.
//! - **A cell is made by the host's count.** The built-in store holds a row to what
//!   was read only where there was a row: one that was absent is written whatever is
//!   there by then. So no cell is written through a read of no row. The host's
//!   `increment`, by zero, is its one call that makes a row only where there is
//!   none, and the cell is swapped after it.
//! - **A cell is eight bytes whenever it is there.** In Spin 4.4.0 the built-in
//!   store fails a count at a row of another length, in words of its own. So a value
//!   is never under the name of a key, and a row that something else wrote there is
//!   refused, in the store's words, before the host is asked to count. **Give this
//!   crate a store of its own**: what writes rows under the names of its keys while
//!   it runs can still fail a write with the host's words.
//!
//! Spin starts a component for each request, and several run at once. Within one of
//! them no call comes between two others.
//!
//! ## What is here
//!
//! [`SpinKv`] is the store, over anything that has a [`Bucket`]. `Spin`, which
//! exists only on `wasm32-wasip2`, is a store of the host's, here with the host's
//! generator, which `lunarlight-rand` has with its `system` feature:
//!
//! ```ignore
//! let store = Spin::open("default")?;
//! let kv = SpinKv::new(store, SystemRandom);
//! ```
//!
//! `Spin` asks the host through `wasi:keyvalue@0.2.0-draft2`, its `store` and its
//! `atomics`, which Spin has beside a `key-value` interface of its own. That one
//! has no write that depends on what was read and no count, so nothing here calls
//! it. `wit/` describes the calls that are made.
//!
//! ## What else is different about this store
//!
//! - **A versionstamp is eight random bytes**, which is what a cell holds. One key
//!   is written some billions of times before a versionstamp it had is as likely as
//!   not to come again.
//! - **A deleted key keeps its cell for ever.** The host has no delete that names
//!   what it deletes, and a cell is made once.
//! - **A write is three to five calls of the host, and a read is two.** A component
//!   that is stopped between the calls of a write may leave the row of a value that
//!   nothing reads. What a key holds is not changed by it, and [`sweep`](SpinKv::sweep), run
//!   on the application's schedule, deletes such a row once two sweeps found no cell
//!   names it. It keeps what it found in a row `=unnamed` between them.
//! - **A list reads the whole store's names.** The host has no list under a prefix,
//!   so [`list`](lunarlight_store::Kv::list) asks for every name, and then reads
//!   each key under the prefix by itself, deleted keys among them.
//! - **What reads the store without this crate** finds the cells and the rows of the
//!   values. A row under a name that is no key's is left alone.
//!
//! # The SQL port over SQLite
//!
//! [`SpinSql`] is a [`Sql`](lunarlight_store::Sql) over anything that has a
//! [`Database`]. `SpinSqlite`, which exists only on `wasm32-wasip2`, is a
//! database of the host's, which a component's manifest names under
//! `sqlite_databases`:
//!
//! ```ignore
//! let sql = SpinSql::new(SpinSqlite::new("default"), Duration::from_secs(5));
//! ```
//!
//! It asks the host through `spin:sqlite@3.1.0`, which Spin 4.4.0 has, and
//! `wit/` describes the calls that are made. **Spin's own SQLite** is the one
//! it is for, the database in a file that a component has as `default`, or
//! that the runtime configuration names with `type = "spin"`. `tests/` runs
//! the suite of every SQL database in Spin 4.4.0 over that one, and lets
//! several requests at once change one row.
//!
//! - **A transaction is a connection of its own.** It is opened as the
//!   transaction begins, takes the database's write lock with
//!   `BEGIN IMMEDIATE`, and is closed as it ends, so a transaction that failed
//!   leaves nothing open. Of two components that run at once, the second waits
//!   for the first as long as the store was told to wait.
//! - **Foreign keys are kept.** Each connection is told to keep them, as SQLite
//!   does not unless it is told.
//! - **Each statement is held to being one** before any is run: the host runs
//!   the first statement of a text and passes over the rest.
//! - **The host hands over SQLite's message, and not its code.** So an error is
//!   told by SQLite's words: those of a failure that may work the next time,
//!   which is unavailable; those that begin a constraint of the table, without
//!   the columns after them, which a trigger could have written; and a message
//!   that quotes the statement's own text. Every other message may quote a
//!   value, and is refused in words of the store's own. All the host said is
//!   kept in the error's `said`.
//! - **A count of the rows a statement changed is asked of SQLite** as
//!   `total_changes()` before and after it, two more calls of the host for
//!   each statement that is asked what it changed.
//! - **Not the databases Spin has over libSQL.** Those are reached over HTTP,
//!   say what went wrong in other words, and are not run by the tests of this
//!   crate.
//! - **A database in memory is one for each connection**, so the runtime
//!   configuration gives this crate one in a file.
//! - **Text a column holds is UTF-8**, as Spin 4.4.0 stops where it is not.
//!
//! # The SQL port over Postgres
//!
//! [`SpinPostgresSql`] is a [`Sql`](lunarlight_store::Sql) over anything
//! that has a [`Server`]. `SpinPostgres`, which exists only on
//! `wasm32-wasip2`, is a server the host reaches, at an address that a
//! component's manifest names under `allowed_outbound_hosts`:
//!
//! ```ignore
//! let address = Secret::named("DATABASE_URL", "postgres://app@db.example/app");
//! let sql = SpinPostgresSql::new(SpinPostgres::new(&address));
//! ```
//!
//! It asks the host through `spin:postgres@4.1.0`, one of the versions of
//! the interface that Spin 4.4.0 has, and `wit/` describes the calls that
//! are made. `tests/` runs the suites of every SQL database and of a
//! key-value store kept in a table of one in Spin 4.4.0, over a Postgres
//! server, and lets several requests at once change one row.
//!
//! - **A transaction is a connection of its own.** The host keeps its
//!   connections in a pool, and one that is opened is one of the server's
//!   until it is dropped, so the transaction is begun and committed by
//!   statements on it. It begins with a `ROLLBACK`: a connection may come
//!   back to the pool from a component that stopped inside a transaction,
//!   and what that one left is not committed with the next.
//! - **A standby is refused**, as a [`Standby`](lunarlight_store::FailedKind::Standby) failure, so no read is one of a
//!   server that lags. The host hands over neither what the server says of
//!   itself nor whether a connection is new, so each transaction asks, which is
//!   one more call of the host and one more round to the server. A pooler that
//!   sends reads to a standby by itself is not held.
//! - **Each statement is held to as many values as it has parameters**
//!   before any is run, counted in its text as Postgres numbers them. The
//!   host's driver answers too few or too many in words that say neither
//!   that the statement was refused nor which one it was.
//! - **An error is told by its SQLSTATE**, as `lunarlight-store-postgres`
//!   tells one: of a class about the moment, unavailable, and otherwise
//!   refused, in words that name the code and the constraint alone, or
//!   with the server's message before them where it names no row's data
//!   and the port is made with [`SpinPostgresSql::quoting`]. All that the
//!   server said is kept in the error's `said`. So are the host's own
//!   words, which may quote the address or a value, and are told only
//!   where they quote neither.
//! - **Values are read as `lunarlight-store-postgres` reads them**: `int2`,
//!   `int4` and `int8` as integers, `text`, `varchar`, `bpchar` and `name`
//!   as text, and `bytea` as bytes. A column of any other type is refused
//!   as a row of it is read.
//! - **An integer is bound as an `int8`, and text as `text`.** The host has
//!   no value whose type the server decides, so a statement casts a
//!   parameter that Postgres would read as another type, as
//!   `CAST($1 AS bigint)` of an integer and `CAST($1 AS text)` of text, and
//!   then to the type it needs. One that does not is refused.
//! - **The connection is TLS**, to a server whose certificate the host
//!   checks, unless the address says `sslmode=disable`: an address that says
//!   Postgres's own default, `prefer`, or no mode, which speaks plain text
//!   to anyone who answers that they know no TLS, is given `require`. A
//!   server whose certificate its own company signed is trusted with
//!   `SpinPostgres::trusting`.
//! - **Timeouts are written into the address**, as the host takes none but
//!   there: `SpinPostgres::within(connect, statement)` writes
//!   `connect_timeout`, in whole seconds rounded up, and
//!   `options=-c statement_timeout=…`, in whole milliseconds rounded up,
//!   after what the address says, each held to what Postgres holds. What
//!   the address sets itself wins: its own `connect_timeout` is kept, and
//!   its own `options` come after the statement timeout, so one among them
//!   is set after it. `spin:postgres` takes no other setting of time, so
//!   how long an answer is waited for is the host's.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod address;
mod bucket;
mod cell;
mod database;
mod kv;
mod postgres;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod postgres_host;
mod server;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod spin;
#[cfg(any(test, all(target_os = "wasi", target_env = "p2")))]
mod spin_postgres;
mod sql;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod sqlite;

pub use bucket::Bucket;
pub use database::{Answered, Database, Stored, Unanswered};
pub use kv::{SpinKv, Swept};
pub use postgres::SpinPostgresSql;
pub use server::{Field, Held, Returned, Server, Unserved};
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use spin::Spin;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use spin_postgres::SpinPostgres;
pub use sql::SpinSql;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use sqlite::SpinSqlite;

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_store_postgres_dialect::Quoting;
