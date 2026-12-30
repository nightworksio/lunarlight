// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
#[serde(tag = "kind")]
pub enum Shape {
    #[serde(rename = "circle")]
    Circle(super::ShapeCircle),
    #[serde(rename = "square")]
    Square(super::ShapeSquare),
}
