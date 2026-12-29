//! Why a schema is not taken, or a check not finished, and where.

use std::fmt;

use lunarlight_said::Message;

use crate::messages;

/// What is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// A document, or the value checked, is not JSON within the limits.
    Json,
    /// A schema uses a keyword that is not one of [`KEYWORDS`](crate::KEYWORDS):
    /// a misspelling, a keyword of another dialect, or one of the five of
    /// 2020-12 that are not taken.
    Untaken,
    /// `$schema` names a dialect other than 2020-12.
    Dialect,
    /// A keyword holds what it does not take: a `type` that names no type,
    /// a negative `minLength`, a schema that is neither an object nor a
    /// boolean, an `$id` with a fragment.
    Invalid,
    /// A pattern is not a regular expression, or uses a part of one that is
    /// not taken: lookaround, a backreference or a Unicode property.
    Pattern,
    /// A `$ref` names a document that was not handed over. Nothing is
    /// fetched.
    Remote,
    /// A `$ref` names a document that was handed over, but no schema in it:
    /// a pointer to nothing, or an anchor it does not have.
    Unresolved,
    /// Two documents or schemas have one URI, an object has a key twice, a
    /// document has an anchor twice, or a model two types of one name.
    Duplicate,
    /// A schema reaches itself through `$ref`, `allOf`, `anyOf`, `oneOf`,
    /// `not`, `if`, `then`, `else` or `dependentSchemas` without reading
    /// into the value, so a check would never end.
    Cycle,
    /// There are more documents or schemas than the limits take, a pattern
    /// compiles to more instructions, or a `multipleOf` has more digits
    /// than are divided by exactly.
    TooLarge,
    /// A check applies more schemas within each other than the limits take.
    TooDeep,
    /// A check, or reading a model, does more work than the limits take.
    TooMuch,
    /// A schema uses a keyword or a shape that has no place in a model of
    /// types: `not`, a condition, a pattern of property names, the
    /// schema `false`, or a schema that holds itself and has no name.
    Unmodelled,
}

impl Kind {
    /// Every kind, in the order they are declared.
    pub const ALL: [Self; 13] = [
        Self::Json,
        Self::Untaken,
        Self::Dialect,
        Self::Invalid,
        Self::Pattern,
        Self::Remote,
        Self::Unresolved,
        Self::Duplicate,
        Self::Cycle,
        Self::TooLarge,
        Self::TooDeep,
        Self::TooMuch,
        Self::Unmodelled,
    ];

    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Untaken => "untaken",
            Self::Dialect => "dialect",
            Self::Invalid => "invalid",
            Self::Pattern => "pattern",
            Self::Remote => "remote",
            Self::Unresolved => "unresolved",
            Self::Duplicate => "duplicate",
            Self::Cycle => "cycle",
            Self::TooLarge => "too_large",
            Self::TooDeep => "too_deep",
            Self::TooMuch => "too_much",
            Self::Unmodelled => "unmodelled",
        }
    }
}

impl Kind {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Json => messages::kind_json(),
            Self::Untaken => messages::kind_untaken(),
            Self::Dialect => messages::kind_dialect(),
            Self::Invalid => messages::kind_invalid(),
            Self::Pattern => messages::kind_pattern(),
            Self::Remote => messages::kind_remote(),
            Self::Unresolved => messages::kind_unresolved(),
            Self::Duplicate => messages::kind_duplicate(),
            Self::Cycle => messages::kind_cycle(),
            Self::TooLarge => messages::kind_too_large(),
            Self::TooDeep => messages::kind_too_deep(),
            Self::TooMuch => messages::kind_too_much(),
            Self::Unmodelled => messages::kind_unmodelled(),
        }
    }
}

lunarlight_said::says!(Kind);

/// A schema that is not taken, a check that was not finished, or a model
/// that was not read, with where it is.
///
/// The place is in a schema, which its author wrote: the name of its
/// document and a JSON Pointer within it. Of the value checked, an error
/// names the byte it is at and nothing else, as a value may hold a
/// credential.
#[derive(Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    document: Option<String>,
    at: String,
    keyword: Option<String>,
    offset: Option<usize>,
}

impl Error {
    /// An error of `kind` at `at` in the document named `document`, about
    /// `keyword` where it names one.
    pub(crate) fn new(kind: Kind, document: &str, at: &str, keyword: Option<&str>) -> Self {
        Self {
            kind,
            document: Some(document.to_owned()),
            at: at.to_owned(),
            keyword: keyword.map(str::to_owned),
            offset: None,
        }
    }

    /// A text that is not JSON: the document named `document`, or the value
    /// checked where that is `None`, refused at the byte `offset`.
    pub(crate) fn json(document: Option<&str>, offset: usize) -> Self {
        Self {
            kind: Kind::Json,
            document: document.map(str::to_owned),
            at: String::new(),
            keyword: None,
            offset: Some(offset),
        }
    }

