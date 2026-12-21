// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct Left {
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub side: ::std::option::Option<super::LeftSide>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub tint: ::std::option::Option<super::Tint>,
}
