//! Why a request reached no handler, or a handler would not act on it.

use std::fmt;
#[cfg(feature = "limit")]
use std::time::Duration;

use http::{Method, StatusCode};

use crate::cors::CorsRefused;
use crate::feature::FeatureRefusal;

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
    /// No route's template matches the request's path, and the application
    /// has no fallback: `404`.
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
    /// not decode to text, or it has more fields than are read. `400`.
    Query,
    /// The query has no value of a name the handler asks for. `400`.
    Missing {
        /// The name.
        name: String,
    },
    /// The query gives a name more than once, and the handler reads one
    /// value of it: which is meant cannot be told. `400`.
    Repeated {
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
    /// The request does not say, in one `Content-Type`, that its body is of
    /// the type the handler reads it as. `415`.
    Media {
        /// The type the handler reads, such as `application/json`.
        expected: &'static str,
    },
    /// The body is not JSON as the application reads it: no JSON, longer
    /// or deeper than it reads, or with an object that names a member
    /// twice. `413` where it is too long, `400` otherwise.
    Json {
        /// Why, and where: the kind and the line of `lunarlight-json`'s
        /// refusal, which holds nothing the body wrote.
        fault: lunarlight_json::Error,
    },
    /// The body is JSON, and not the document the handler reads: a member
    /// it needs is missing, or one is of another kind. `422`.
    Unfit {
        /// The line the document first differs at, counted from one.
        line: usize,
        /// The column on that line, counted from one.
        column: usize,
    },
    /// The body is longer than the application reads, or its
    /// `Content-Length` announces that it is. `413`.
    TooLarge {
        /// The most bytes of a body the application reads.
        most: usize,
    },
    /// The body did not arrive in the time its host waits for one. `408`.
    Late,
    /// The body broke off before its end, or was sent as no body is
    /// written, so its host could not read it whole. `400`.
    Broken,
    /// The handler asks for a parameter of the path that its route's
    /// template does not name: the application's fault, not the
    /// request's. `500`.
    Unnamed {
        /// The parameter.
        name: String,
    },
    /// The handler answered with a value that cannot be written as JSON,
    /// such as a map whose keys are not text: the application's fault.
    /// `500`.
    Unwritten,
    /// The request is not a delivery its webhook verifies: `403`; `500`
    /// where the application's keys or its address can verify none, and
    /// `503` where its store of deliveries did not answer, so that the
    /// vendor sends it again. Its answer says that it was refused and
    /// never why, which would help whoever forged it; the application's
    /// log says why.
    #[cfg(feature = "webhook")]
    Unverified {
        /// Why, as `lunarlight-webhook` says it.
        refused: lunarlight_webhook::Refused,
    },
    /// The handler asks for a webhook's verified delivery, and its route
    /// verifies none: the application's fault. `500`.
    #[cfg(feature = "webhook")]
    Unhooked,
    /// The handler asks for a connection, a stream of events or a
    /// WebSocket, and its route was not declared to hold one with
    /// `App::events` or `App::socket`: the application's fault, which would
    /// otherwise reach a host that cannot hold it. `500`.
    Unheld,
    /// The request to a WebSocket's route asks for no WebSocket, or for one
    /// of a version other than RFC 6455's `13`: it is answered with the
    /// `Upgrade` and the `Sec-WebSocket-Version` it is to ask with. `426`.
    Unupgraded,
    /// The request asks for a WebSocket with a handshake RFC 6455 does not
    /// write: no `Connection` that names the upgrade, or a
    /// `Sec-WebSocket-Key` that is not one sixteen-byte key in base64. `400`.
    Handshake,
    /// The request's `Host` names no host the application answers as,
    /// is missing or is sent twice: a name rebound to the application's
    /// address, or a request meant for another. `421`.
    Misdirected,
    /// The request's `Origin` is not the application's own, is `null`, or
    /// is sent twice, and its CORS does not let it past: a page of another
    /// site sent it. `403`.
    CrossOrigin,
    /// A browser's preflight asks for what the application's CORS does not
    /// let in: its origin, the method it means to send or a header. `403`.
    Preflight {
        /// What of it is not let in.
        refused: CorsRefused,
    },
    /// The request is past a rate limit of the application's, or came
    /// with so many others for the same bucket of a limit that fails
    /// closed that every try at it lost to them. `429`, with a
    /// `Retry-After` of the wait in whole seconds, rounded up, where it
    /// will ever go: a second where the request lost every try.
    #[cfg(feature = "limit")]
    RateLimited {
        /// The name the application gave the limit that refused it, and
        /// `None` where the request lost every try at its bucket.
        limit: Option<String>,
        /// How long until the request would go, and `None` where it costs
        /// more than the limit holds when full.
        wait: Option<Duration>,
    },
    /// A rate limit that holds the request could not be kept: its store
    /// did not answer and the limit fails closed, or its bucket could not
    /// be read or written. `503`.
    #[cfg(feature = "limit")]
    LimitUnkept {
        /// Why, as the store says.
        fault: lunarlight_store::RecordError,
    },
    /// A feature crate refused the request, under a kind of its own and
    /// with the status it names, as [`FeatureRefusal`] says: answered,
    /// logged and explained as each of the core's is.
    Feature {
        /// The feature crate's refusal.
        refused: FeatureRefusal,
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
            Self::Repeated { .. } => "repeated",
            Self::Unreadable { .. } => "unreadable",
            Self::Text => "text",
            Self::Media { .. } => "media",
            Self::Json { .. } => "json",
            Self::Unfit { .. } => "unfit",
            Self::TooLarge { .. } => "too_large",
            Self::Late => "late",
            Self::Broken => "broken",
            Self::Unnamed { .. } => "unnamed",
            Self::Unwritten => "unwritten",
            #[cfg(feature = "webhook")]
            Self::Unverified { .. } => "unverified",
            #[cfg(feature = "webhook")]
            Self::Unhooked => "unhooked",
            Self::Unheld => "unheld",
            Self::Unupgraded => "unupgraded",
            Self::Handshake => "handshake",
            Self::Misdirected => "misdirected",
            Self::CrossOrigin => "cross_origin",
            Self::Preflight { .. } => "preflight",
            #[cfg(feature = "limit")]
            Self::RateLimited { .. } => "rate_limited",
            #[cfg(feature = "limit")]
            Self::LimitUnkept { .. } => "limit_unkept",
            Self::Feature { refused } => refused.kind(),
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
            | Self::Repeated { .. }
            | Self::Unreadable { .. }
            | Self::Text
            | Self::Broken => StatusCode::BAD_REQUEST,
            Self::Media { .. } => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::Json { fault } => match fault.reason() {
                lunarlight_json::Kind::TooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
                _ => StatusCode::BAD_REQUEST,
            },
            Self::Unfit { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            Self::TooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
            Self::Late => StatusCode::REQUEST_TIMEOUT,
            Self::Unnamed { .. } | Self::Unwritten => StatusCode::INTERNAL_SERVER_ERROR,
            #[cfg(feature = "webhook")]
            Self::Unverified { refused } => match refused {
                lunarlight_webhook::Refused::Unkept { .. } => StatusCode::SERVICE_UNAVAILABLE,
                lunarlight_webhook::Refused::NoKey
                | lunarlight_webhook::Refused::UnusableKey
                | lunarlight_webhook::Refused::Unaddressed => StatusCode::INTERNAL_SERVER_ERROR,
                _ => StatusCode::FORBIDDEN,
            },
            #[cfg(feature = "webhook")]
            Self::Unhooked => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Unheld => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Unupgraded => StatusCode::UPGRADE_REQUIRED,
            Self::Handshake => StatusCode::BAD_REQUEST,
            Self::Misdirected => StatusCode::MISDIRECTED_REQUEST,
            Self::CrossOrigin | Self::Preflight { .. } => StatusCode::FORBIDDEN,
            #[cfg(feature = "limit")]
            Self::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
            #[cfg(feature = "limit")]
            Self::LimitUnkept { .. } => StatusCode::SERVICE_UNAVAILABLE,
            Self::Feature { refused } => refused.status(),
        }
    }

    /// Its sentence, and beside it why where its answer does not say: what
    /// the application's log holds of it, and a problem's detail, which its
    /// document leaves out.
    pub(crate) fn detailed(&self) -> String {
        if let Self::Feature { refused } = self {
            return refused.detailed();
        }
        #[cfg(feature = "webhook")]
        if let Self::Unverified { refused } = self {
            return format!("{self} ({}: {refused})", refused.kind());
        }
        if let Self::Preflight { refused } = self {
            return format!("{self} ({}: {refused})", refused.kind());
        }
        #[cfg(feature = "limit")]
        if let Self::LimitUnkept { fault } = self {
            return format!("{self} ({}: {fault})", fault.kind());
        }
        self.to_string()
    }

    /// The whole seconds an answer's `Retry-After` names: the wait of a
    /// [`Refusal::RateLimited`] that will go, rounded up, so that a client
    /// that waits as long finds it let through. None for any other.
    #[must_use]
    pub fn retry_after(&self) -> Option<u64> {
        #[cfg(feature = "limit")]
        if let Self::RateLimited {
            wait: Some(wait), ..
        } = self
        {
            let part = u64::from(wait.subsec_nanos() > 0);
            return Some(wait.as_secs().saturating_add(part));
        }
        None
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

    /// The headers a feature crate's refusal carries in its answer beside
    /// the pipeline's own, such as a challenge: none for the core's own.
    pub(crate) fn headers(&self) -> Option<&http::HeaderMap> {
        match self {
            Self::Feature { refused } => Some(refused.headers()),
            _ => None,
        }
    }

    /// The members a feature crate's refusal adds to its problem document,
    /// each its name and its value as JSON: none for the core's own.
    pub(crate) fn members(&self) -> &[(&'static str, String)] {
        match self {
            Self::Feature { refused } => refused.members(),
            _ => &[],
        }
    }

    /// The headers of its answer that say how the request is to be sent
    /// again, each a name and a value a header holds as it is: the upgrade a
    /// WebSocket's route asks for, and the version it speaks (RFC 9110
    /// §15.5.22, RFC 6455 §4.4).
    pub(crate) const fn asks(&self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Unupgraded => &[("upgrade", "websocket"), ("sec-websocket-version", "13")],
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
            Self::Query => f.write_str(
                "the query is not a form whose names and values decode to text, of as many fields as are read",
            ),
            Self::Missing { name } => write!(f, "the query has no value of `{name}`"),
            Self::Repeated { name } => write!(
                f,
                "the query gives `{name}` more than once, and the handler reads one value of it"
            ),
            Self::Unreadable { name } => {
                write!(f, "the value of `{name}` is not one the handler reads")
            }
            Self::Text => f.write_str("the body is not UTF-8 text"),
            Self::Media { expected } => {
                write!(f, "the body is not said to be `{expected}`, which the handler reads it as")
            }
            Self::Json { fault } => {
                write!(f, "the body is not JSON the application reads: {fault}")
            }
            Self::Unfit { line, column } => write!(
                f,
                "the body's JSON is not the document the handler reads, at line {line}, column {column}"
            ),
            Self::TooLarge { most } => {
                write!(f, "the body is longer than the {most} bytes the application reads")
            }
            Self::Late => {
                f.write_str("the body did not arrive in the time its host waits for one")
            }
            Self::Broken => f.write_str("the body broke off before it was read whole"),
            Self::Unnamed { name } => write!(
                f,
                "the handler asks for the path's value of `{name}`, which its route does not name"
            ),
            Self::Unwritten => f.write_str("the handler's answer cannot be written as JSON"),
            #[cfg(feature = "webhook")]
            Self::Unverified { .. } => {
                f.write_str("the request is not a delivery the route's webhook verifies")
            }
            #[cfg(feature = "webhook")]
            Self::Unhooked => f.write_str(
                "the handler asks for a webhook's delivery, and its route verifies none",
            ),
            Self::Unheld => f.write_str(
                "the handler asks for a connection, and its route was not declared to hold one",
            ),
            Self::Unupgraded => f.write_str(
                "the request asks for no WebSocket of the version the route speaks, 13",
            ),
            Self::Handshake => f.write_str(
                "the request's WebSocket handshake lacks a Connection that names the upgrade or one Sec-WebSocket-Key of sixteen bytes",
            ),
            Self::Misdirected => {
                f.write_str("the request's Host names no host the application answers as")
            }
            Self::CrossOrigin => f.write_str(
                "the request's Origin is neither the application's own nor one it lets in",
            ),
            Self::Preflight { .. } => {
                f.write_str("the request's preflight asks for what the application does not let in")
            }
            #[cfg(feature = "limit")]
            Self::RateLimited { limit: Some(limit), .. } => {
                write!(f, "the request is past the rate limit `{limit}`")
            }
            #[cfg(feature = "limit")]
            Self::RateLimited { limit: None, .. } => f.write_str(
                "the request came with so many others at once that the rate limits could not count it",
            ),
            #[cfg(feature = "limit")]
            Self::LimitUnkept { .. } => {
                f.write_str("a rate limit that holds the request could not be kept")
            }
            Self::Feature { refused } => fmt::Display::fmt(refused, f),
        }
    }
}

impl std::error::Error for Refusal {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each of `cases` is a refusal, its kind, its status and its sentence.
    fn each_says(cases: impl IntoIterator<Item = (Refusal, &'static str, u16, &'static str)>) {
        for (refusal, kind, status, sentence) in cases {
            assert_eq!(refusal.kind(), kind);
            assert_eq!(refusal.status().as_u16(), status, "{kind}");
            assert_eq!(refusal.to_string(), sentence);
        }
    }

    #[test]
    fn each_refusal_of_the_route_or_the_query_has_its_own_kind_status_and_sentence() {
        let name = || "id".to_owned();
        each_says([
            (
                Refusal::NotFound,
                "not_found",
                404,
                "no route answers the request's path",
            ),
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
                "the query is not a form whose names and values decode to text, of as many fields as are read",
            ),
            (
                Refusal::Missing { name: name() },
                "missing",
                400,
                "the query has no value of `id`",
            ),
            (
                Refusal::Repeated { name: name() },
                "repeated",
                400,
                "the query gives `id` more than once, and the handler reads one value of it",
            ),
            (
                Refusal::Unreadable { name: name() },
                "unreadable",
                400,
                "the value of `id` is not one the handler reads",
            ),
        ]);
    }

    #[test]
    fn each_refusal_of_the_body_or_the_handler_has_its_own_kind_status_and_sentence() {
        let name = || "id".to_owned();
        each_says([
            (Refusal::Text, "text", 400, "the body is not UTF-8 text"),
            (
                Refusal::Media {
                    expected: "application/json",
                },
                "media",
                415,
                "the body is not said to be `application/json`, which the handler reads it as",
            ),
            (
                Refusal::Json {
                    fault: lunarlight_json::Error::new(
                        lunarlight_json::Kind::Repeated,
                        "{\n\"a\":1,\"a\":2}",
                        9,
                    ),
                },
                "json",
                400,
                "the body is not JSON the application reads: line 2: an object has a key more than once",
            ),
            (
                Refusal::Json {
                    fault: lunarlight_json::Error::new(
                        lunarlight_json::Kind::TooLarge { limit: 2 },
                        "[1]",
                        2,
                    ),
                },
                "json",
                413,
                "the body is not JSON the application reads: line 1: the text is longer than 2 bytes",
            ),
            (
                Refusal::Unfit { line: 3, column: 7 },
                "unfit",
                422,
                "the body's JSON is not the document the handler reads, at line 3, column 7",
            ),
            (
                Refusal::TooLarge { most: 10 },
                "too_large",
                413,
                "the body is longer than the 10 bytes the application reads",
            ),
            (
                Refusal::Late,
                "late",
                408,
                "the body did not arrive in the time its host waits for one",
            ),
            (
                Refusal::Broken,
                "broken",
                400,
                "the body broke off before it was read whole",
            ),
            (
                Refusal::Unnamed { name: name() },
                "unnamed",
                500,
                "the handler asks for the path's value of `id`, which its route does not name",
            ),
            (
                Refusal::Unwritten,
                "unwritten",
                500,
                "the handler's answer cannot be written as JSON",
            ),
        ]);
    }

    #[cfg(feature = "webhook")]
    #[test]
    fn a_delivery_not_verified_says_why_in_its_detail_alone() {
        use lunarlight_webhook::{Refused, SeenError};

        let unverified = |refused| Refusal::Unverified { refused };
        for (refused, status) in [
            (Refused::WrongSignature, 403),
            (Refused::Replayed, 403),
            (Refused::NoKey, 500),
            (Refused::UnusableKey, 500),
            (Refused::Unaddressed, 500),
            (
                Refused::Unkept {
                    reason: SeenError::new("down"),
                },
                503,
            ),
        ] {
            let refusal = unverified(refused);
            assert_eq!(refusal.kind(), "unverified");
            assert_eq!(refusal.status().as_u16(), status, "{refusal:?}");
            assert_eq!(
                refusal.to_string(),
                "the request is not a delivery the route's webhook verifies"
            );
        }
        let forged = unverified(Refused::WrongSignature);
        assert_eq!(
            forged.detailed(),
            "the request is not a delivery the route's webhook verifies (wrong_signature: no key verifies the delivery)"
        );
        assert_eq!(Refusal::Unhooked.kind(), "unhooked");
        assert_eq!(Refusal::Unhooked.status().as_u16(), 500);
        assert_eq!(
            Refusal::Unhooked.to_string(),
            "the handler asks for a webhook's delivery, and its route verifies none"
        );
        assert_eq!(Refusal::Text.detailed(), Refusal::Text.to_string());
    }

    #[test]
    fn each_refusal_of_a_guard_has_its_own_kind_status_and_sentence() {
        each_says([
            (
                Refusal::Misdirected,
                "misdirected",
                421,
                "the request's Host names no host the application answers as",
            ),
            (
                Refusal::CrossOrigin,
                "cross_origin",
                403,
                "the request's Origin is neither the application's own nor one it lets in",
            ),
            (
                Refusal::Preflight {
                    refused: CorsRefused::Method,
                },
                "preflight",
                403,
                "the request's preflight asks for what the application does not let in",
            ),
        ]);
        assert_eq!(
            Refusal::Preflight {
                refused: CorsRefused::Headers
            }
            .detailed(),
            "the request's preflight asks for what the application does not let in (headers: a header it asks to send is not one the application lets in)"
        );
        assert_eq!(Refusal::Misdirected.retry_after(), None);
    }

    #[cfg(feature = "limit")]
    #[test]
    fn a_rate_limit_names_its_limit_and_its_wait_in_whole_seconds_rounded_up() {
        use std::time::Duration;

        let limited = |wait| Refusal::RateLimited {
            limit: Some("sign-in".to_owned()),
            wait,
        };
        let raced = Refusal::RateLimited {
            limit: None,
            wait: None,
        };
        each_says([
            (
                limited(None),
                "rate_limited",
                429,
                "the request is past the rate limit `sign-in`",
            ),
            (
                raced,
                "rate_limited",
                429,
                "the request came with so many others at once that the rate limits could not count it",
            ),
        ]);
        assert_eq!(
            limited(Some(Duration::from_millis(300))).retry_after(),
            Some(1)
        );
        assert_eq!(limited(Some(Duration::from_secs(2))).retry_after(), Some(2));
        assert_eq!(
            limited(Some(Duration::from_millis(2001))).retry_after(),
            Some(3)
        );
        assert_eq!(limited(None).retry_after(), None);
        let unkept = Refusal::LimitUnkept {
            fault: lunarlight_store::StoreError::unavailable("down").into(),
        };
        assert_eq!(unkept.kind(), "limit_unkept");
        assert_eq!(unkept.status().as_u16(), 503);
        assert_eq!(
            unkept.to_string(),
            "a rate limit that holds the request could not be kept"
        );
        let detailed = unkept.detailed();
        assert!(detailed.starts_with(&format!("{unkept} (")), "{detailed}");
        assert_eq!(unkept.retry_after(), None);
    }

    #[test]
    fn each_refusal_of_a_connection_has_its_own_kind_status_and_sentence() {
        each_says([
            (
                Refusal::Unheld,
                "unheld",
                500,
                "the handler asks for a connection, and its route was not declared to hold one",
            ),
            (
                Refusal::Unupgraded,
                "unupgraded",
                426,
                "the request asks for no WebSocket of the version the route speaks, 13",
            ),
            (
                Refusal::Handshake,
                "handshake",
                400,
                "the request's WebSocket handshake lacks a Connection that names the upgrade or one Sec-WebSocket-Key of sixteen bytes",
            ),
        ]);
        assert_eq!(
            Refusal::Unupgraded.asks(),
            [("upgrade", "websocket"), ("sec-websocket-version", "13")]
        );
        assert_eq!(Refusal::Handshake.asks(), []);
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
        assert_eq!(Refusal::NotFound.allowed(), Vec::<Method>::new());
    }
}
