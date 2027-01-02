// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
#[serde(remote = "Self")]
pub struct AuthKey {
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub id: ::std::option::Option<super::_Secret<::std::string::String>>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub of: ::std::option::Option<super::_Secret<::std::boxed::Box<super::Account>>>,
    #[serde(flatten)]
    pub rest:
        ::std::collections::BTreeMap<::std::string::String, super::_Secret<::serde_json::Value>>,
}

#[rustfmt::skip]
impl ::serde::Serialize for AuthKey {
    fn serialize<S>(&self, serializer: S) -> ::std::result::Result<S::Ok, S::Error>
    where
        S: ::serde::Serializer,
    {
        Self::serialize(self, serializer)
    }
}

#[rustfmt::skip]
impl<'de> ::serde::Deserialize<'de> for AuthKey {
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        Self::deserialize(deserializer).map_err(super::_unsaid)
    }
}
