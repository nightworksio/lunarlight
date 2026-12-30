//! A database another host of the same application holds, reached over
//! HTTP: [`Client`], a [`Sql`](crate::Sql) that sends each transaction to
//! that host, and [`Server`], which answers it there from the host's own
//! database.
//!
//! An application that runs in a Worker and on a native host, or in a
//! Worker beside a Durable Object, keeps one database, and only one of its
//! hosts holds it. The others reach it through this pair, and everything
//! written over a [`Sql`](crate::Sql) runs on them unchanged.
//!
//! # What crosses the wire
//!
//! No SQL does. Both halves hold the same [`Catalog`]: the statements the
//! application allows, each under a name. The client looks a statement up
//! by its text and sends its name and its values; the server runs the text
//! its own catalog holds under that name. So a request that was forged,
//! or a client that was taken over, runs nothing the application did not
//! write, and binds values to it as parameters alone. [`wire`] writes and
//! reads each body, as JSON whose every number is text.
//!
//! # Who may ask
//!
//! Each request is signed as Standard Webhooks signs a delivery: an
//! HMAC-SHA256 under a key both halves hold, over an id the client draws,
//! the time and the body. The server refuses one signed under no key it
//! holds, one whose time is further from its own than the [`Bounds`]
//! allow, and one whose id it took before, which it asks of a `Seen`:
//! [`KvSeen`] keeps them in a key-value store every host that answers
//! shares.
//!
//! Each answer is signed the same way, over the id of the request it
//! answers. So the client takes rows from the host that holds the key, for
//! the request it sent, and from nothing between.
//!
//! # How much
//!
//! The [`Bounds`] hold a request's bytes, its statements and the values
//! of each, and an answer's bytes. Each half holds the other to them, and
//! a body too long is refused before its signature is checked.

use lunarlight_encoding::decode_base64;
use lunarlight_secret::Secret;
use lunarlight_webhook::{Key, Keys};

use crate::error::StoreError;
use crate::scan::{self, Lexeme, Tokens};
use crate::sql::{Answers, Dialect, Statement};

mod client;
mod seen;
mod server;
mod signed;
pub mod wire;

pub use client::Client;
pub use seen::KvSeen;
pub use server::Server;

/// The most bytes of a statement's name. A name is a word of the
/// application's, `notes.by_id`, and never a text it was handed.
pub const MOST_NAME_BYTES: usize = 64;

/// The fewest bytes a shared key holds: as many as the HMAC-SHA256 it
/// keys answers with, so the key is no weaker than the hash.
pub const FEWEST_KEY_BYTES: usize = 32;

/// What a key is written after, as Standard Webhooks writes one.
const KEY_PREFIX: &str = "whsec_";

/// The statements a remote database runs, each under its name, in the
/// dialect of the database that runs them.
///
/// Both halves are handed the same one, built by the same code. A
/// statement whose meaning changes takes a new name, so a client of the
/// last release is refused rather than answered by the new statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    dialect: Dialect,
    allowed: Vec<Allowed>,
}

/// One statement a remote database runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Allowed {
    pub(crate) name: String,
    pub(crate) sql: String,
    pub(crate) answers: Answers,
    /// The highest number among its parameters, which is how many values
    /// it is handed: SQLite binds a parameter handed none as `NULL`, so a
    /// statement handed too few is refused before it runs.
    pub(crate) parameters: usize,
}

impl Catalog {
    /// A catalog of no statement, for a database that speaks `dialect`.
    #[must_use]
    pub const fn new(dialect: Dialect) -> Self {
        Self {
            dialect,
            allowed: Vec::new(),
        }
    }

    /// The same catalog, allowing `sql`, which returns rows, under `name`.
    ///
    /// # Errors
    ///
    /// As [`change`](Self::change).
    pub fn query(self, name: &str, sql: &str) -> Result<Self, StoreError> {
        self.allow(name, sql, Answers::Rows)
    }

    /// The same catalog, allowing `sql`, which answers how many rows it
    /// changed, under `name`.
    ///
    /// # Errors
    ///
    /// Refused where the name is not 1 to [`MOST_NAME_BYTES`] of `a` to
    /// `z`, `0` to `9`, `_`, `.` and `-`, or is allowed already; where the
    /// same text is allowed already to answer the same way, which a client
    /// could not tell from this one; and where the text is not one
    /// statement, or begins or ends a transaction.
    pub fn change(self, name: &str, sql: &str) -> Result<Self, StoreError> {
        self.allow(name, sql, Answers::Changes)
    }

