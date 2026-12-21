// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
)]
#[non_exhaustive]
#[serde(tag = "kind")]
pub enum Shape {
    #[serde(rename = "circle")]
    Circle(super::ShapeCircle),
    #[serde(rename = "group")]
    Group(::std::boxed::Box<super::ShapeGroup>),
    /// A value this type was not generated with, as it came.
    #[serde(untagged)]
    Unrecognised(::serde_json::Value),
}

impl<'de> ::serde::Deserialize<'de> for Shape {
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        let value = <::serde_json::Value as ::serde::Deserialize>::deserialize(deserializer)?;
        match super::tag_of::<D::Error>(&value, "kind")? {
            "circle" => super::read_as(super::without_tag(value, "kind")).map(Self::Circle),
            "group" => super::read_as(super::without_tag(value, "kind")).map(Self::Group),
            _ => ::std::result::Result::Ok(Self::Unrecognised(value)),
        }
    }
}
