// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
#[serde(remote = "Self")]
pub struct Account {
    pub name: ::std::string::String,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub pin: ::std::option::Option<super::_Secret<i64>>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub tokens: ::std::option::Option<super::Tokens>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub login: ::std::option::Option<super::Login>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub auth: ::std::option::Option<::std::boxed::Box<super::Auth>>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub either: ::std::option::Option<super::AccountEither>,
    #[serde(default = "_default_level")]
    pub level: super::AccountLevel,
    #[serde(default = "_default_tags")]
    pub tags: ::std::vec::Vec<::std::string::String>,
}

#[rustfmt::skip]
impl ::serde::Serialize for Account {
    fn serialize<S>(&self, serializer: S) -> ::std::result::Result<S::Ok, S::Error>
    where
        S: ::serde::Serializer,
    {
        Self::serialize(self, serializer)
    }
}

#[rustfmt::skip]
impl<'de> ::serde::Deserialize<'de> for Account {
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        Self::deserialize(deserializer).map_err(super::_unsaid)
    }
}

#[rustfmt::skip]
fn _default_level() -> super::AccountLevel {
    super::AccountLevel::High
}

#[rustfmt::skip]
fn _default_tags() -> ::std::vec::Vec<::std::string::String> {
    ::std::vec::Vec::new()
}
