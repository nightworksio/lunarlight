//! Layer 3, edges, adapter: the key-value port over an Amazon DynamoDB table.
//!
//! [`DynamoDb`] is a [`Kv`](lunarlight_store::Kv) that calls DynamoDB's own API
//! through any [`Http`](lunarlight_http::Http) and signs each request itself, with
//! AWS Signature Version 4 from `lunarlight-aws`. So it needs no SDK, and runs
//! wherever something can send a request. A table is reached in its region's
//! partition, or at the endpoint the caller or the platform names.
//!
//! Each write's versionstamp is drawn through `lunarlight-rand`'s port, or,
//! for a store made with [`DynamoDb::with_nonce`], made from the process's nonce
//! and a count of the writes made from it, so that nothing is drawn and no
//! generator is needed.

#![forbid(unsafe_code)]

mod answer;
mod key;
mod table;

pub use lunarlight_aws::Credentials;
pub use lunarlight_rand::Undrawn;
pub use table::{DynamoDb, Table};
