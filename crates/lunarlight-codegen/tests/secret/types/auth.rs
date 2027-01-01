// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
    ::serde::Deserialize,
)]
#[serde(tag = "kind")]
pub enum Auth {
    #[serde(rename = "basic")]
    Basic {
        pass: super::Token,
        #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
        note: ::std::option::Option<::std::string::String>,
        #[serde(default = "_default_tries")]
        tries: i64,
    },
    #[serde(rename = "key")]
    Key {
        #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
        id: ::std::option::Option<super::_Secret<::std::string::String>>,
        #[serde(default, skip_serializing_if = "::std::option::Option::is_none")]
        of: ::std::option::Option<super::_Secret<::std::boxed::Box<super::Account>>>,
        #[serde(flatten)]
        rest: ::std::collections::BTreeMap<
            ::std::string::String,
            super::_Secret<::serde_json::Value>,
        >,
    },
}

#[rustfmt::skip]
fn _default_tries() -> i64 {
    3
}
