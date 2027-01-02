// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::marker::Copy,
    ::std::cmp::PartialEq,
    ::std::cmp::Eq,
    ::std::hash::Hash,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
pub enum AccountLevel {
    #[serde(rename = "low")]
    Low,
    #[serde(rename = "high")]
    High,
}
