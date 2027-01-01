// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
#[serde(remote = "Self")]
pub struct Depths {
    pub name: ::std::string::String,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub bare: ::std::option::Option<super::_Secret<::std::string::String>>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    #[serde(deserialize_with = "super::_some")]
    pub nullable:
        ::std::option::Option<::std::option::Option<super::_Secret<::std::string::String>>>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub list: ::std::option::Option<::std::vec::Vec<super::_Secret<::std::string::String>>>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub map: ::std::option::Option<
        ::std::collections::BTreeMap<::std::string::String, super::_Secret<::std::string::String>>,
    >,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub tuple:
        ::std::option::Option<(::std::string::String, super::_Secret<::std::string::String>)>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub deep: ::std::option::Option<
        ::std::collections::BTreeMap<
            ::std::string::String,
            ::std::vec::Vec<::std::vec::Vec<super::_Secret<::std::string::String>>>,
        >,
    >,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub object: ::std::option::Option<super::Held>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub union: ::std::option::Option<super::DepthsUnion>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub option: ::std::option::Option<super::DepthsOption>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub named: ::std::option::Option<super::Tokens>,
}

#[rustfmt::skip]
impl ::serde::Serialize for Depths {
    fn serialize<S>(&self, serializer: S) -> ::std::result::Result<S::Ok, S::Error>
    where
        S: ::serde::Serializer,
    {
        Self::serialize(self, serializer)
    }
}

#[rustfmt::skip]
impl<'de> ::serde::Deserialize<'de> for Depths {
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        Self::deserialize(deserializer).map_err(super::_unsaid)
    }
}
