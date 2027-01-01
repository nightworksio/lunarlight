// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::std::cmp::Eq,
    ::std::hash::Hash,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
#[non_exhaustive]
pub enum AccountLevel {
    #[serde(rename = "low")]
    Low,
    #[serde(rename = "high")]
    High,
    /// A value this type was not generated with, as it came.
    #[serde(untagged)]
    Unrecognised(::std::string::String),
}
