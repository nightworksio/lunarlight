//! Layer 3, edges, adapter: the key-value port over an Amazon DynamoDB table.
//!
//! [`DynamoDb`] is a [`Kv`](lunarlight_store::Kv) that calls DynamoDB's own API
//! through any [`Http`](lunarlight_http::Http) and signs each request itself. So it
//! needs no SDK, and runs wherever something can send a request.

#![forbid(unsafe_code)]

mod answer;
mod key;
mod signature;
mod table;

pub use table::{Credentials, DynamoDb, Table};
