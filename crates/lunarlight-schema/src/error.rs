//! Why a schema is not taken, or a check not finished, and where.

use std::fmt;

use lunarlight_said::Message;

use crate::messages;

/// Which of the [`Limits`](crate::Limits) a schema, a document or a check
/// passed, named so that a caller can raise the one it chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Bound {
    /// The bytes of a document, a schema or the value checked.
    Bytes,
    /// The arrays and objects open at once in a document.
    Depth,
    /// The documents one schema is read from.
    Documents,
    /// The schemas in all the documents together.
    Schemas,
    /// The instructions one pattern compiles to.
    Pattern,
    /// The digits of a `multipleOf` that are divided by exactly.
    Digits,
    /// The schemas applied within each other, in a check or a model.
    Nesting,
}

impl Bound {
    /// Every bound, in the order they are declared.
    pub const ALL: [Self; 7] = [
        Self::Bytes,
        Self::Depth,
        Self::Documents,
        Self::Schemas,
        Self::Pattern,
        Self::Digits,
        Self::Nesting,
    ];

    /// The bound's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bytes => "bytes",
            Self::Depth => "depth",
            Self::Documents => "documents",
            Self::Schemas => "schemas",
            Self::Pattern => "pattern",
            Self::Digits => "digits",
            Self::Nesting => "nesting",
        }
    }
}

/// What is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// A document, or the value checked, is not JSON, for the reason
    /// `lunarlight-json` names: a bound of its reader is this crate's
    /// [`TooLarge`](Self::TooLarge) or [`TooDeep`](Self::TooDeep).
    Json(lunarlight_json::Kind),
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
    /// A document or the value checked is longer than its bytes, there are
    /// more documents or schemas than the limits take, a pattern compiles to
    /// more instructions, or a `multipleOf` has more digits than are divided
    /// by exactly.
    TooLarge {
        /// Which of the limits it passed.
        what: Bound,
        /// What that limit is set to.
        limit: usize,
    },
    /// A document nests deeper than its [`Depth`](Bound::Depth), or a check
    /// or a model applies more schemas within each other than its
    /// [`Nesting`](Bound::Nesting).
    TooDeep {
        /// Which of the limits it passed.
        what: Bound,
        /// What that limit is set to.
        limit: usize,
    },
    /// A check, or reading a model, does more work than the limits take.
    TooMuch {
        /// The most work the limits take.
        limit: u64,
    },
    /// A schema uses a keyword or a shape that has no place in a model of
    /// types: `not`, a condition, a pattern of property names, the
    /// schema `false`, or a schema that holds itself and has no name.
    Unmodelled,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects. A text
    /// that is not JSON is named as `lunarlight-json` names its reason.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Json(kind) => kind.name(),
            Self::Untaken => "untaken",
            Self::Dialect => "dialect",
            Self::Invalid => "invalid",
            Self::Pattern => "pattern",
            Self::Remote => "remote",
            Self::Unresolved => "unresolved",
            Self::Duplicate => "duplicate",
            Self::Cycle => "cycle",
            Self::TooLarge { .. } => "too_large",
            Self::TooDeep { .. } => "too_deep",
            Self::TooMuch { .. } => "too_much",
            Self::Unmodelled => "unmodelled",
        }
    }

    /// Whether a limit was passed, which the caller may raise, rather than
    /// the schema or the value being wrong.
    #[must_use]
    pub const fn is_bound(self) -> bool {
        matches!(
            self,
            Self::TooLarge { .. } | Self::TooDeep { .. } | Self::TooMuch { .. }
        )
    }

    /// The JSON reader's `kind`, a bound as this crate's own.
    pub(crate) const fn json(kind: lunarlight_json::Kind) -> Self {
        match kind {
            lunarlight_json::Kind::TooLarge { limit } => Self::TooLarge {
                what: Bound::Bytes,
                limit,
            },
            lunarlight_json::Kind::TooDeep { limit } => Self::TooDeep {
                what: Bound::Depth,
                limit,
            },
            other => Self::Json(other),
        }
    }
}

