//! A dial no connection can be made to, a URL no WebSocket can be opened
//! to, and a WebSocket's frame that cannot be read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::dial::NotADial;
use crate::frame::Fault;
use crate::place::NotASocket;

/// What it means that a dial was refused.
const MEANS: &str = "No connection was made, so nothing was sent.";

impl Explain for NotADial {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Host(_) => (
                "The host to connect to is neither an address nor a host name.",
                "Check the host in the settings: a name in another script is written as its A-labels.",
            ),
            Self::Port => (
                "The port to connect to is 0.",
                "Check the port in the settings.",
            ),
        };
        Problem::new(code, what, MEANS, todo).with_detail(&self.to_string())
    }
}

impl Explain for NotASocket {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Scheme => (
                "The address of the WebSocket is no ws: or wss: URL.",
                "Check the address in the settings: it begins with wss:// or ws://.",
            ),
            Self::User => (
                "The address of the WebSocket names a user.",
                "Take the user out of the address, and send the credential in a header.",
            ),
            Self::Host => (
                "The address of the WebSocket names no host that can be read.",
                "Check the host in the address: an IPv6 address is written in brackets.",
            ),
            Self::Port => (
                "The port in the address of the WebSocket cannot be read.",
                "Check the port in the address: it is a number no larger than 65535.",
            ),
            Self::Target => (
                "The path or query of the WebSocket's address cannot be sent as it is written.",
                "Percent-encode spaces and characters that are not ASCII in the address.",
            ),
        };
        Problem::new(code, what, MEANS, todo).with_detail(&self.to_string())
    }
}

impl Explain for Fault {
    fn explain(&self, code: Code) -> Problem {
        let what = match self {
            Self::Protocol { .. } => {
                "The service sent a WebSocket frame the protocol does not allow."
            }
            Self::NotText => "The service sent text that is not UTF-8 over a WebSocket.",
            Self::TooLong => "The service sent a WebSocket message longer than is taken.",
        };
        let todo = match self {
            Self::TooLong => {
                "Allow longer messages in the handshake if the service sends them, or ask it for less."
            }
            Self::Protocol { .. } | Self::NotText => {
                "Check that the address is the service's WebSocket, and tell its owner if it is."
            }
        };
        let means = "The socket was closed, and what it was sending was lost.";
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dial;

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
        }
    }

    #[test]
    fn each_url_that_is_no_socket_s_says_what_to_do() {
        for (error, what) in [
            (
                NotASocket::Scheme,
                "The address of the WebSocket is no ws: or wss: URL.",
            ),
            (
                NotASocket::User,
                "The address of the WebSocket names a user.",
            ),
            (
                NotASocket::Host,
                "The address of the WebSocket names no host that can be read.",
            ),
            (
                NotASocket::Port,
                "The port in the address of the WebSocket cannot be read.",
            ),
            (
                NotASocket::Target,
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
        }
    }

    #[test]
    fn each_fault_says_what_to_do() {
        let other =
            "Check that the address is the service's WebSocket, and tell its owner if it is.";
        for (fault, what, todo) in [
            (
                Fault::Protocol {
                    why: "a frame from the server is masked",
                },
                "The service sent a WebSocket frame the protocol does not allow.",
                other,
            ),
            (
                Fault::NotText,
                "The service sent text that is not UTF-8 over a WebSocket.",
                other,
            ),
            (
                Fault::TooLong,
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
        }
    }
}
