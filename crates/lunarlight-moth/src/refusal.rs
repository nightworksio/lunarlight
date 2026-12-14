//! Why a request reached no handler, or a handler would not act on it.

use std::fmt;

use http::{Method, StatusCode};

/// Why a request is answered in its handler's place, or by its handler
/// without being acted on.
///
/// Each is its own kind, with the status it is answered with. A name it
/// holds is a parameter's, which the application's route or handler
/// gives, and never a value the request wrote: a value may be a token in a
/// path.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// No route's template matches the request's path: `404`.
    NotFound,
    /// Routes match the request's path, and none of them its method:
    /// `405`, with the methods that are answered there.
    MethodNotAllowed {
        /// The methods answered at the path, each once.
        allowed: Vec<Method>,
    },
    /// A value of a parameter of the path does not decode to text: an
    /// escape that is none, or bytes that are no UTF-8. `400`.
    Parameter {
        /// The parameter.
        name: String,
    },
    /// The query does not read as a form: a name or a value of it does
    /// not decode to text. `400`.
    Query,
    /// The query has no value of a name the handler asks for. `400`.
    Missing {
        /// The name.
        name: String,
    },
    /// The value of a name is not one the handler reads, such as a number
    /// it reads as one. `400`.
    Unreadable {
        /// The name.
        name: String,
    },
    /// The body is not UTF-8 text, which the handler reads it as. `400`.
    Text,
    /// The body is longer than the application reads, or its
    /// `Content-Length` announces that it is. `413`.
    TooLarge {
        /// The most bytes of a body the application reads.
        most: usize,
    },
    /// The handler asks for a parameter of the path that its route's
    /// template does not name: the application's fault, not the
    /// request's. `500`.
    Unnamed {
        /// The parameter.
        name: String,
    },
}

impl Refusal {
    /// The refusal's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::MethodNotAllowed { .. } => "method_not_allowed",
            Self::Parameter { .. } => "parameter",
            Self::Query => "query",
            Self::Missing { .. } => "missing",
            Self::Unreadable { .. } => "unreadable",
            Self::Text => "text",
            Self::TooLarge { .. } => "too_large",
            Self::Unnamed { .. } => "unnamed",
        }
    }

    /// The status the request is answered with.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        match self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed { .. } => StatusCode::METHOD_NOT_ALLOWED,
            Self::Parameter { .. }
            | Self::Query
            | Self::Missing { .. }
            | Self::Unreadable { .. }
            | Self::Text => StatusCode::BAD_REQUEST,
            Self::TooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
            Self::Unnamed { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The methods answered at the path, which its answer's `Allow` names:
    /// none but for [`Refusal::MethodNotAllowed`].
    #[must_use]
    pub fn allowed(&self) -> &[Method] {
        match self {
            Self::MethodNotAllowed { allowed } => allowed,
            _ => &[],
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("no route answers the request's path"),
            Self::MethodNotAllowed { allowed } => {
                let names: Vec<&str> = allowed.iter().map(Method::as_str).collect();
                write!(
                    f,
                    "no route answers the request's method at its path, which answers {}",
                    names.join(", ")
                )
            }
            Self::Parameter { name } => {
                write!(f, "the path's value of `{name}` does not decode to text")
            }
            Self::Query => {
                f.write_str("the query is not a form whose names and values decode to text")
            }
            Self::Missing { name } => write!(f, "the query has no value of `{name}`"),
            Self::Unreadable { name } => {
                write!(f, "the value of `{name}` is not one the handler reads")
            }
            Self::Text => f.write_str("the body is not UTF-8 text"),
            Self::TooLarge { most } => {
                write!(f, "the body is longer than the {most} bytes the application reads")
            }
            Self::Unnamed { name } => write!(
                f,
                "the handler asks for the path's value of `{name}`, which its route does not name"
            ),
        }
    }
}

impl std::error::Error for Refusal {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_has_its_own_kind_status_and_sentence() {
        let name = || "id".to_owned();
        let cases = [
            (Refusal::NotFound, "not_found", 404, "no route answers the request's path"),
            (
                Refusal::MethodNotAllowed {
                    allowed: vec![Method::GET, Method::HEAD],
                },
                "method_not_allowed",
                405,
                "no route answers the request's method at its path, which answers GET, HEAD",
            ),
            (
                Refusal::Parameter { name: name() },
                "parameter",
                400,
                "the path's value of `id` does not decode to text",
            ),
            (
                Refusal::Query,
                "query",
                400,
                "the query is not a form whose names and values decode to text",
            ),
            (
                Refusal::Missing { name: name() },
                "missing",
                400,
                "the query has no value of `id`",
            ),
            (
                Refusal::Unreadable { name: name() },
                "unreadable",
                400,
                "the value of `id` is not one the handler reads",
            ),
            (Refusal::Text, "text", 400, "the body is not UTF-8 text"),
            (
                Refusal::TooLarge { most: 10 },
                "too_large",
                413,
                "the body is longer than the 10 bytes the application reads",
            ),
            (
                Refusal::Unnamed { name: name() },
                "unnamed",
                500,
                "the handler asks for the path's value of `id`, which its route does not name",
            ),
        ];
        for (refusal, kind, status, sentence) in cases {
            assert_eq!(refusal.kind(), kind);
            assert_eq!(refusal.status().as_u16(), status, "{kind}");
            assert_eq!(refusal.to_string(), sentence);
        }
    }

    #[test]
    fn only_a_method_not_allowed_names_methods() {
        let allowed = vec![Method::PUT];
        assert_eq!(
            Refusal::MethodNotAllowed {
                allowed: allowed.clone()
            }
            .allowed(),
            allowed.as_slice()
        );
        assert!(Refusal::NotFound.allowed().is_empty());
    }
}
