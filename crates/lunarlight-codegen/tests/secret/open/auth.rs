// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(::std::fmt::Debug, ::std::clone::Clone, ::std::cmp::PartialEq, ::serde::Serialize)]
#[non_exhaustive]
#[serde(tag = "kind")]
pub enum Auth {
    #[serde(rename = "basic")]
    Basic(super::AuthBasic),
    #[serde(rename = "key")]
    Key(::std::boxed::Box<super::AuthKey>),
    /// A value this type was not generated with, as it came.
    #[serde(untagged)]
    Unrecognised(super::_Secret<::serde_json::Value>),
}

#[rustfmt::skip]
impl<'de> ::serde::Deserialize<'de> for Auth {
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        let value = <::serde_json::Value as ::serde::Deserialize>::deserialize(deserializer)?;
        match super::tag_of::<D::Error>(&value, "kind")? {
            "basic" => super::read_as(super::without_tag(value, "kind")).map(Self::Basic),
            "key" => super::read_as(super::without_tag(value, "kind")).map(Self::Key),
            _ => ::std::result::Result::Ok(Self::Unrecognised(super::_Secret::new(value))),
        }
    }
}