    /// The SQL its statements are written in.
    #[must_use]
    pub const fn dialect(&self) -> Dialect {
        self.dialect
    }

    fn allow(mut self, name: &str, sql: &str, answers: Answers) -> Result<Self, StoreError> {
        if !is_name(name) {
            let why = "a statement's name is 1 to 64 of a-z, 0-9, '_', '.' and '-'";
            return Err(StoreError::refused(why));
        }
        if self.allowed.iter().any(|allowed| allowed.name == name) {
            return Err(StoreError::refused(
                "two statements of the catalog share a name",
            ));
        }
        if self.text(sql, answers).is_some() {
            let why = "a statement is allowed twice, so a client could not tell its names apart";
            return Err(StoreError::refused(why));
        }
        if scan::statements(sql, self.dialect).len() != 1 {
            let why = "a statement of the catalog is no statement, or more than one";
            return Err(StoreError::refused(why));
        }
        if scan::controls(sql, self.dialect) {
            let why = "a statement of the catalog begins or ends a transaction";
            return Err(StoreError::refused(why));
        }
        let parameters = Tokens::new(sql, self.dialect)
            .filter_map(|token| match token.kind {
                Lexeme::Dollar(number) | Lexeme::Question(number) => Some(number),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        self.allowed.push(Allowed {
            name: name.to_owned(),
            sql: sql.to_owned(),
            answers,
            parameters,
        });
        Ok(self)
    }

    /// The statement allowed under `name`.
    pub(crate) fn named(&self, name: &str) -> Option<&Allowed> {
        self.allowed.iter().find(|allowed| allowed.name == name)
    }

    /// The statement allowed as `statement` is written and answers.
    pub(crate) fn written(&self, statement: &Statement) -> Option<&Allowed> {
        self.text(&statement.sql, statement.answers)
    }

    fn text(&self, sql: &str, answers: Answers) -> Option<&Allowed> {
        self.allowed
            .iter()
            .find(|allowed| allowed.sql == sql && allowed.answers == answers)
    }
}

/// Whether `name` can name a statement.
fn is_name(name: &str) -> bool {
    (1..=MOST_NAME_BYTES).contains(&name.len())
        && name
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-'))
}

/// The most a request to a remote database and its answer hold, and how
/// far the time a request or an answer was signed at may be from the
/// clock of the half that reads it.
///
/// Each half holds what it reads to the same bounds, so both are handed
/// one. A request is read whole before its signature is checked, so its
/// bound is what a stranger may make the server read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    request_bytes: usize,
    answer_bytes: usize,
    statements: usize,
    values: usize,
    seconds: u16,
}

impl Bounds {
    /// A request of at most 1 MiB, 32 statements and 100 values to a
    /// statement, an answer of at most 8 MiB, and a signed time at most a
    /// minute from now.
    ///
    /// A hundred values is what D1 binds to one statement, and a minute
    /// is more than the clocks of two hosts of one application drift.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            request_bytes: 1_048_576,
            answer_bytes: 8_388_608,
            statements: 32,
            values: 100,
            seconds: 60,
        }
    }

    /// The same, a request holding at most `bytes` of its body.
    #[must_use]
    pub const fn request_bytes(self, bytes: usize) -> Self {
        Self {
            request_bytes: bytes,
            ..self
        }
    }

    /// The same, an answer holding at most `bytes` of its body.
    #[must_use]
    pub const fn answer_bytes(self, bytes: usize) -> Self {
        Self {
            answer_bytes: bytes,
            ..self
        }
    }

    /// The same, a transaction holding at most `statements`.
    #[must_use]
    pub const fn statements(self, statements: usize) -> Self {
        Self { statements, ..self }
    }

    /// The same, a statement handed at most `values`.
    #[must_use]
    pub const fn values(self, values: usize) -> Self {
        Self { values, ..self }
    }

    /// The same, a signed time taken where it is at most `seconds` from
    /// now, to either side, and at most twenty minutes, which is the most
    /// a signature's time is let differ by anywhere.
    #[must_use]
    pub const fn signed_within(self, seconds: u16) -> Self {
        Self { seconds, ..self }
    }

    /// The most bytes of a request's body.
    #[must_use]
    pub const fn most_request_bytes(&self) -> usize {
        self.request_bytes
    }

    /// The most bytes of an answer's body.
    #[must_use]
    pub const fn most_answer_bytes(&self) -> usize {
        self.answer_bytes
    }

    /// The most statements of a transaction.
    #[must_use]
    pub const fn most_statements(&self) -> usize {
        self.statements
    }

    /// The most values handed to a statement.
    #[must_use]
    pub const fn most_values(&self) -> usize {
        self.values
    }

    /// How many seconds a signed time may be from now.
    #[must_use]
    pub const fn most_seconds(&self) -> u16 {
        self.seconds
    }
}

