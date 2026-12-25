//! The stdio transport: one message a line, in and out.
//!
//! A client writes each message as one line of UTF-8 to the server's
//! standard input, and reads one a line from its standard output. A
//! message holds no line end of its own. Nothing here reads or writes: the
//! host hands over the bytes it read, and writes the lines it is given.

use std::fmt;

use lunarlight_json::rpc::{Failure, Id, Reply, Version};

use crate::error::{Error, Reason};
use crate::limits::Limits;

/// The lines of an input, taken as its bytes come, each within the bytes
/// of a message.
pub struct Lines {
    held: Vec<u8>,
    most: usize,
    /// Whether the line being read was refused as too long, so the rest of
    /// it is passed over.
    skipping: bool,
}

/// How many bytes it holds, never what they say.
impl fmt::Debug for Lines {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lines")
            .field("held", &self.held.len())
            .field("skipping", &self.skipping)
            .finish_non_exhaustive()
    }
}

impl Lines {
    /// A reader of lines of at most the bytes `limits` give a message.
    #[must_use]
    pub const fn new(limits: Limits) -> Self {
        Self {
            held: Vec::new(),
            most: limits.most_bytes(),
            skipping: false,
        }
    }

    /// How many bytes of a line not yet ended it holds.
    #[must_use]
    pub fn held(&self) -> usize {
        self.held.len()
    }

    /// Takes `bytes` as they were read, and gives the lines they end, in
    /// order: each a message, or the refusal of a line. A line ends at
    /// `\n`, a `\r` before it is no part of it, and an empty line is
    /// passed over.
    ///
    /// A refusal is [`Reason::TooLarge`] for a line longer than a message
    /// may be, given once as it grows past the bound, with the rest of the
    /// line passed over, and [`Reason::Encoding`] for one that is no
    /// UTF-8. The reader goes on with the next line after either.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Result<String, Error>> {
        let mut lines = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            let Some(end) = rest.iter().position(|byte| *byte == b'\n') else {
                lines.extend(self.take(rest));
                break;
            };
            let (part, after) = rest.split_at(end);
            lines.extend(self.take(part));
            lines.extend(self.end());
            rest = after.get(1..).unwrap_or_default();
        }
        lines
    }

    /// The line the input ended in without a line end, where it holds
    /// one: a client that closes its output may leave the last unended.
    pub fn finish(&mut self) -> Option<Result<String, Error>> {
        self.end()
    }

    /// Holds `part` of a line, or refuses the line where it grows past
    /// the bound.
    fn take(&mut self, part: &[u8]) -> Option<Result<String, Error>> {
        if self.skipping {
            return None;
        }
        let room = self.most.saturating_sub(self.held.len());
        if part.len() > room {
            self.held = Vec::new();
            self.skipping = true;
            return Some(Err(Error::new(Reason::TooLarge)));
        }
        self.held.extend_from_slice(part);
        None
    }

    /// Ends the line held, and gives it where it is a message.
    fn end(&mut self) -> Option<Result<String, Error>> {
        if self.skipping {
            self.skipping = false;
            return None;
        }
        let mut line = std::mem::take(&mut self.held);
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        if line.is_empty() {
            return None;
        }
        Some(String::from_utf8(line).map_err(|_| Error::new(Reason::Encoding)))
    }
}

/// `message` as the line an output takes: itself and a line end.
///
/// # Errors
///
/// [`Reason::Newline`] where the message holds a line end of its own,
/// which would be read as two messages.
pub fn line(message: &str) -> Result<String, Error> {
    if message.contains(['\n', '\r']) {
        return Err(Error::new(Reason::Newline));
    }
    Ok(format!("{message}\n"))
}

