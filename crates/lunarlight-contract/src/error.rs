//! Why an operation is not taken into a contract, a contract not read
//! back, or a client not written, and where.

use lunarlight_said::{Message, Says};
use lunarlight_shown::Shown;
use lunarlight_typed::Unknown;

use crate::messages;

/// What is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// An operation is described for a method and a template the
    /// application routes nothing to.
    Unrouted,
    /// Two operations have one name, or one method and template whatever
    /// their parameters are named.
    Repeated,
    /// A name is not one every client can write: an operation's or a
    /// parameter's holds no word, or names what a client keeps for itself,
    /// or a type's is not written as every language writes a type's name.
    Name,
    /// A template is not a path template.
    Template,
    /// A status is not a success, `2xx`, or one an operation declines a
    /// request on is not an error of the request, `4xx`, or is told beside a
    /// stream of events or a file.
    Status,
    /// A parameter of the query is given twice, or shares a name with one
    /// of the path, or is named `body`, the name of the body's own, or
    /// `idempotency_key` where the operation is asked with one; or a
    /// template names the parameters of a route otherwise than another
    /// operation of that route does, which `OpenAPI` takes as two paths
    /// that cannot be told apart.
    Parameter,
    /// Two types of one name have two schemas, or two problems an operation
    /// refuses with are of one code and two statuses, or of two codes a
    /// client writes alike.
    Conflict,
    /// A `$ref` names something but a type of the contract,
    /// `#/$defs/Name`.
    Reference,
    /// A type's schema is not one `lunarlight-schema` reads into types.
    Schema,
    /// A body or an answer, or each item of one that is a list, is of a
    /// type that is not an object, or one of a few objects, each named or
    /// of one member of its own: one that can gain a field without breaking
    /// a client.
    Shape,
    /// A document is not an `OpenAPI` document this crate writes.
    Unread,
    /// A PHP namespace is not written as PHP writes one.
    Namespace,
    /// A body is read by a method that carries none, `GET`, `HEAD` or
    /// `TRACE`, or an answer is given with a status or to a method that
    /// carries none, `204`, `205` or `HEAD`.
    Body,
    /// Two names of the contract's types are written alike by the language a
    /// client is written in.
    Collided,
    /// A client is asked for in a language none is written in: one that is
    /// none of the generator's own
    /// ([`Generator::LANGUAGES`](lunarlight_codegen::Generator::LANGUAGES)).
    Language,
    /// A credential's header is not named as RFC 9110 names a field, or is
    /// one a client or HTTP writes itself, `accept` or `content-type`.
    Header,
    /// A document of any writer is of a version of `OpenAPI` that is not
    /// read: any but 3.2, 3.1 and 3.0.
    Version,
    /// A document is longer, or holds more operations, more webhooks or more
    /// parts a contract does not hold, than it is read with, as
    /// [`Limits`](crate::Limits) say.
    TooLarge,
    /// The content type of a file is not a type and a subtype as RFC 9110
    /// writes a media type, without parameters, or is one a contract
    /// answers in a form of its own: JSON, which `application/json` and
    /// each media type of the suffix `+json` are, or `text/event-stream`.
    Media,
    /// A type's schema names a `format` that is not one the contract knows
    /// for a value of its type: a string's is one a body is held to, a
    /// whole number's a width a client reads, a number's `float` or
    /// `double`.
    Format,
    /// The kind of a rule is not a word in `snake_case`, or is a keyword a
    /// schema's own places are named for.
    Rule,
    /// An operation is said to go otherwise than its route is in the
    /// application: a client would read one day in the document and another
    /// in an answer.
    Retirement,
    /// An operation is said to be asked with an `Idempotency-Key` otherwise
    /// than its route is in the application: a client would send none where
    /// it is refused for it, or think a request safe to send again.
    IdempotencyKey,
    /// The refusal of what an application takes before it looks for a route
    /// is not named, and an operation of a route it is taken of is described;
    /// or it is named, and the application takes nothing first.
    AdmittedFirst,
}

impl Kind {
    /// Every kind, in the order they are declared.
    pub const ALL: [Self; 24] = [
        Self::Unrouted,
        Self::Repeated,
        Self::Name,
        Self::Template,
        Self::Status,
        Self::Parameter,
        Self::Conflict,
        Self::Reference,
        Self::Schema,
        Self::Shape,
        Self::Unread,
        Self::Namespace,
        Self::Body,
        Self::Collided,
        Self::Language,
        Self::Header,
        Self::Version,
        Self::TooLarge,
        Self::Media,
        Self::Format,
        Self::Rule,
        Self::Retirement,
        Self::IdempotencyKey,
        Self::AdmittedFirst,
    ];

    /// The kind's name, in `snake_case`: what a caller logs and matches on.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unrouted => "unrouted",
            Self::Repeated => "repeated",
            Self::Name => "name",
            Self::Template => "template",
            Self::Status => "status",
            Self::Parameter => "parameter",
            Self::Conflict => "conflict",
            Self::Reference => "reference",
            Self::Schema => "schema",
            Self::Shape => "shape",
            Self::Unread => "unread",
            Self::Namespace => "namespace",
            Self::Body => "body",
            Self::Collided => "collided",
            Self::Language => "language",
            Self::Header => "header",
            Self::Version => "version",
            Self::TooLarge => "too_large",
            Self::Media => "media",
            Self::Format => "format",
            Self::Rule => "rule",
            Self::Retirement => "retirement",
            Self::IdempotencyKey => "idempotency_key",
            Self::AdmittedFirst => "admitted_first",
        }
    }
}