/// [`Bounds::new`].
impl Default for Bounds {
    fn default() -> Self {
        Self::new()
    }
}

/// The key the two halves sign with, and the keys they take a signature
/// under.
///
/// A key is `whsec_` and the base64 of at least [`FEWEST_KEY_BYTES`]
/// random bytes, as Standard Webhooks writes one, and belongs to this
/// link alone: a key a webhook is signed with as well would let a delivery
/// signed for that be sent here. It is replaced without a refusal by
/// handing both halves the new one [`also`](Self::also), then signing with
/// it, then dropping the old.
#[derive(Debug, Clone)]
pub struct Shared {
    signing: Key,
    accepted: Vec<Key>,
}

impl Shared {
    /// The key `key`, which signs and is taken.
    ///
    /// # Errors
    ///
    /// Refused where it is not written as a key is, or holds fewer than
    /// [`FEWEST_KEY_BYTES`]. The reason quotes none of it.
    pub fn new(key: Secret<String>) -> Result<Self, StoreError> {
        let key = held(key)?;
        Ok(Self {
            signing: key.clone(),
            accepted: vec![key],
        })
    }

    /// The same, taking a signature under `key` as well, which it does not
    /// sign with.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new).
    pub fn also(mut self, key: Secret<String>) -> Result<Self, StoreError> {
        self.accepted.push(held(key)?);
        Ok(self)
    }

    /// The key it signs with.
    pub(crate) const fn signing(&self) -> &Key {
        &self.signing
    }

    /// Every key it takes a signature under.
    pub(crate) fn accepted(&self) -> Keys {
        self.accepted.iter().cloned().collect()
    }
}

/// `key`, where it is written as a key is and is long enough.
fn held(key: Secret<String>) -> Result<Key, StoreError> {
    let decoded = key
        .expose()
        .strip_prefix(KEY_PREFIX)
        .and_then(decode_base64);
    // The bytes are the key's, so they are held as a secret, which wipes
    // them as it goes.
    let long = match decoded {
        Some(bytes) => Secret::<Vec<u8>>::new(bytes).expose().len() >= FEWEST_KEY_BYTES,
        None => false,
    };
    if !long {
        return Err(StoreError::refused(concat!(
            "a remote database's key is 'whsec_' and the base64 ",
            "of at least 32 bytes"
        )));
    }
    Ok(Key::new(key))
}

/// What both halves of a remote database hold alike: the statements it
/// runs, the key, and the bounds.
#[derive(Debug, Clone)]
pub struct Terms {
    catalog: Catalog,
    shared: Shared,
    bounds: Bounds,
}

impl Terms {
    /// `catalog` under `shared`, within [`Bounds::new`].
    #[must_use]
    pub const fn new(catalog: Catalog, shared: Shared) -> Self {
        Self {
            catalog,
            shared,
            bounds: Bounds::new(),
        }
    }

    /// The same, within `bounds`.
    #[must_use]
    pub fn bounds(self, bounds: Bounds) -> Self {
        Self { bounds, ..self }
    }

    /// The statements it allows.
    #[must_use]
    pub const fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// The bounds it holds both halves to.
    #[must_use]
    pub const fn most(&self) -> Bounds {
        self.bounds
    }

    pub(crate) const fn shared(&self) -> &Shared {
        &self.shared
    }
}

#[cfg(test)]
mod tests;
