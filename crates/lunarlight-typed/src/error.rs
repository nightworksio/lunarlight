//! Why a type has no document that stands by itself.

use lunarlight_said::Message;

use crate::format::Unknown;
use crate::messages;

/// What is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// Two types of one name have two schemas.
    Conflict,
    /// A schema names a `format` that is not known for a value of its type.
    Format,
    /// The type's own schema is not of the type `object`.
    Shape,
    /// The document is no schema `lunarlight-schema` reads.
    Schema,
}

impl Kind {
    /// Every kind, in the order they are declared.
    pub const ALL: [Self; 4] = [Self::Conflict, Self::Format, Self::Shape, Self::Schema];

    /// The kind's name, in `snake_case`: what a caller logs and matches on.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Conflict => "conflict",
            Self::Format => "format",
            Self::Shape => "shape",
            Self::Schema => "schema",
        }
    }
}

lunarlight_named::named!(Kind);

impl Kind {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Conflict => messages::kind_conflict(),
            Self::Format => messages::kind_format(),
            Self::Shape => messages::kind_shape(),
            Self::Schema => messages::kind_schema(),
        }
    }
}

lunarlight_said::says!(Kind);

/// A type that has no document of its own, and why. It names what the type's
/// author wrote, and never a value of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    at: String,
    why: Why,
}

/// What is wrong, with what found it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Why {
    Conflict,
    Shape,
    /// The type's own schema is no JSON.
    Unread,
    /// `lunarlight-schema` refused the document.
    Refused(Box<lunarlight_schema::Error>),
    Unknown(Box<Unknown>),
}

impl Error {
    /// The type `at`, of whose name another has a second schema.
    pub(crate) fn conflict(at: &str) -> Self {
        Self::of(at, Why::Conflict)
    }

    /// The type `at`, which is no object.
    pub(crate) fn shape(at: &str) -> Self {
        Self::of(at, Why::Shape)
    }

    /// The type `at`, whose own schema is no JSON.
    pub(crate) fn unread(at: &str) -> Self {
        Self::of(at, Why::Unread)
    }

    /// The type `at`'s document, which `lunarlight-schema` refused as `error`.
    pub(crate) fn refused(at: &str, error: lunarlight_schema::Error) -> Self {
        Self::of(at, Why::Refused(Box::new(error)))
    }

    /// The type whose schema names the format `unknown`.
    pub(crate) fn unknown(unknown: Unknown) -> Self {
        Self {
            at: unknown.of().to_owned(),
            why: Why::Unknown(Box::new(unknown)),
        }
    }

    fn of(at: &str, why: Why) -> Self {
        Self {
            at: at.to_owned(),
            why,
        }
    }

    /// What is wrong, as the word [`Kind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason().name()
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        match self.why {
            Why::Conflict => Kind::Conflict,
            Why::Shape => Kind::Shape,
            Why::Unread | Why::Refused(_) => Kind::Schema,
            Why::Unknown(_) => Kind::Format,
        }
    }

    /// The name of the type it is about.
    #[must_use]
    pub fn at(&self) -> &str {
        &self.at
    }

    /// Why `lunarlight-schema` refused the document, where it did.
    #[must_use]
    pub fn schema_error(&self) -> Option<&lunarlight_schema::Error> {
        match &self.why {
            Why::Refused(error) => Some(error),
            _ => None,
        }
    }

    /// The format that is not known, where the error is of the kind
    /// [`Kind::Format`].
    #[must_use]
    pub fn format(&self) -> Option<&Unknown> {
        match &self.why {
            Why::Unknown(unknown) => Some(unknown),
            _ => None,
        }
    }
}

impl Error {
    fn message(&self) -> Message<'static> {
        let kind = self.reason();
        match self.format() {
            Some(unknown) => messages::of_format(&kind, unknown).into_owned(),
            None => messages::of_type(&kind, &self.at).into_owned(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        let refused = self.schema_error()?;
        Some(refused)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use lunarlight_said::Says;
    use lunarlight_schema::Schema;

    use super::*;

    #[test]
    fn a_kind_is_read_back_by_its_name() {
        for kind in Kind::ALL {
            assert_eq!(Kind::named(kind.name()), Some(kind));
        }
        assert_eq!(Kind::named("Conflict"), None);
        assert_eq!(Kind::nearest("conflct"), Some(Kind::Conflict));
    }

    #[test]
    fn each_kind_has_its_name_and_its_sentence() {
        let said = Kind::ALL.map(|kind| (kind.name(), kind.to_string()));
        let said = said.each_ref().map(|(name, said)| (*name, said.as_str()));
        assert_eq!(
            said,
            [
                ("conflict", "two types of one name have two schemas"),
                ("format", "the format is not one that is known"),
                ("shape", "the type is not an object"),
                ("schema", "the schema is not one that is read"),
            ]
        );
    }

    #[test]
    fn an_error_says_its_kind_and_the_type() {
        let error = Error::shape("Note");
        assert_eq!((error.reason(), error.kind()), (Kind::Shape, "shape"));
        assert_eq!(error.at(), "Note");
        assert_eq!(error.to_string(), "the type is not an object: `Note`");
        assert!(error.schema_error().is_none());
        assert!(error.format().is_none());
        assert!(error.source().is_none());
    }

    #[test]
    fn each_error_is_of_its_kind() {
        let kinds = [Error::conflict("a"), Error::shape("a"), Error::unread("a")];
        assert_eq!(
            kinds.map(|error| error.kind()),
            ["conflict", "shape", "schema"]
        );
    }

    #[test]
    fn a_format_nobody_knows_is_said_with_where_it_is() {
        let schema = r#"{"properties": {"mail": {"type": "string", "format": "emali"}}}"#;
        let unknown = Unknown::find("Contact", schema).unwrap();
        let error = Error::unknown(unknown.clone());
        assert_eq!((error.reason(), error.at()), (Kind::Format, "Contact"));
        assert_eq!(error.format(), Some(&unknown));
        assert_eq!(
            error.to_string(),
            "the format is not one that is known: `emali` at `/properties/mail/format` of \
             `Contact`; did you mean `email`?"
        );
        assert!(error.source().is_none());
    }

    #[test]
    fn a_schema_refused_is_kept_as_the_source() {
        let refused = Schema::read(r#"{"minimun": 0}"#).unwrap_err();
        let error = Error::refused("Note", refused.clone());
        assert_eq!((error.reason(), error.at()), (Kind::Schema, "Note"));
        assert_eq!(error.schema_error(), Some(&refused));
        assert_eq!(
            error.source().map(ToString::to_string),
            Some(refused.to_string())
        );
    }

    #[test]
    fn what_is_said_has_an_id() {
        let ids = Kind::ALL.map(|kind| kind.said().id().to_owned());
        assert_eq!(
            ids,
            [
                "typed.kind.conflict",
                "typed.kind.format",
                "typed.kind.shape",
                "typed.kind.schema"
            ]
        );
        assert_eq!(Error::shape("Note").said().id(), "typed.of_type");
        for (format, id) in [
            ("emali", "typed.format.meant"),
            ("phone", "typed.format.listed"),
        ] {
            let schema = format!(r#"{{"type": "string", "format": "{format}"}}"#);
            let unknown = Unknown::find("Note", &schema).unwrap();
            assert_eq!(unknown.said().id(), id);
            assert_eq!(Error::unknown(unknown).said().id(), "typed.of_format");
        }
    }
}
