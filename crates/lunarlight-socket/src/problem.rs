//! A dial no connection can be made to, a URL no WebSocket can be opened
//! to, a connection that failed, and a WebSocket's frame that cannot be read,
//! explained.

use lunarlight_http::HttpError;
use lunarlight_problem::{Code, Explain, Problem};

use crate::dial::DialError;
use crate::error::SocketError;
use crate::frame::FrameError;
use crate::messages;
use crate::place::PlaceError;

impl Explain for DialError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Host(_) => (
                messages::explained_dial_host_what(),
                messages::explained_dial_host_todo(),
            ),
            Self::Port => (
                messages::explained_dial_port_what(),
                messages::explained_dial_port_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_unconnected(), &todo).detailed(self)
    }
}

impl Explain for PlaceError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Scheme => (
                messages::explained_url_scheme_what(),
                messages::explained_url_scheme_todo(),
            ),
            Self::User => (
                messages::explained_url_user_what(),
                messages::explained_url_user_todo(),
            ),
            Self::Host => (
                messages::explained_url_host_what(),
                messages::explained_url_host_todo(),
            ),
            Self::Port => (
                messages::explained_url_port_what(),
                messages::explained_url_port_todo(),
            ),
            Self::Target => (
                messages::explained_url_target_what(),
                messages::explained_url_target_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_unconnected(), &todo).detailed(self)
    }
}

/// What it means and what to do follow from how far the connection got, as
/// they do for a request.
impl Explain for SocketError {
    fn explain(&self, code: Code) -> Problem {
        HttpError::from(self.clone()).explain(code)
    }
}

impl Explain for FrameError {
    fn explain(&self, code: Code) -> Problem {
        let what = match self {
            Self::Protocol { .. } => messages::explained_fault_protocol_what(),
            Self::NotText => messages::explained_fault_not_text_what(),
            Self::TooLong => messages::explained_fault_too_long_what(),
        };
        let todo = match self {
            Self::TooLong => messages::explained_fault_too_long_todo(),
            Self::Protocol { .. } | Self::NotText => messages::explained_fault_todo(),
        };
        let means = messages::explained_fault_means();
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::UnansweredKind;
    use lunarlight_said::{Said, Says as _};

    use super::*;
    use crate::Dial;
    use crate::frame::Broken;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNDIALED = "ACME-1" { status: 500, title: "No connection", docs: "Check the settings." }
    }

    #[test]
    fn each_refusal_says_what_to_do() {
        let host = Dial::tls("a_b.example", 465).unwrap_err();
        let port = Dial::plain("mail.example", 0).unwrap_err();
        for (error, what, todo) in [
            (
                host,
                "The host to connect to is neither an address nor a host name.",
                "Check the host in the settings: a name in another script is written as its A-labels.",
            ),
            (
                port,
                "The port to connect to is 0.",
                "Check the port in the settings.",
            ),
        ] {
            let problem = error.explain(UNDIALED);
            assert_eq!(problem.code(), UNDIALED);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "No connection was made, so nothing was sent."
            );
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(error.said().json())
            );
        }
    }

    #[test]
    fn each_url_that_is_no_socket_s_says_what_to_do() {
        for (error, what) in [
            (
                PlaceError::Scheme,
                "The address of the WebSocket is no ws: or wss: URL.",
            ),
            (
                PlaceError::User,
                "The address of the WebSocket names a user.",
            ),
            (
                PlaceError::Host,
                "The address of the WebSocket names no host that can be read.",
            ),
            (
                PlaceError::Port,
                "The port in the address of the WebSocket cannot be read.",
            ),
            (
                PlaceError::Target,
                "The path or query of the WebSocket's address cannot be sent as it is written.",
            ),
        ] {
            let problem = error.explain(UNDIALED);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "No connection was made, so nothing was sent."
            );
            assert!(problem.todo().ends_with('.'), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(error.said().json())
            );
        }
    }

    #[test]
    fn a_connection_that_failed_says_what_to_do() {
        let place = "mail.example:587".into();
        let error = SocketError::new(UnansweredKind::Unconnected, &place, "refused");
        let problem = error.explain(UNDIALED);
        assert_eq!(problem.what(), "mail.example:587 could not be reached.");
        assert_eq!(
            problem.todo(),
            "Check that the service is running and that its address is right, then try again."
        );
        assert_eq!(problem.detail(), Some("refused"));
    }

    #[test]
    fn each_fault_says_what_to_do() {
        let other =
            "Check that the address is the service's WebSocket, and tell its owner if it is.";
        for (fault, what, todo) in [
            (
                FrameError::Protocol {
                    why: Broken::Masked,
                },
                "The service sent a WebSocket frame the protocol does not allow.",
                other,
            ),
            (
                FrameError::NotText,
                "The service sent text that is not UTF-8 over a WebSocket.",
                other,
            ),
            (
                FrameError::TooLong,
                "The service sent a WebSocket message longer than is taken.",
                "Allow longer messages in the handshake if the service sends them, or ask it for less.",
            ),
        ] {
            let problem = fault.explain(UNDIALED);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "The socket was closed, and what it was sending was lost."
            );
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(fault.to_string().as_str()));
            assert!(problem.said().is_some(), "{fault}");
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(fault.said().json())
            );
        }
    }
}
