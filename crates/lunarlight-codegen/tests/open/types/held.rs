// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
pub struct Held {
    pub colour: super::Colour,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub reach: ::std::option::Option<super::Reach>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub shapes: ::std::option::Option<::std::vec::Vec<super::Shape>>,
}
