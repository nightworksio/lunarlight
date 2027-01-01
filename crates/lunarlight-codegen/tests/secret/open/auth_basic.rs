// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
pub struct AuthBasic {
    pub pass: super::Token,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    #[serde(deserialize_with = "super::_some")]
    pub note: ::std::option::Option<::std::option::Option<::std::string::String>>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub tries: ::std::option::Option<i64>,
}
