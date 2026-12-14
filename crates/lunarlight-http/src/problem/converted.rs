//! A request or a response that could not be handed between this crate
//! and the `http` crate's types, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::converted::ConversionError;

/// Whose fault it is follows from the kind: a request received that names
/// no method, target or host this crate reads is its sender's, and a
/// message this application wrote, or passes on, is its own.
impl Explain for ConversionError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Method => (
                "A request came with a method this application does not take.",
                "It is answered without being acted on.",
                "Send it with GET, HEAD, POST, PUT, PATCH or DELETE.",
            ),
            Self::Target | Self::Host | Self::Login => (
                "A request does not name one place it was sent to.",
                "It is answered without being acted on.",
                "Send it to an http or https URL with one host, no login, and a path from the \
                 root, as the detail says.",
            ),
            Self::Header(_) | Self::Status | Self::Body(_) => (
                "A message could not be handed on as it is written.",
                "It is not sent.",
                "Write it otherwise, as the detail says.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capped::TooLong;
    use crate::headers::{HeaderError, HeaderKind};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-3" { status: 400, title: "Refused", docs: "Correct it." }
    }

    #[test]
    fn a_request_received_is_its_sender_s_to_correct_and_a_message_written_its_writer_s() {
        let header = ConversionError::Header(HeaderError::new(HeaderKind::Value, 3));
        for (error, todo) in [
            (ConversionError::Method, "Send it with GET"),
            (ConversionError::Target, "Send it to an http or https URL"),
            (ConversionError::Host, "Send it to an http or https URL"),
            (ConversionError::Login, "Send it to an http or https URL"),
            (header.clone(), "Write it otherwise"),
            (ConversionError::Status, "Write it otherwise"),
            (ConversionError::Body(TooLong::new(4)), "Write it otherwise"),
        ] {
            let explained = error.explain(REFUSED);
            assert_eq!(explained.code(), REFUSED);
            assert!(explained.todo().starts_with(todo), "{error}");
            assert_eq!(explained.detail(), Some(error.to_string().as_str()));
        }
        let method = ConversionError::Method.explain(REFUSED);
        assert_eq!(method.means(), "It is answered without being acted on.");
        assert_eq!(header.explain(REFUSED).means(), "It is not sent.");
        assert!(header.explain(REFUSED).what().starts_with("A message"));
        assert!(method.what().contains("method"));
        assert!(
            ConversionError::Host
                .explain(REFUSED)
                .what()
                .contains("one place")
        );
    }
}
