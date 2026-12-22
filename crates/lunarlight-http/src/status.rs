//! The status codes a component answers with or reads, by name.
//!
//! A status is a plain `u16` everywhere in this crate, because a service may
//! answer one nobody has named. These are the ones worth naming, so that a
//! match on a status reads as what it means.

/// The request succeeded.
pub const OK: u16 = 200;
/// The request was taken, and its work is done after the answer.
pub const ACCEPTED: u16 = 202;
/// The request succeeded, and the answer has no content.
pub const NO_CONTENT: u16 = 204;
/// The answer holds the part of the whole that was asked for.
pub const PARTIAL_CONTENT: u16 = 206;
/// The first status past the successes: a redirection.
const REDIRECTION: u16 = 300;
/// What was asked for is unchanged since the copy the request names.
pub const NOT_MODIFIED: u16 = 304;
/// The request cannot be read.
pub const BAD_REQUEST: u16 = 400;
/// The request carries no credential the server takes.
pub const UNAUTHORIZED: u16 = 401;
/// The account has spent what it may: RFC 9110 keeps the status for later,
/// and services answer a spent budget with it, as its name says.
pub const PAYMENT_REQUIRED: u16 = 402;
/// The credential may not do what the request asks.
pub const FORBIDDEN: u16 = 403;
/// What the request names does not exist.
pub const NOT_FOUND: u16 = 404;
/// The method is not answered at the path.
pub const METHOD_NOT_ALLOWED: u16 = 405;
/// The request did not arrive in time.
pub const REQUEST_TIMEOUT: u16 = 408;
/// The request conflicts with what the server holds.
pub const CONFLICT: u16 = 409;
/// What the request names existed and is gone for good.
pub const GONE: u16 = 410;
/// The request's body is larger than the server reads.
pub const CONTENT_TOO_LARGE: u16 = 413;
/// No part of the whole the request asked for is there.
pub const RANGE_NOT_SATISFIABLE: u16 = 416;
/// The request reads, but the server cannot do what it asks.
pub const UNPROCESSABLE: u16 = 422;
/// The client sent too often.
pub const TOO_MANY_REQUESTS: u16 = 429;
/// The server failed; every status from here on is the server's own failure.
pub const SERVER_ERROR: u16 = 500;
/// The server does not do what the request asks, and will not on another
/// try: the one failure of the server's own that does not pass.
pub const NOT_IMPLEMENTED: u16 = 501;
/// The server cannot answer now.
pub const UNAVAILABLE: u16 = 503;

/// Whether `status` is a success, `2xx`.
#[must_use]
pub const fn succeeded(status: u16) -> bool {
    status >= OK && status < REDIRECTION
}

/// Whether `status` refuses the request's credential: `401`, as it is not
/// taken, or `403`, as it may not do what the request asks.
///
/// The two are cured by the same person, who looks at the credential, and no
/// other status is.
#[must_use]
pub const fn refuses_credential(status: u16) -> bool {
    matches!(status, UNAUTHORIZED | FORBIDDEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_success_is_a_status_of_the_200s() {
        assert!(!succeeded(199));
        assert!(succeeded(OK));
        assert!(succeeded(ACCEPTED));
        assert!(succeeded(299));
        assert!(!succeeded(300));
        assert!(!succeeded(SERVER_ERROR));
    }

    #[test]
    fn only_401_and_403_refuse_a_credential() {
        assert!(refuses_credential(401));
        assert!(refuses_credential(403));
        for other in [200, 400, 402, 404, 429, 500] {
            assert!(!refuses_credential(other), "{other}");
        }
    }
}
