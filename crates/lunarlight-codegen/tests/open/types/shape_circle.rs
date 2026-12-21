// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
pub struct ShapeCircle {
    pub radius: f64,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub colour: ::std::option::Option<super::Colour>,
}
