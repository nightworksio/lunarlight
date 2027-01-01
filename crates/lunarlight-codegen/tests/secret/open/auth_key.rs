// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
pub struct AuthKey {
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub id: ::std::option::Option<super::_Secret<::std::string::String>>,
    #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
    pub of: ::std::option::Option<super::_Secret<::std::boxed::Box<super::Account>>>,
    #[serde(flatten)]
    pub rest:
        ::std::collections::BTreeMap<::std::string::String, super::_Secret<::serde_json::Value>>,
}