/// The reply to a line that was refused as `error`, which names no
/// request: one too long is JSON-RPC's invalid request, as a session
/// answers a message too long, and anything else its parse error.
#[must_use]
pub fn refused(error: &Error) -> String {
    let failure = match error.reason() {
        Reason::TooLarge => Failure::INVALID_REQUEST,
        _ => Failure::PARSE_ERROR,
    };
    Reply::error(Version::Two, Id::Null, failure).compact()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(lines: Vec<Result<String, Error>>) -> Vec<Result<String, &'static str>> {
        lines
            .into_iter()
            .map(|line| line.map_err(|error| error.kind()))
            .collect()
    }

    fn reader(most: usize) -> Lines {
        Lines::new(Limits::new().bytes(most))
    }

    #[test]
    fn lines_are_given_as_they_end_however_the_bytes_come() {
        let mut lines = reader(8);
        assert_eq!(lines.feed(b"").len(), 0);
        assert_eq!(lines.feed(b"ab").len(), 0);
        assert_eq!(lines.held(), 2);
        assert_eq!(
            kinds(lines.feed(b"c\nde\n\nf")),
            [Ok("abc".to_owned()), Ok("de".to_owned())]
        );
        assert_eq!(lines.held(), 1);
        assert_eq!(kinds(lines.feed(b"\n")), [Ok("f".to_owned())]);
        assert_eq!(lines.held(), 0);
        // A carriage return before the line end is no part of the line.
        assert_eq!(
            kinds(lines.feed(b"g\r\n\r\nh\rj\r\n")),
            [Ok("g".to_owned()), Ok("h\rj".to_owned())]
        );
        assert_eq!(lines.feed(b"k\r").len(), 0);
        assert_eq!(kinds(lines.feed(b"\n")), [Ok("k".to_owned())]);
        assert_eq!(
            kinds(lines.feed("\u{e9}\n".as_bytes())),
            [Ok("\u{e9}".to_owned())]
        );
    }

    #[test]
    fn a_line_is_as_long_as_a_message_may_be_and_no_longer() {
        let mut lines = reader(4);
        assert_eq!(kinds(lines.feed(b"abcd\n")), [Ok("abcd".to_owned())]);
        assert_eq!(lines.feed(b"ab").len(), 0);
        assert_eq!(lines.feed(b"cd").len(), 0);
        assert_eq!(
            kinds(lines.feed(b"\nabcde")),
            [Ok("abcd".to_owned()), Err("too_large")]
        );
        // The rest of the line is passed over, and the next is read.
        assert_eq!(lines.held(), 0);
        assert_eq!(lines.feed(b"fgh").len(), 0);
        assert_eq!(lines.held(), 0);
        assert_eq!(kinds(lines.feed(b"ij\nkl\n")), [Ok("kl".to_owned())]);
        assert_eq!(lines.feed(b"abc").len(), 0);
        assert_eq!(
            kinds(lines.feed(b"de\nf\n")),
            [Err("too_large"), Ok("f".to_owned())]
        );
        // The carriage return counts until the line ends.
        assert_eq!(kinds(lines.feed(b"abc\r\n")), [Ok("abc".to_owned())]);
        assert_eq!(kinds(lines.feed(b"abcd\r\n")), [Err("too_large")]);
    }

    #[test]
    fn a_line_that_is_no_utf8_is_refused_and_the_next_is_read() {
        let mut lines = reader(8);
        assert_eq!(
            kinds(lines.feed(b"\xff\nab\n")),
            [Err("not_utf8"), Ok("ab".to_owned())]
        );
        assert_eq!(lines.feed(b"\xc3").len(), 0);
        assert_eq!(kinds(lines.feed(b"\xa9\n")), [Ok("\u{e9}".to_owned())]);
    }

    #[test]
    fn the_last_line_may_be_left_unended() {
        let mut lines = reader(4);
        assert_eq!(
            lines
                .finish()
                .map(|line| line.map_err(|error| error.kind())),
            None
        );
        lines.feed(b"ab");
        assert_eq!(
            lines
                .finish()
                .map(|line| line.map_err(|error| error.kind())),
            Some(Ok("ab".to_owned()))
        );
        assert_eq!(lines.held(), 0);
        lines.feed(b"ab\r");
        assert_eq!(
            lines
                .finish()
                .map(|line| line.map_err(|error| error.kind())),
            Some(Ok("ab".to_owned()))
        );
        lines.feed(b"\xff");
        assert_eq!(
            lines
                .finish()
                .map(|line| line.map_err(|error| error.kind())),
            Some(Err("not_utf8"))
        );
        // A line refused as too long was refused when it grew.
        assert_eq!(kinds(lines.feed(b"abcde")), [Err("too_large")]);
        assert_eq!(
            lines
                .finish()
                .map(|line| line.map_err(|error| error.kind())),
            None
        );
        assert_eq!(kinds(lines.feed(b"ab\n")), [Ok("ab".to_owned())]);
    }

    #[test]
    fn a_message_is_written_as_one_line() {
        assert_eq!(line("{}").unwrap(), "{}\n");
        assert_eq!(line("").unwrap(), "\n");
        for bad in ["a\nb", "a\rb", "a\n", "\r"] {
            assert_eq!(line(bad).unwrap_err().kind(), "embedded_newline", "{bad:?}");
        }
    }

    #[test]
    fn a_refused_line_is_answered_by_no_id() {
        assert_eq!(
            refused(&Error::new(Reason::TooLarge)),
            r#"{"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid Request"},"id":null}"#
        );
        assert_eq!(
            refused(&Error::new(Reason::Encoding)),
            r#"{"jsonrpc":"2.0","error":{"code":-32700,"message":"Parse error"},"id":null}"#
        );
    }

    #[test]
    fn a_reader_prints_how_much_it_holds_and_not_what() {
        let mut lines = reader(64);
        lines.feed(b"hunter2");
        assert_eq!(
            format!("{lines:?}"),
            "Lines { held: 7, skipping: false, .. }"
        );
    }
}