impl Kind {
    fn message(self) -> Message<'static> {
        match self {
            Self::Json(kind) => Message::of(&kind).into_owned(),
            Self::Untaken => messages::kind_untaken(),
            Self::Dialect => messages::kind_dialect(),
            Self::Invalid => messages::kind_invalid(),
            Self::Pattern => messages::kind_pattern(),
            Self::Remote => messages::kind_remote(),
            Self::Unresolved => messages::kind_unresolved(),
            Self::Duplicate => messages::kind_duplicate(),
            Self::Cycle => messages::kind_cycle(),
            Self::TooLarge { limit, .. } => messages::kind_too_large(limit),
            Self::TooDeep { limit, .. } => messages::kind_too_deep(limit),
            Self::TooMuch { limit } => messages::kind_too_much(limit),
            Self::Unmodelled => messages::kind_unmodelled(),
        }
    }
}

lunarlight_said::says!(Kind);

/// A schema that is not taken, a check that was not finished, or a model
/// that was not read, with where it is.
///
/// The place is in a schema, which its author wrote: the name of its
/// document and a JSON Pointer within it. Of a text the JSON reader refuses,
/// the value checked among them, an error names the line and the byte it is
/// at and nothing else, as a value may hold a credential.
#[derive(Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    document: Option<String>,
    at: String,
    keyword: Option<String>,
    /// The byte and the line a text is refused at, by the JSON reader.
    place: Option<(usize, usize)>,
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
            place: None,
        }
    }

    /// A text the JSON reader refuses, as `refused` names it and where: the
    /// document named `document`, or the value checked where that is
    /// `None`. A bound of the reader is this crate's own.
    pub(crate) fn json(document: Option<&str>, refused: &lunarlight_json::Error) -> Self {
        Self {
            kind: Kind::json(refused.reason()),
            document: document.map(str::to_owned),
            at: String::new(),
            keyword: None,
            place: Some((refused.at(), refused.line())),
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
            place: None,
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
    /// a text the JSON reader refuses, and for the document's own value.
    #[must_use]
    pub fn at(&self) -> &str {
        &self.at
    }

    /// The keyword it is about, where it is about one.
    #[must_use]
    pub fn keyword(&self) -> Option<&str> {
        self.keyword.as_deref()
    }

    /// For a text the JSON reader refuses, the byte it was refused at,
    /// counted from 0.
    #[must_use]
    pub const fn offset(&self) -> Option<usize> {
        match self.place {
            Some((offset, _)) => Some(offset),
            None => None,
        }
    }

    /// For a text the JSON reader refuses, the line it was refused on,
    /// counted from 1 on the lines JSON has.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        match self.place {
            Some((_, line)) => Some(line),
            None => None,
        }
    }
}

