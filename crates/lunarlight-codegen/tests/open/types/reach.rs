// Generated from a JSON Schema. Edit the schema, not this file.

#[derive(
    ::std::fmt::Debug,
    ::std::clone::Clone,
    ::std::cmp::PartialEq,
    ::serde::Serialize,
)]
#[non_exhaustive]
#[serde(untagged)]
pub enum Reach {
    ReachOption1(super::ReachOption1),
    ReachOption2(super::ReachOption2),
    /// A value this type was not generated with, as it came.
    Unrecognised(::serde_json::Value),
}

impl<'de> ::serde::Deserialize<'de> for Reach {
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        let value = <::serde_json::Value as ::serde::Deserialize>::deserialize(deserializer)?;
        match super::key_of::<D::Error>(&value)? {
            "all" | "none" => super::read_as(value).map(Self::ReachOption1),
            "only" => super::read_as(value).map(Self::ReachOption2),
            _ => ::std::result::Result::Ok(Self::Unrecognised(value)),
        }
    }
}