impl Kind {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Unrouted => messages::kind_unrouted(),
            Self::Repeated => messages::kind_repeated(),
            Self::Name => messages::kind_name(),
            Self::Template => messages::kind_template(),
            Self::Status => messages::kind_status(),
            Self::Parameter => messages::kind_parameter(),
            Self::Conflict => messages::kind_conflict(),
            Self::Reference => messages::kind_reference(),
            Self::Schema => messages::kind_schema(),
            Self::Shape => messages::kind_shape(),
            Self::Unread => messages::kind_unread(),
            Self::Namespace => messages::kind_namespace(),
            Self::Body => messages::kind_body(),
            Self::Collided => messages::kind_collided(),
            Self::Language => messages::kind_language(),
            Self::Header => messages::kind_header(),
            Self::Version => messages::kind_version(),
            Self::TooLarge => messages::kind_too_large(),
            Self::Media => messages::kind_media(),
            Self::Format => messages::kind_format(),
            Self::Rule => messages::kind_rule(),
            Self::Retirement => messages::kind_retirement(),
            Self::IdempotencyKey => messages::kind_idempotency_key(),
            Self::AdmittedFirst => messages::kind_admitted_first(),
        }
    }
}

lunarlight_said::says!(Kind);

/// An operation that is not taken, a contract that is not read back, or a
/// client that is not written, with where it is: an operation's or a
/// type's name, a parameter's, a place in a document, or each two names
/// that a client would write alike. It names what the
/// application wrote, and never a value a request carries.
///
/// One of the kind [`Kind::Format`] says the format, where it is in its
/// type's schema, and the one it most likely meant, in place of the type's
/// name alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    reason: Kind,
    at: String,
    schema: Option<Box<lunarlight_schema::Error>>,
    format: Option<Box<Unknown>>,
}

impl Error {
    /// An error of `reason` at `at`: as a framework that holds a contract to
    /// its application's routes refuses an operation, of the kind
    /// [`Kind::Unrouted`] at its method and template, say.
    #[must_use]
    pub fn new(reason: Kind, at: &str) -> Self {
        Self {
            reason,
            at: at.to_owned(),
            schema: None,
            format: None,
        }
    }

    /// The type `at`'s schema, which `lunarlight-schema` refused as `error`.
    pub(crate) fn schema(at: &str, error: lunarlight_schema::Error) -> Self {
        Self {
            reason: Kind::Schema,
            at: at.to_owned(),
            schema: Some(Box::new(error)),
            format: None,
        }
    }

    /// The format `unknown` says a type's schema names, which the contract
    /// does not know.
    pub(crate) fn unknown(unknown: Unknown) -> Self {
        Self {
            reason: Kind::Format,
            at: unknown.of().to_owned(),
            schema: None,
            format: Some(Box::new(unknown)),
        }
    }

    /// What is wrong, as the word [`Kind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.reason
    }

    /// Where: the name of the operation, the type or the parameter, a JSON
    /// Pointer into the document read, or what `lunarlight-codegen` says of
    /// each two names it writes alike.
    #[must_use]
    pub fn at(&self) -> &str {
        &self.at
    }

    /// Why `lunarlight-schema` refused the schema, where it did.
    #[must_use]
    pub fn schema_error(&self) -> Option<&lunarlight_schema::Error> {
        self.schema.as_deref()
    }

    /// The format the contract does not know, where the error is of the
    /// kind [`Kind::Format`].
    #[must_use]
    pub fn format(&self) -> Option<&Unknown> {
        self.format.as_deref()
    }
}

/// A type's document that is not written, as the contract refuses the type.
impl From<lunarlight_typed::Error> for Error {
    fn from(error: lunarlight_typed::Error) -> Self {
        let kind = match error.reason() {
            lunarlight_typed::Kind::Conflict => Kind::Conflict,
            lunarlight_typed::Kind::Format => Kind::Format,
            lunarlight_typed::Kind::Shape => Kind::Shape,
            _ => Kind::Schema,
        };
        Self {
            reason: kind,
            at: error.at().to_owned(),
            schema: error.schema_error().cloned().map(Box::new),
            format: error.format().cloned().map(Box::new),
        }
    }
}

impl Error {
    /// The kind, and where. A document names its operations and its types as
    /// whoever wrote it chose, so where is shown with nothing hidden in it,
    /// and is private.
    fn message(&self) -> Message<'static> {
        match &self.format {
            Some(unknown) => placed(&self.reason, &unknown.to_string()),
            None => placed(&self.reason, &self.at),
        }
    }
}

lunarlight_said::says!(Error);

/// `what` at `at`, a place or a name a document gave.
pub(crate) fn placed(what: &dyn Says, at: &str) -> Message<'static> {
    messages::part_at(what, &Shown(at).to_string()).into_owned()
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.schema
            .as_deref()
            .map(|error| error as &(dyn std::error::Error + 'static))
    }
}

#[cfg(test)]
mod tests;
