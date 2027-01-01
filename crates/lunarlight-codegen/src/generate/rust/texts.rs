//! What the files in Rust write the same whatever the model is.

/// What a struct, a union and an alias written as a struct derive.
pub(super) const DERIVE: [&str; 5] = [
    "::std::fmt::Debug",
    "::std::clone::Clone",
    "::std::cmp::PartialEq",
    "::serde::Serialize",
    "::serde::Deserialize",
];

/// What a closed set of strings derives.
pub(super) const DERIVE_WORDS: [&str; 8] = [
    "::std::fmt::Debug",
    "::std::clone::Clone",
    "::std::marker::Copy",
    "::std::cmp::PartialEq",
    "::std::cmp::Eq",
    "::std::hash::Hash",
    "::serde::Serialize",
    "::serde::Deserialize",
];

/// What an open closed set of strings derives: a string it was not generated
/// with is no `Copy`.
pub(super) const DERIVE_OPEN_WORDS: [&str; 7] = [
    "::std::fmt::Debug",
    "::std::clone::Clone",
    "::std::cmp::PartialEq",
    "::std::cmp::Eq",
    "::std::hash::Hash",
    "::serde::Serialize",
    "::serde::Deserialize",
];

/// What an open union derives, whose `Deserialize` is written out: one serde
/// derives tries a variant of any value after the others, and so says of a
/// known tag's value that nothing takes it, rather than what is wrong.
pub(super) const DERIVE_OPEN: [&str; 4] = [
    "::std::fmt::Debug",
    "::std::clone::Clone",
    "::std::cmp::PartialEq",
    "::serde::Serialize",
];

/// The doc of the variant of an open type that holds any other value.
pub(super) const UNRECOGNISED_DOC: &str = "A value this type was not generated with, as it came.";

/// What the functions an open union is read with are said to do, and their
/// lines, each beside its name. A function shares no namespace with a type's
/// module, and no type is named in lower case, so none is hidden by one.
pub(super) const OPEN_FUNCTIONS: [(&str, &str, &[&str]); 4] = [
    (
        "tag_of",
        "The string `value` holds under `tag`, which says which variant it is.",
        &[
            "fn tag_of<'a, E>(",
            "    value: &'a ::serde_json::Value,",
            "    tag: &'static str,",
            ") -> ::std::result::Result<&'a str, E>",
            "where",
            "    E: ::serde::de::Error,",
            "{",
            "    match value.get(tag) {",
            "        ::std::option::Option::Some(::serde_json::Value::String(found)) => {",
            "            ::std::result::Result::Ok(found)",
            "        }",
            "        ::std::option::Option::Some(_) => {",
            "            ::std::result::Result::Err(E::custom(::std::format_args!(\"`{tag}` is not a string\")))",
            "        }",
            "        ::std::option::Option::None => ::std::result::Result::Err(E::missing_field(tag)),",
            "    }",
            "}",
        ],
    ),
    (
        "without_tag",
        "`value` without the member `tag`, as a variant's fields are written.",
        &[
            "fn without_tag(mut value: ::serde_json::Value, tag: &str) -> ::serde_json::Value {",
            "    if let ::std::option::Option::Some(members) = value.as_object_mut() {",
            "        members.remove(tag);",
            "    }",
            "    value",
            "}",
        ],
    ),
    (
        "key_of",
        "What says which variant `value` is: itself where it is a string, or the
name of its one member.",
        &[
            "fn key_of<E>(value: &::serde_json::Value) -> ::std::result::Result<&str, E>",
            "where",
            "    E: ::serde::de::Error,",
            "{",
            "    let key = match value {",
            "        ::serde_json::Value::String(key) => ::std::option::Option::Some(key),",
            "        ::serde_json::Value::Object(members) if members.len() == 1 => members.keys().next(),",
            "        _ => ::std::option::Option::None,",
            "    };",
            "    key.map(::std::string::String::as_str)",
            "        .ok_or_else(|| E::custom(\"neither a string nor an object of one member\"))",
            "}",
        ],
    ),
    (
        "read_as",
        "`value`, read as what its tag or its key says it is.",
        &[
            "fn read_as<T, E>(value: ::serde_json::Value) -> ::std::result::Result<T, E>",
            "where",
            "    T: ::serde::de::DeserializeOwned,",
            "    E: ::serde::de::Error,",
            "{",
            "    ::serde_json::from_value(value).map_err(E::custom)",
            "}",
        ],
    ),
];