impl Error {
    fn message(&self) -> Message<'_> {
        match (&self.document, self.place) {
            (Some(document), Some((offset, line))) => {
                messages::place_schema_byte(&self.kind, document, line, offset)
            }
            (None, Some((offset, line))) => messages::place_value_byte(&self.kind, line, offset),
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
            .field("offset", &self.place.map(|(offset, _)| offset))
            .field("line", &self.place.map(|(_, line)| line))
            .finish()
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use lunarlight_json::{Options, parse};
    use lunarlight_said::Says as _;

    use super::*;

    /// One kind of each name, a bound of each limit among them.
    const KINDS: [Kind; 13] = [
        Kind::Json(lunarlight_json::Kind::End),
        Kind::Untaken,
        Kind::Dialect,
        Kind::Invalid,
        Kind::Pattern,
        Kind::Remote,
        Kind::Unresolved,
        Kind::Duplicate,
        Kind::Cycle,
        Kind::TooLarge {
            what: Bound::Schemas,
            limit: 2,
        },
        Kind::TooDeep {
            what: Bound::Nesting,
            limit: 3,
        },
        Kind::TooMuch { limit: 4 },
        Kind::Unmodelled,
    ];

    /// The JSON reader's refusal of `text`, within `options`.
    fn refused(text: &str, options: &Options) -> lunarlight_json::Error {
        let Err(refused) = parse(text, options) else {
            panic!("{text:?} is read");
        };
        refused
    }

    #[test]
    fn every_kind_has_a_name_of_its_own() {
        let names: Vec<&str> = KINDS.iter().map(|kind| kind.name()).collect();
        assert_eq!(
            names,
            [
                "end",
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
        let mut said: Vec<String> = KINDS.iter().map(ToString::to_string).collect();
        said.sort();
        said.dedup();
        assert_eq!(said.len(), KINDS.len());
        let bounds: Vec<&str> = Bound::ALL.iter().map(|bound| bound.name()).collect();
        assert_eq!(
            bounds,
            [
                "bytes",
                "depth",
                "documents",
                "schemas",
                "pattern",
                "digits",
                "nesting"
            ]
        );
    }

    #[test]
    fn a_bound_says_its_limit_and_is_told_from_a_fault() {
        let said: Vec<String> = KINDS[9..12].iter().map(ToString::to_string).collect();
        assert_eq!(
            said,
            [
                "the schema or the text is past its limit of 2",
                "the schema or the text nests past its limit of 3",
                "the check does more work than its limit of 4",
            ]
        );
        let bounds: Vec<bool> = KINDS.iter().map(|kind| kind.is_bound()).collect();
        let mut expected = [false; 13];
        expected[9..12].fill(true);
        assert_eq!(bounds, expected);
    }

    #[test]
    fn a_bound_of_the_json_reader_is_this_crate_s_own() {
        use lunarlight_json::Kind as Json;
        assert_eq!(
            [
                Kind::json(Json::TooLarge { limit: 5 }),
                Kind::json(Json::TooDeep { limit: 6 }),
                Kind::json(Json::Trailing),
            ],
            [
                Kind::TooLarge {
                    what: Bound::Bytes,
                    limit: 5
                },
                Kind::TooDeep {
                    what: Bound::Depth,
                    limit: 6
                },
                Kind::Json(Json::Trailing),
            ]
        );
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
        assert_eq!((error.offset(), error.line()), (None, None));
        assert_eq!(
            error.to_string(),
            "the keyword is not one this reader takes: `minimun`, in \"a.json\" at \
             \"/properties/x/minimun\""
        );
        assert_eq!(
            format!("{error:?}"),
            "Error { kind: \"untaken\", document: Some(\"a.json\"), at: \
             \"/properties/x/minimun\", keyword: Some(\"minimun\"), offset: None, line: None }"
        );
    }

    #[test]
    fn a_text_the_json_reader_refuses_keeps_its_kind_and_its_place() {
        let options = Options::new();
        let schema = Error::json(Some("a.json"), &refused("{\n\"a\" 1}", &options));
        assert_eq!(
            (schema.kind(), schema.line(), schema.offset()),
            ("unexpected", Some(2), Some(6))
        );
        assert_eq!(
            schema.to_string(),
            "a character stands where JSON allows none, in \"a.json\" on line 2 at byte 6"
        );
        let value = Error::json(None, &refused("[", &options));
        assert_eq!(value.document(), None);
        assert_eq!(
            value.to_string(),
            "the text ends before the value does, in the value checked on line 1 at byte 1"
        );
        let deep = Error::json(
            None,
            &refused(
                "[[",
                &Options::new().limits(lunarlight_json::Limits::new().depth(1)),
            ),
        );
        assert_eq!(
            (deep.reason(), deep.offset()),
            (
                Kind::TooDeep {
                    what: Bound::Depth,
                    limit: 1
                },
                Some(1)
            )
        );
        let unfinished = Error::unfinished(Kind::TooMuch { limit: 9 });
        assert_eq!(
            (
                unfinished.document(),
                unfinished.at(),
                unfinished.keyword(),
                unfinished.line()
            ),
            (None, "", None, None)
        );
        assert_eq!(
            unfinished.to_string(),
            "the check does more work than its limit of 9, in the value checked"
        );
    }

    /// The place is in a schema, whose author may be a stranger, so its texts
    /// are private; what is wrong, a line and a byte are for whoever reads it.
    #[test]
    fn what_an_error_says_names_its_kind_and_keeps_its_place_private() {
        let what = |kind: Kind| kind.said().json();
        let end = refused("[", &Options::new());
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
                Error::json(Some("a.json"), &end),
                "schema_byte",
                r#","document":null,"line":1,"byte":1"#,
            ),
            (
                Error::json(None, &end),
                "value_byte",
                r#","line":1,"byte":1"#,
            ),
            (Error::unfinished(Kind::TooMuch { limit: 9 }), "value", ""),
        ] {
            let what = what(error.reason());
            assert_eq!(
                error.said().json(),
                format!(r#"{{"id":"schema.place.{id}","arguments":{{"what":{what}{more}}}}}"#)
            );
        }
        for kind in KINDS.into_iter().skip(1) {
            assert_eq!(kind.said().id(), format!("schema.kind.{}", kind.name()));
        }
        assert_eq!(KINDS[0].said().id(), "json.kind.end");
        assert_eq!(
            Error::new(Kind::Remote, "a.json", "/x", None).to_string(),
            "the reference names a document that was not handed over, in \"a.json\" at \"/x\""
        );
    }
}
