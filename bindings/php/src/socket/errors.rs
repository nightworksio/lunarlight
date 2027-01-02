//! The refusals of a WebSocket's values, each with the enum of its kinds:
//! a frame that cannot be read, a URL no socket opens to, and a dial no
//! connection is made to. Each names its fault and never the bytes or the
//! text: a message, a URL and a host may each carry a credential.

use crate::entries::{invalid_argument_exception, runtime_exception};
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::refusal::{kinds, refusal};
use crate::thrown::thrown_by_factories;

kinds!(
    /// Why what the other side sent cannot be read, which ends the socket.
    FrameFault = "Lunarlight\\Socket\\FrameFault", default Protocol, [
        /// A frame RFC 6455 does not allow, closed with `1002`.
        Protocol = "Protocol": "protocol",
        /// A text message, or a close's reason, that is not UTF-8, closed
        /// with `1007`.
        NotText = "NotText": "not_text",
        /// A message longer than the socket takes, closed with `1009`
        /// before it is held whole.
        TooLong = "TooLong": "too_long",
    ]
);

refusal!(
    /// What the other side sent that cannot be read: why, and the code the
    /// socket is closed with. It holds nothing of what was sent, so it may
    /// be printed.
    FrameError = "Lunarlight\\Socket\\FrameError" extends runtime_exception "\\RuntimeException",
    told lunarlight_socket::frame::FrameError, reason FrameFault, with {
        /// The code the socket is closed with: `1002`, `1007` or `1009`.
        /// `code` is the exception's own, so this is named for the close.
        #[php(getter)]
        pub fn get_close_code(&self) -> i64 {
            self.refusal.map_or(0, |fault| i64::from(fault.code()))
        }

        /// What RFC 6455 does not allow of the frame, for
        /// `FrameFault::Protocol` alone.
        #[php(getter)]
        pub fn get_why(&self) -> Option<String> {
            match self.refusal {
                Some(lunarlight_socket::frame::FrameError::Protocol { why }) => Some(why.to_string()),
                _ => None,
            }
        }
    }
);

kinds!(
    /// Why a URL is no WebSocket's that a socket can be opened to.
    NotASocketKind = "Lunarlight\\Socket\\NotASocketKind", default Scheme, [
        /// Its scheme is neither `ws` nor `wss`, or `//` does not follow it.
        Scheme = "Scheme": "scheme",
        /// It names a user. A credential goes in a header.
        User = "User": "user",
        /// It has no host, or its host's brackets are not closed.
        Host = "Host": "host",
        /// Its port is not decimal digits, or is past 65535.
        Port = "Port": "port",
        /// Its path or query holds what cannot be sent as it is written.
        Target = "Target": "target",
    ]
);

refusal!(
    /// A URL no WebSocket can be opened to: what is wrong, and never what
    /// the URL says, as it may carry a ticket, or a user and a password.
    NotASocket = "Lunarlight\\Socket\\NotASocket" extends invalid_argument_exception "\\InvalidArgumentException",
    told lunarlight_socket::PlaceError, reason NotASocketKind
);

kinds!(
    /// What a dial was given that no connection can be made to.
    NotADialKind = "Lunarlight\\Socket\\NotADialKind", default Host, [
        /// The host is neither an address written as one is nor a host
        /// name.
        Host = "Host": "host",
        /// Port 0, which nothing listens on.
        Port = "Port": "port",
    ]
);

refusal!(
    /// What a dial was given that no connection can be made to. It says
    /// why a host is none, as a host name's refusal says it, and holds
    /// nothing of the host.
    NotADial = "Lunarlight\\Socket\\NotADial" extends invalid_argument_exception "\\InvalidArgumentException",
    told lunarlight_socket::DialError, reason NotADialKind
);

kinds!(
    /// What a frame is: a message, whole, or a control frame.
    Opcode = "Lunarlight\\Socket\\Opcode", default Text, into lunarlight_socket::frame::Opcode, [
        /// A text message.
        Text = "Text": "text",
        /// A binary message.
        Binary = "Binary": "binary",
        /// A close, with its code where it has one.
        Close = "Close": "close",
        /// A ping, which the other side answers with a pong.
        Ping = "Ping": "ping",
        /// A pong, the answer to a ping.
        Pong = "Pong": "pong",
    ]
);
