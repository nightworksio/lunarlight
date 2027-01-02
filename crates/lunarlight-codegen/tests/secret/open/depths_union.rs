// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(::std::fmt::Debug, ::std::clone::Clone, ::std::cmp::PartialEq, ::serde::Serialize)]
#[non_exhaustive]
#[serde(tag = "kind")]
pub enum DepthsUnion {
    #[serde(rename = "a")]
    A(super::DepthsUnionA),
    #[serde(rename = "b")]
    B(super::DepthsUnionB),
    /// A value this type was not generated with, as it came.
    #[serde(untagged)]
    Unrecognised(super::_Secret<::serde_json::Value>),
}

#[rustfmt::skip]
impl<'de> ::serde::Deserialize<'de> for DepthsUnion {
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        let value = <::serde_json::Value as ::serde::Deserialize>::deserialize(deserializer)?;
        match super::tag_of::<D::Error>(&value, "kind")? {
            "a" => super::read_as(super::without_tag(value, "kind")).map(Self::A),
            "b" => super::read_as(super::without_tag(value, "kind")).map(Self::B),
            _ => ::std::result::Result::Ok(Self::Unrecognised(super::_Secret::new(value))),
        }
    }
}
