//! What an error of the host says of a request.

use lunarlight_http::UnansweredKind;
use wasip2::http::types::ErrorCode;

/// How far a request got that failed with `error`.
///
/// Only an error that cannot come once a request is on its way says that
/// nothing left. A TLS alert can: one about the client's certificate arrives
/// after the request was sent.
pub(crate) fn unanswered(error: &ErrorCode) -> UnansweredKind {
    match error {
        ErrorCode::DestinationIpProhibited
        | ErrorCode::HttpRequestDenied
        | ErrorCode::HttpRequestMethodInvalid
        | ErrorCode::HttpRequestUriInvalid
        | ErrorCode::HttpRequestUriTooLong => UnansweredKind::Refused,
        ErrorCode::DnsTimeout
        | ErrorCode::DnsError(_)
        | ErrorCode::DestinationNotFound
        | ErrorCode::DestinationIpUnroutable
        | ErrorCode::ConnectionRefused
        | ErrorCode::ConnectionTimeout
        | ErrorCode::ConnectionLimitReached
        | ErrorCode::TlsCertificateError => UnansweredKind::Unconnected,
        ErrorCode::ConnectionReadTimeout
        | ErrorCode::ConnectionWriteTimeout
        | ErrorCode::HttpResponseTimeout => UnansweredKind::TimedOut,
        _ => UnansweredKind::Broken,
    }
}

#[cfg(test)]
mod tests {
    use wasip2::http::types::DnsErrorPayload;

    use super::*;

    #[test]
    fn an_error_says_how_far_the_request_got() {
        let unknown = DnsErrorPayload {
            rcode: None,
            info_code: None,
        };
        for (errors, got) in [
            (
                vec![
                    ErrorCode::DestinationIpProhibited,
                    ErrorCode::HttpRequestDenied,
                    ErrorCode::HttpRequestMethodInvalid,
                    ErrorCode::HttpRequestUriInvalid,
                    ErrorCode::HttpRequestUriTooLong,
                ],
                UnansweredKind::Refused,
            ),
            (
                vec![
                    ErrorCode::DnsTimeout,
                    ErrorCode::DnsError(unknown),
                    ErrorCode::DestinationNotFound,
                    ErrorCode::DestinationIpUnroutable,
                    ErrorCode::ConnectionRefused,
                    ErrorCode::ConnectionTimeout,
                    ErrorCode::ConnectionLimitReached,
                    ErrorCode::TlsCertificateError,
                ],
                UnansweredKind::Unconnected,
            ),
            (
                vec![
                    ErrorCode::ConnectionReadTimeout,
                    ErrorCode::ConnectionWriteTimeout,
                    ErrorCode::HttpResponseTimeout,
                ],
                UnansweredKind::TimedOut,
            ),
            (
                vec![
                    ErrorCode::ConnectionTerminated,
                    ErrorCode::HttpResponseIncomplete,
                    ErrorCode::InternalError(None),
                ],
                UnansweredKind::Broken,
            ),
        ] {
            for error in errors {
                assert_eq!(unanswered(&error), got, "{error}");
            }
        }
    }
}
