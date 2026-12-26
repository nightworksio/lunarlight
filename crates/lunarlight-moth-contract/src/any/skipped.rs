//! What a document says that a contract read from it does not, and why.

use std::fmt;

use crate::error::Error;

/// Why a part of a document is not in the contract read from it, or a part
/// of a contract not in the document written of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// A part a contract holds nothing of, which no client is written
    /// from: servers, tags, a summary, examples, callbacks, links, the
    /// headers of a response, an extension, a webhook that is not JSON of a
    /// component.
    Unheld,
    /// An operation the contract cannot hold, one of a method it does not
    /// know among them, left out whole: its
    /// [`error`](Skipped::error) says what of it is not taken.
    Operation,
    /// A parameter of a header or a cookie, or one that is not written as
    /// a parameter is, left out of its operation; but an `Idempotency-Key`
    /// of an operation that is refused for it as Moth refuses one is held.
    Parameter,
    /// A parameter's schema that says more than a text or texts repeated:
    /// the parameter is kept, as the text a request writes it as.
    ParameterSchema,
    /// A body a request may leave out, kept as one every request sends.
    OptionalBody,
    /// A body or an answer of another media type, left out beside the one
    /// read.
    MediaType,
    /// A body or an answer of a media type of the structured suffix
    /// `+json`, `application/vnd.api+json`, read as the JSON it is: a
    /// client sends it and asks for it as `application/json`, which a
    /// service that holds to its own media type refuses.
    SentAsJson,
    /// What an operation answers with on a status of no success, where it
    /// names no problem by its code, left out: a client reads each as an
    /// error whatever it carries.
    Response,
    /// A scheme of security or a requirement of one that is not the one
    /// credential a contract is guarded by, left out.
    Security,
    /// A reference to outside the document, to no component of its kind,
    /// or through more references than are followed: what holds it is
    /// left out.
    Reference,
    /// A keyword of a schema that JSON Schema 2020-12 does not have, left
    /// out of its type.
    Keyword,
    /// A type whose schema does not read as types, left out: its
    /// [`error`](Skipped::error) says why.
    Schema,
    /// A part of a contract that the version of `OpenAPI` a document is
    /// written in has no word for, left out of the document, as
    /// [`Contract::unsaid`](crate::Contract::unsaid) lists each: no reader
    /// says it of a document.
    Unsaid,
}

impl Reason {
    /// Every reason, in the order they are declared.
    pub const ALL: [Self; 13] = [
        Self::Unheld,
        Self::Operation,
        Self::Parameter,
        Self::ParameterSchema,
        Self::OptionalBody,
        Self::MediaType,
        Self::SentAsJson,
        Self::Response,
        Self::Security,
        Self::Reference,
        Self::Keyword,
        Self::Schema,
        Self::Unsaid,
    ];

    /// The reason's name, in `snake_case`: what a generator shows, and
    /// matches on to fail.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unheld => "unheld",
            Self::Operation => "operation",
            Self::Parameter => "parameter",
            Self::ParameterSchema => "parameter_schema",
            Self::OptionalBody => "optional_body",
            Self::MediaType => "media_type",
            Self::SentAsJson => "sent_as_json",
            Self::Response => "response",
            Self::Security => "security",
            Self::Reference => "reference",
            Self::Keyword => "keyword",
            Self::Schema => "schema",
            Self::Unsaid => "unsaid",
        }
    }

    /// Whether a client written from the contract calls the service
    /// otherwise than the document says for it: an operation, a parameter
    /// or a type is missing, a credential is not sent, or JSON of a media
    /// type of its own is sent as `application/json`. The other
    /// reasons leave each call as it is written.
    #[must_use]
    pub const fn narrows(self) -> bool {
        matches!(
            self,
            Self::Operation
                | Self::Parameter
                | Self::SentAsJson
                | Self::Security
                | Self::Reference
                | Self::Schema
        )
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unheld => "a contract holds no such part",
            Self::Operation => "the operation is not one a contract holds",
            Self::Parameter => "the parameter is of no path and no query",
            Self::ParameterSchema => "the parameter is kept as text",
            Self::OptionalBody => "the body is kept as one every request sends",
            Self::MediaType => "the media type is not the one read",
            Self::SentAsJson => "the media type is sent and asked for as application/json",
            Self::Response => "the response names no problem by its code",
            Self::Security => "the security is not one credential of a contract",
            Self::Reference => "the reference is not followed",
            Self::Keyword => "the keyword is none of JSON Schema 2020-12",
            Self::Schema => "the schema is not one that reads as types",
            Self::Unsaid => "the version of OpenAPI has no word for it",
        })
    }
}

/// One part of a document that [`Contract::read_any`](crate::Contract::read_any)
/// left out of the contract, or kept as less than it says, or that
/// [`Contract::unsaid`](crate::Contract::unsaid) says a version leaves out:
/// where it is, and why. It names a place in the document, and never a
/// value it holds.
///
/// ```
/// use lunarlight_moth_contract::{Contract, Reason};
///
/// let (contract, skipped) = Contract::read_any(r#"{
///     "openapi": "3.0.3",
///     "info": {"title": "Notes", "version": "1"},
///     "servers": [{"url": "https://notes.example"}],
///     "paths": {"/notes": {"delete": {"responses": {"204": {"description": "Gone."}}}}}
/// }"#)?;
/// assert_eq!(contract.operations()[0].name(), "delete notes");
/// assert_eq!(skipped.len(), 1);
/// assert_eq!((skipped[0].at(), skipped[0].reason()), ("/servers", Reason::Unheld));
/// assert_eq!(skipped[0].to_string(), "a contract holds no such part: /servers");
/// # Ok::<(), lunarlight_moth_contract::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    at: String,
    reason: Reason,
    error: Option<Error>,
}

impl Skipped {
    /// The part at `at`, skipped for `reason`.
    pub(crate) fn new(reason: Reason, at: String) -> Self {
        Self {
            at,
            reason,
            error: None,
        }
    }

    /// The part at `at`, skipped for `reason`, which `error` says more of.
    pub(crate) fn with(reason: Reason, at: String, error: Error) -> Self {
        Self {
            at,
            reason,
            error: Some(error),
        }
    }

    /// Where the part is: a JSON Pointer into the document read.
    #[must_use]
    pub fn at(&self) -> &str {
        &self.at
    }

    /// Why it is skipped.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// Why it is skipped, as the word [`Reason::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// What the contract refused of an operation or a type left out, where
    /// it said.
    #[must_use]
    pub const fn error(&self) -> Option<&Error> {
        self.error.as_ref()
    }
}

impl fmt::Display for Skipped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.reason, self.at)
    }
}

#[cfg(test)]
mod tests;
