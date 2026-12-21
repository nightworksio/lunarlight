// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
pub struct ShapeGroup {
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub inside: ::std::option::Option<::std::boxed::Box<super::Shape>>,
    #[serde(flatten)]
    pub rest: ::std::collections::BTreeMap<::std::string::String, i64>,
}
