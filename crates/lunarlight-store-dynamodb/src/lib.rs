//! Layer 3, edges, backend: the key-value port over an Amazon DynamoDB table.
//!
//! [`DynamoDbKv`] is a [`Kv`](lunarlight_store::Kv) that calls DynamoDB's own API
//! through any [`Http`](lunarlight_http::Http) and signs each request itself,
//! with AWS Signature Version 4 from `lunarlight-aws`. So it needs no SDK, and
//! runs wherever something can send a request. A table is reached in its
//! region's partition, or at the endpoint the caller or the platform names.
//!
//! An endpoint over plain HTTP is reached on this machine alone;
//! [`DynamoDbKv::in_private_network`] reaches one of a private network, such as
//! `http://dynamodb-local:8000`, as the caller's own choice.
//!
//! Each request is signed with what a `lunarlight_aws::Provide` answers as it
//! is sent: long-lived [`Credentials`] as they are, or a role's temporary
//! credentials, which the endpoint of an ECS task or an EKS pod or STS for a
//! token of a web identity answers, held in a `lunarlight_aws::Kept` until
//! they near their expiry. So a process that runs for days keeps one store as
//! its keys rotate, on Lambda and anywhere else.
//!
//! A page of the keys under a prefix is one request, which reads no more items than
//! the page may hold, in DynamoDB's own order: that of the sort keys under a prefix,
//! and that of a scan over the whole table, as [`DynamoDbKv`] says.
//!
//! Each write's versionstamp is drawn through `lunarlight-rand`'s port, or,
//! for a store [with a nonce](DynamoDbKv::with_nonce), made from the process's nonce
//! and a count of the writes made from it, so that nothing is drawn and no
//! generator is needed. A nonce is at most [`MOST_NONCE`] bytes.
//!
//! An item holds 400 KB, its key and versionstamp among them, so a value is at
//! most 2 KB less: 407,552 bytes, as `most_value` says. A key that is written is
//! held to the `MOST_KEY_BYTES` of every store, which DynamoDB's partition and
//! sort keys hold however many of its bytes are written twice. A longer one is
//! read and deleted, up to the 2048 and the 1024 bytes of those: DynamoDB has no
//! item past them, and is not asked.
//!
//! The table is one that every host reaches in one region, or a global table with
//! multi-Region strong consistency, as whoever makes the store says by the name
//! of [`DynamoDbKv::one_region_or_mrsc`]. A global table of any other kind, reached
//! in several regions, lets a writer through in each, so it keeps neither a lease
//! nor a sign-in.
//!
//! A store writes keys together, up to 100 in one `TransactWriteItems`, once
//! [`DynamoDbKv::in_one_region`] says the table is in one region. A global table with
//! multi-Region strong consistency refuses every transaction, so a store not told
//! so writes nothing together.
//! A key that a batch only checks is a `ConditionCheck` of it, which a role is
//! allowed as `dynamodb:ConditionCheckItem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod answer;
mod key;
mod table;

pub use table::{DynamoDbKv, MOST_NONCE, Table};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_aws::Credentials;
pub use lunarlight_rand::Undrawn;
