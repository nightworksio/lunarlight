//! Layer 3, edges: the ports a project keeps its state behind.
//!
//! The same application runs beside a Postgres server, over one SQLite file,
//! and in a Worker whose database is a binding. What it asks of any of them
//! is small: write this only if nobody else has, and do these statements
//! together or not at all. These ports are those two questions, so the rest
//! of the application does not know where its state is.
//!
//! What is here:
//!
//! - [`Kv`], a key-value store whose versionstamps make a write conditional
//!   on what was read, with [`DynKv`] for the caller that needs it as a trait
//!   object.
//! - [`Kv::write_together`], several [`Write`]s made together or none of
//!   them, each held to the versionstamp it read, a key that is only
//!   checked as well, and answered as [`Together`]: the versionstamp each
//!   set gave, or the write whose key had moved. A store says by [`Kv::together`] how
//!   many it makes in one step of its host's, and one whose host has none
//!   says none and refuses every batch: none is made to seem written
//!   together by writes in turn.
//! - [`Current`], which a store or a database has whose reads are never old,
//!   and which a component asks for that acts on what it read, as a sign-in
//!   does, with [`CurrentKv`] and [`CurrentSql`] for a caller that keeps such a
//!   store or database as one type.
//! - [`Fleeting`], which a store has that is gone with its process, and which a
//!   component asks for that keeps what must not be written down.
//! - [`Kv::page`], the keys under a prefix read a [`Page`] at a time: at
//!   most a [`PageSize`] of them, and a [`Cursor`] the next page is asked
//!   with, which crosses to another request as a text.
//! - [`MOST_KEY_BYTES`], the longest key a store writes, and
//!   [`Kv::most_key`] and [`Kv::most_value`], the longest key and the largest
//!   value one writes, which it says, as [`Kv::keeps`] says of one key: a
//!   write past them is refused before the store is asked, in the one sentence
//!   of [`key_held`] and [`value_held`]. A record under a longer key is read,
//!   listed and deleted.
//! - [`Sql`], a database that runs [`Statement`]s in one transaction and gives
//!   an [`Answer`] to each, its rows with the names of their columns as the
//!   database reports them, with [`DynSql`]. Its statements may see what
//!   another transaction kept between them, so a read that a write depends on
//!   belongs in the write's own statement.
//! - [`SqlKv`], a [`Kv`] kept in one table of a [`Sql`] database, so that
//!   every host with a database has a key-value store, and what stands on
//!   one with it.
//! - [`Records`], which keeps values of a type of their own in a [`Kv`]: each
//!   change is made at the versionstamp it read, and tried again where another
//!   writer came first. [`Records::update_together`] does so for [`Several`]
//!   records, each of a type of its own: all are changed or none.
//! - [`migrate`], which brings a database to the layout a program knows, once,
//!   however many copies of the program start together.
//! - [`StoreError`], why either port did not do what it was asked, with
//!   [`Said`], what the database's driver said of it, for a caller that words
//!   the error itself, with the [`Column`] the store would not read for what
//!   it held; [`Closing`], why the connection an error came after closed,
//!   whether something was said or nothing was; and [`RecordError`], why a
//!   record was not read or changed.
//! - [`scan`], one reading of a text of SQL in either [`Dialect`]: where
//!   each statement ends, where it names a parameter, `$n` in both and
//!   `?n` in SQLite's, and what is text that ends nothing and names none,
//!   its strings, Postgres's `E'…'` strings, quoted names, comments,
//!   nested in Postgres, and bodies between dollar quotes. A file of
//!   statements is cut by it, `$n` written as each dialect numbers its
//!   parameters, and what the backends of a dialect share reads each
//!   statement through it.
//! - [`address`], the database an address names, a host's
//!   `DATABASE_URL`, read alike by every host that is told which it keeps
//!   its state in: a Postgres server, a SQLite database by its path or its
//!   label, or one in memory, and why an address names none.
//! - [`due`], the index by which what is due is found by its instant, and not
//!   by reading every record: a queue's messages and a workflow's instances.
//! - [`names`], the name of the item at a key, for every backend whose
//!   store names an item by one text, so that each reads and writes its
//!   names alike, and a name another program wrote otherwise is no key.
//!
//! What a store holds is its application's, and may be a credential or a
//! person's address. So no value prints itself: the `Debug` of everything that
//! carries one writes a marker in its place, and no error quotes one.
//!
//! With the `problem` feature, which is off by default, the errors explain
//! themselves as a `lunarlight_problem::Problem`.
//!
//! With the `seal` feature, off by default as well, [`Sealed`] is a [`Kv`] over
//! another whose values are sealed through `lunarlight-crypto` before they
//! reach it, each bound to the key it is kept under.
//! [`Sealed::opening_earlier`] reads values kept in the earlier sealed form
//! too.
//!
//! With the `lease` feature, off by default too, [`Lease`] is a lock held
//! for a while at one key of a [`Kv`], for work that outlives a process.
//!
//! One runner holds it at a time, renews it while its work goes on, and
//! releases it, and a lease its holder left past its time is taken over,
//! with the lapse counted, so the runner that takes up the work knows a
//! runner stopped in it, and how many did.
//!
//! [`Leases`] keeps the leases of one kind of work under a prefix and finds
//! those that lapsed. Its time is read through `lunarlight-clock`.
//!
//! With the `limit` feature, off by default too, [`Limiter`] holds requests
//! coming in to chained [`Limit`]s, each a token bucket of
//! `lunarlight-backoff`'s or a fixed [`Window`] per subject kept at a key
//! of a [`Kv`], so the isolates of one service that share no memory share
//! each count.
//!
//! A request goes where every limit lets it, and one refused costs nothing;
//! the [`Verdict`] says how many are left, how long to wait, and whether a
//! window's refusal is its first, so a caller logs once a window.
//!
//! A window starts at a whole multiple of its length or at a subject's
//! first request ([`Starts`]), and a caller that keeps a window's [`Tally`]
//! in a record of its own steps it with [`Tally::take`], the step the
//! limiter takes, and writes it back as it writes the rest of the record.
//!
//! With the `once` feature, off by default as well, [`Once`] has work that is
//! asked for twice done once: whoever asks names the attempt by a key, the
//! first is told to do the work, and whoever asks with the key again is given
//! the answer it had. While a key is kept its work is never done again, a
//! runner that stopped in it included, unless whoever did it says that nothing
//! was done.
//!
//! A key is its caller's, and names one request: another caller's of the same
//! name is another key, and the same key with another request is told apart
//! and answered nothing.
//!
//! With the `pieces` feature, off by default as well, [`Pieced`] is a [`Kv`]
//! over another whose values are small: each value is kept over numbered
//! keys of that one, no more than a piece's bytes at each, behind a head that
//! a write is conditional on, and read back whole. Each generation of pieces
//! is drawn through `lunarlight-rand`.
//!
//! With the `remote` feature, off by default as well, [`remote`] reaches a
//! database another host of the same application holds, over HTTP: a
//! [`remote::Client`] is a [`Sql`] whose transactions a
//! [`remote::Server`] on that host runs against its own database. No SQL
//! crosses the wire, only the names of statements both halves hold in one
//! [`remote::Catalog`], with their values.
//!
//! Each request and each answer is signed under a key the two share, as
//! Standard Webhooks signs a delivery, so the server runs what the
//! application's own client asked, once, and the client takes rows from
//! that server alone. Every size is bounded, a request's before its
//! signature is read. [`remote::KvSeen`] keeps the ids a server took in a
//! [`Kv`] every host that answers shares.
//!
//! [`MemoryKv`] is a [`Kv`] in the process's own memory, for a program that
//! has no store: a stop empties it.
//!
//! The backends are crates of their own, `lunarlight-store-<backend>`, so
//! that a runtime stays out of this one, and each passes the suite
//! `lunarlight-testkit` has for its port.
//!
//! Those behind a JavaScript binding share what they have in common through
//! `lunarlight-store-js`, and those over one database what its failures
//! mean and how its statements are counted through
//! `lunarlight-store-sqlite-dialect` and `lunarlight-store-postgres-dialect`,
//! so nothing here is of one database. Every SQL backend is a key-value one
//! as well, through [`SqlKv`].
//!
//! There are no tables here but the one [`migrate`] keeps its record in and
//! the one [`SqlKv`] keeps its values in: the others belong to the
//! application.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub mod address;
mod current;
pub mod due;
mod error;
mod fleeting;
mod kv;
#[cfg(feature = "lease")]
mod lease;
#[cfg(feature = "limit")]
mod limit;
pub mod marked;
mod memory;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod migrate;
pub mod names;
#[cfg(feature = "once")]
mod once;
mod page;
#[cfg(feature = "pieces")]
mod pieced;
#[cfg(feature = "problem")]
mod problem;
mod records;
#[cfg(feature = "remote")]
pub mod remote;
mod said;
pub mod scan;
#[cfg(feature = "seal")]
mod seal;
mod sql;
mod sql_kv;
mod together;