/// The attribute that leaves out a field that is `None`, and reads one that
/// is not there as `None`.
pub(super) const OPTIONAL: &str =
    "#[serde(default, skip_serializing_if = \"::std::option::Option::is_none\")]";

/// The attribute that reads a field that may be left out and may be null as
/// `Some(None)` where it is null.
pub(super) const SOME: &str = "#[serde(deserialize_with = \"super::_some\")]";

/// The attribute that reads a field that may be null, and must be there,
/// through serde's own reading of an `Option`: one read through a function
/// of its own is not taken as `None` where it is left out.
pub(super) const PRESENT: &str =
    "#[serde(deserialize_with = \"::serde::Deserialize::deserialize\")]";

/// What `_some` is said to do.
pub(super) const SOME_DOC: &str =
    "Reads a field that may be left out and may be null: `None` where it is
left out, as its default says, and `Some(None)` where it is null.";

/// The lines of `_some`, which reads what may be null as an `Option` and
/// gives it as one that is there.
pub(super) const SOME_FUNCTION: [&str; 7] = [
    "fn _some<'de, D, T>(deserializer: D) -> ::std::result::Result<::std::option::Option<T>, D::Error>",
    "where",
    "    D: ::serde::Deserializer<'de>,",
    "    T: ::serde::Deserialize<'de>,",
    "{",
    "    <T as ::serde::Deserialize<'de>>::deserialize(deserializer).map(::std::option::Option::Some)",
    "}",
];

/// What derives the type of a secret, whose `Debug` and `Deserialize` are
/// written out.
pub(super) const DERIVE_SECRET: [&str; 3] = [
    "::std::clone::Clone",
    "::std::cmp::PartialEq",
    "::serde::Serialize",
];

/// What the type of a secret is said to be.
pub(super) const SECRET_DOC: &str =
    "A value nothing prints: a `Debug` has what stands for it, and an error of
reading one says nothing of it. It is written in the JSON as what it is, since
that is what is sent, so the JSON itself is never for a log.";

/// The type of a secret, after its doc and its `derive`, and each `impl` of
/// it.
pub(super) const SECRET_LINES: [&str; 39] = [
    "#[serde(transparent)]",
    "pub struct _Secret<T>(T);",
    "",
    "impl<T> _Secret<T> {",
    "    /// `value`, kept out of what is printed.",
    "    pub const fn new(value: T) -> Self {",
    "        Self(value)",
    "    }",
    "",
    "    /// The value itself, for what it is for and never for a log.",
    "    pub const fn expose(&self) -> &T {",
    "        &self.0",
    "    }",
    "",
    "    /// The value itself, which is then kept no more.",
    "    pub fn into_exposed(self) -> T {",
    "        self.0",
    "    }",
    "}",
    "",
    "impl<T> ::std::fmt::Debug for _Secret<T> {",
    "    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {",
    "        f.write_str(\"[REDACTED]\")",
    "    }",
    "}",
    "",
    "impl<'de, T> ::serde::Deserialize<'de> for _Secret<T>",
    "where",
    "    T: ::serde::Deserialize<'de>,",
    "{",
    "    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>",
    "    where",
    "        D: ::serde::Deserializer<'de>,",
    "    {",
    "        <T as ::serde::Deserialize<'de>>::deserialize(deserializer)",
    "            .map(Self)",
    "            .map_err(_unsaid)",
    "    }",
    "}",
];

/// What `_unsaid` is said to do.
pub(super) const UNSAID_DOC: &str =
    "The error of reading what holds a secret, in place of serde's own, which has
the value it does not take in it.";

/// The lines of `_unsaid`.
pub(super) const UNSAID_FUNCTION: [&str; 6] = [
    "fn _unsaid<E>(_: E) -> E",
    "where",
    "    E: ::serde::de::Error,",
    "{",
    "    E::custom(\"a value that holds a secret is not of its type\")",
    "}",
];
