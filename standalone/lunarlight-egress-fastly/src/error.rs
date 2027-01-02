//! What an error of Fastly says of a request. This file compiles only for a
//! Compute service, and its tests run in Viceroy.

use fastly::backend::BackendCreationError;
use fastly::http::request::SendErrorCause;
use lunarlight_http::{UnansweredKind, UnconnectedKind};

/// How far a request got that failed with `cause`.
///
/// Only an error that cannot come once a request is on its way says that
/// nothing left: a name that was not found, a connection that was refused
/// or never opened, a certificate refused in the handshake. A TLS alert can
/// come later, as one about the client's certificate arrives after the
/// request was sent, and so can a protocol error. Fastly may name a cause
/// it does not name today, and that is a request that broke off.
pub(crate) fn unanswered(cause: &SendErrorCause) -> UnansweredKind {
    match cause {
        SendErrorCause::HttpRequestUriInvalid | SendErrorCause::HttpRequestCacheKeyInvalid => {
            UnansweredKind::Refused
        }
        SendErrorCause::DnsTimeout
        | SendErrorCause::DnsError { .. }
        | SendErrorCause::DestinationNotFound
        | SendErrorCause::DestinationUnavailable
        | SendErrorCause::DestinationIpUnroutable
        | SendErrorCause::ConnectionRefused
        | SendErrorCause::ConnectionTimeout
        | SendErrorCause::ConnectionLimitReached
        | SendErrorCause::TlsCertificateError
        | SendErrorCause::TlsConfigurationError => UnansweredKind::Unconnected,
        SendErrorCause::HttpResponseTimeout => UnansweredKind::TimedOut,
        _ => UnansweredKind::Broken,
    }
}

/// Why no connection was made, where `cause` says none was. A name not
/// looked up in time is a connection not opened in time.
pub(crate) fn unconnected(cause: &SendErrorCause) -> UnconnectedKind {
    match cause {
        SendErrorCause::DnsTimeout | SendErrorCause::ConnectionTimeout => UnconnectedKind::TimedOut,
        SendErrorCause::TlsCertificateError => UnconnectedKind::Untrusted,
        _ => UnconnectedKind::Other,
    }
}

/// Why a backend could not be made, as a reason a request is refused or
/// left unsent with.
///
/// A service that may not make dynamic backends is told so, as no request
/// it sends through this client can be answered until it may. The limits
/// are held below what Fastly takes, and the name to what it takes, so
/// each of those is a refusal in Fastly's own words.
pub(crate) fn unmade(error: &BackendCreationError) -> (UnansweredKind, String) {
    match error {
        BackendCreationError::Disallowed => (
            UnansweredKind::Refused,
            "the service may not make dynamic backends".to_owned(),
        ),
        BackendCreationError::HostError(status) => (
            UnansweredKind::Unconnected,
            format!("Fastly made no backend for it: {status:?}"),
        ),
        other => (
            UnansweredKind::Refused,
            format!("Fastly made no backend for it: {other}"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use fastly_shared::FastlyStatus;

    use super::*;

    #[test]
    fn a_cause_says_how_far_the_request_got() {
        for (causes, got) in [
            (
                vec![
                    SendErrorCause::HttpRequestUriInvalid,
                    SendErrorCause::HttpRequestCacheKeyInvalid,
                ],
                UnansweredKind::Refused,
            ),
            (
                vec![
                    SendErrorCause::DnsTimeout,
                    SendErrorCause::DnsError {
                        rcode: None,
                        info_code: None,
                    },
                    SendErrorCause::DestinationNotFound,
                    SendErrorCause::DestinationUnavailable,
                    SendErrorCause::DestinationIpUnroutable,
                    SendErrorCause::ConnectionRefused,
                    SendErrorCause::ConnectionTimeout,
                    SendErrorCause::ConnectionLimitReached,
                    SendErrorCause::TlsCertificateError,
                    SendErrorCause::TlsConfigurationError,
                ],
                UnansweredKind::Unconnected,
            ),
            (
                vec![SendErrorCause::HttpResponseTimeout],
                UnansweredKind::TimedOut,
            ),
            (
                vec![
                    SendErrorCause::ConnectionTerminated,
                    SendErrorCause::TlsProtocolError,
                    SendErrorCause::TlsAlertReceived { alert_id: None },
                    SendErrorCause::HttpIncompleteResponse,
                    SendErrorCause::HttpProtocolError,
                    SendErrorCause::InternalError(None),
                ],
                UnansweredKind::Broken,
            ),
        ] {
            for cause in causes {
                assert_eq!(unanswered(&cause), got, "{cause}");
            }
        }
    }

    #[test]
    fn a_cause_says_why_no_connection_was_made() {
        for (cause, why) in [
            (SendErrorCause::DnsTimeout, UnconnectedKind::TimedOut),
            (SendErrorCause::ConnectionTimeout, UnconnectedKind::TimedOut),
            (
                SendErrorCause::TlsCertificateError,
                UnconnectedKind::Untrusted,
            ),
            (SendErrorCause::ConnectionRefused, UnconnectedKind::Other),
            (
                SendErrorCause::TlsConfigurationError,
                UnconnectedKind::Other,
            ),
        ] {
            assert_eq!(unconnected(&cause), why, "{cause}");
        }
    }

    #[test]
    fn a_backend_not_made_is_a_refusal_but_where_the_host_failed() {
        assert_eq!(
            unmade(&BackendCreationError::Disallowed),
            (
                UnansweredKind::Refused,
                "the service may not make dynamic backends".to_owned()
            )
        );
        let (kind, why) = unmade(&BackendCreationError::HostError(
            FastlyStatus::LIMITEXCEEDED,
        ));
        assert_eq!(kind, UnansweredKind::Unconnected);
        assert!(why.starts_with("Fastly made no backend for it: "), "{why}");
        let long = Duration::from_millis(1 << 33);
        for refused in [
            BackendCreationError::ConnectTimeoutTooLarge(long),
            BackendCreationError::NameTooLong("a".repeat(256)),
            BackendCreationError::NameInUse,
        ] {
            let (kind, why) = unmade(&refused);
            assert_eq!(kind, UnansweredKind::Refused);
            assert_eq!(why, format!("Fastly made no backend for it: {refused}"));
        }
    }
}