#[cfg(test)]
mod testing;

pub use current::{Current, CurrentKv, CurrentSql};
pub use error::{Closing, FailedKind, StoreError};
pub use fleeting::Fleeting;
pub use kv::{
    DynKv, Kv, MOST_KEY_BYTES, Pair, Stamped, Versionstamp, key_bytes, key_held, value_held,
};
#[cfg(feature = "lease")]
pub use lease::{Held, Lapsed, Lease, Leases, NoLifetime, Taken};
#[cfg(feature = "limit")]
pub use limit::{Counted, Limit, Limiter, Mode, Starts, Tally, Verdict, Window};
pub use memory::MemoryKv;
pub use migrate::{MigrateError, Migration, migrate};
#[cfg(feature = "once")]
pub use once::{Begun, Claim, Done, Once, OnceBounds, Waited};
pub use page::{Cursor, NoPage, Page, PageSize, Swept};
#[cfg(feature = "pieces")]
pub use pieced::{NoRoom, Pieced};
pub use records::{
    At, Attempts, Change, Listed, Record, RecordError, Records, Several, Unfit, Versioned,
};
pub use said::{Column, Said, Unreadable};
#[cfg(feature = "seal")]
pub use seal::Sealed;
pub use sql::{Answer, Answers, Dialect, DynSql, EXACT_INTEGER, Sql, Statement, Value};
pub use sql_kv::SqlKv;
pub use together::{Together, Write};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
/// The rate a [`Limit`] holds each subject to, as a caller names it from
/// the crate it configures; it is `lunarlight-backoff`'s, as the bucket is.
#[cfg(feature = "limit")]
pub use lunarlight_backoff::Rate;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a store did not do what it was asked into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
