//! What a WebSocket received.

use std::fmt;

use crate::frame::by_length;

/// What a WebSocket received next.
///
/// Its `Debug` shows a message's length alone: a message can carry another
/// service's token, as an interaction a chat service hands over does.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Received {
    /// A text message, whole.
    Text(String),
    /// A binary message, whole.
    Binary(Vec<u8>),
    /// A ping or a pong: the other side is there. A ping is answered by the
    /// socket itself.
    Heard,
    /// The socket was closed, with the code the close carried where it
    /// carried one. Nothing more is received.
    Closed(Option<u16>),
}

impl fmt::Debug for Received {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => by_length(f, "Text", text.len()),
            Self::Binary(bytes) => by_length(f, "Binary", bytes.len()),
            Self::Heard => f.write_str("Heard"),
            Self::Closed(Some(code)) => write!(f, "Closed({code})"),
            Self::Closed(None) => f.write_str("Closed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_shown_by_its_length_alone() {
        let token = "tok-4f9a";
        assert_eq!(
            format!("{:?}", Received::Text(token.to_owned())),
            "Text(8 bytes)"
        );
        assert_eq!(
            format!("{:?}", Received::Binary(vec![1, 2])),
            "Binary(2 bytes)"
        );
        assert_eq!(
            format!("{:?}", Received::Text("a".to_owned())),
            "Text(1 byte)"
        );
        assert_eq!(format!("{:?}", Received::Binary(vec![1])), "Binary(1 byte)");
        assert_eq!(format!("{:?}", Received::Heard), "Heard");
        assert_eq!(
            format!("{:?}", Received::Closed(Some(1009))),
            "Closed(1009)"
        );
        assert_eq!(format!("{:?}", Received::Closed(None)), "Closed");
    }
}