    /// A check that was not finished: it is about the check, and names no
    /// place in a schema or in the value.
    pub(crate) const fn unfinished(kind: Kind) -> Self {
        Self {
            kind,
            document: None,
            at: String::new(),
            keyword: None,
            offset: None,
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// The kind's name, in `snake_case`, as [`Kind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The name of the document it is in, as the caller gave it, or `None`
    /// where it is about the value checked.
    #[must_use]
    pub fn document(&self) -> Option<&str> {
        self.document.as_deref()
    }

    /// The JSON Pointer of the place in the document: the keyword where it
    /// is about one, the schema where it is about a whole schema. Empty for
    /// a text that is not JSON, and for the document's own value.
    #[must_use]
    pub fn at(&self) -> &str {
        &self.at
    }

    /// The keyword it is about, where it is about one.
    #[must_use]
    pub fn keyword(&self) -> Option<&str> {
        self.keyword.as_deref()
    }

    /// For a text that is not JSON, the byte it was refused at.
    #[must_use]
    pub const fn offset(&self) -> Option<usize> {
        self.offset
    }
}

impl Error {
    fn message(&self) -> Message<'_> {
        match (&self.document, self.offset) {
            (Some(document), Some(offset)) => {
                messages::place_schema_byte(&self.kind, document, offset)
            }
            (None, Some(offset)) => messages::place_value_byte(&self.kind, offset),
            (Some(document), None) => match &self.keyword {
                Some(keyword) => messages::place_keyword(&self.kind, keyword, document, &self.at),
                None => messages::place_schema(&self.kind, document, &self.at),
            },
            (None, None) => messages::place_value(&self.kind),
        }
    }
}

lunarlight_said::says!(Error);

/// As [`Display`](fmt::Display) writes it, which names places and never a
/// value of the document checked.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind.name())
            .field("document", &self.document)
            .field("at", &self.at)
            .field("keyword", &self.keyword)
            .field("offset", &self.offset)
            .finish()
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    #[test]
    fn every_kind_has_a_name_of_its_own() {
        let names: Vec<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
        assert_eq!(
            names,
            [
                "json",
                "untaken",
                "dialect",
                "invalid",
                "pattern",
                "remote",
                "unresolved",
                "duplicate",
                "cycle",
                "too_large",
                "too_deep",
                "too_much",
                "unmodelled",
            ]
        );
        let mut said: Vec<String> = Kind::ALL.iter().map(ToString::to_string).collect();
        said.sort();
        said.dedup();
        assert_eq!(said.len(), Kind::ALL.len());
    }

    #[test]
    fn an_error_names_its_place_and_keyword() {
        let error = Error::new(
            Kind::Untaken,
            "a.json",
            "/properties/x/minimun",
            Some("minimun"),
        );
        assert_eq!(error.reason(), Kind::Untaken);
        assert_eq!(error.kind(), "untaken");
        assert_eq!(error.document(), Some("a.json"));
        assert_eq!(error.at(), "/properties/x/minimun");
        assert_eq!(error.keyword(), Some("minimun"));
        assert_eq!(error.offset(), None);
        assert_eq!(
            error.to_string(),
            "the keyword is not one this reader takes: `minimun`, in \"a.json\" at \
             \"/properties/x/minimun\""
        );
        assert_eq!(
            format!("{error:?}"),
            "Error { kind: \"untaken\", document: Some(\"a.json\"), at: \
             \"/properties/x/minimun\", keyword: Some(\"minimun\"), offset: None }"
        );
    }

    #[test]
    fn a_text_that_is_not_json_is_named_by_its_byte() {
        let schema = Error::json(Some("a.json"), 3);
        assert_eq!((schema.kind(), schema.offset()), ("json", Some(3)));
        assert_eq!(
            schema.to_string(),
            "the text is not JSON within the limits, in \"a.json\" at byte 3"
        );
        let value = Error::json(None, 7);
        assert_eq!(value.document(), None);
        assert_eq!(
            value.to_string(),
            "the text is not JSON within the limits, in the value checked at byte 7"
        );
        let deep = Error::unfinished(Kind::TooDeep);
        assert_eq!(
            (deep.document(), deep.at(), deep.keyword()),
            (None, "", None)
        );
        assert_eq!(
            deep.to_string(),
            "the check nests deeper than the limits take, in the value checked"
        );
    }

    /// The place is in a schema, whose author may be a stranger, so its texts
    /// are private; what is wrong and a byte are for whoever reads it.
    #[test]
    fn what_an_error_says_names_its_kind_and_keeps_its_place_private() {
        let what = |kind: Kind| {
            format!(
                r#""what":{{"id":"schema.kind.{}","arguments":{{}}}}"#,
                kind.name()
            )
        };
        for (error, id, more) in [
            (
                Error::new(Kind::Remote, "a.json", "/x", None),
                "schema",
                r#","document":null,"at":null"#,
            ),
            (
                Error::new(Kind::Untaken, "a.json", "/x", Some("x")),
                "keyword",
                r#","keyword":null,"document":null,"at":null"#,
            ),
            (
                Error::json(Some("a.json"), 3),
                "schema_byte",
                r#","document":null,"byte":3"#,
            ),
            (Error::json(None, 7), "value_byte", r#","byte":7"#),
            (Error::unfinished(Kind::TooMuch), "value", ""),
        ] {
            let what = what(error.reason());
            assert_eq!(
                error.said().json(),
                format!(r#"{{"id":"schema.place.{id}","arguments":{{{what}{more}}}}}"#)
            );
        }
        for kind in Kind::ALL {
            assert_eq!(kind.said().id(), format!("schema.kind.{}", kind.name()));
        }
        assert_eq!(
            Error::new(Kind::Remote, "a.json", "/x", None).to_string(),
            "the reference names a document that was not handed over, in \"a.json\" at \"/x\""
        );
    }
}
