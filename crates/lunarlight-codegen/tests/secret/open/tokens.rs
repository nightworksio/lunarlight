// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(::std::fmt::Debug, ::std::clone::Clone, ::std::cmp::PartialEq, ::serde::Serialize)]
#[serde(transparent)]
pub struct Tokens(pub ::std::vec::Vec<super::_Secret<::std::string::String>>);

#[rustfmt::skip]
impl<'de> ::serde::Deserialize<'de> for Tokens {
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        ::serde::Deserialize::deserialize(deserializer).map(Self).map_err(super::_unsaid)
    }
}
