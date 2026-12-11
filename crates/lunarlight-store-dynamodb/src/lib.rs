//! Layer 3, edges, adapter: the key-value port over an Amazon DynamoDB table.
//!
//! [`DynamoDb`] is a [`Kv`](lunarlight_store::Kv) that calls DynamoDB's own API
//! through any [`Http`](lunarlight_http::Http) and signs each request itself, with
//! AWS Signature Version 4 from `lunarlight-aws`. So it needs no SDK, and runs
//! wherever something can send a request. A table is reached in its region's
//! partition, or at the endpoint the caller or the platform names.
//!
//! A table that another program writes as well is read in its own [`Layout`]:
//! other names for its attributes, and a write held to the value it read by a
//! versionstamp drawn for each write, or by an epoch drawn when the item is
//! made and a count of its writes, `{epoch}.{n}`.

#![forbid(unsafe_code)]

mod answer;
mod key;
mod layout;
mod table;

pub use layout::{Condition, Layout};
pub use lunarlight_aws::Credentials;
pub use table::{DynamoDb, Table};
