use std::fmt;

use super::*;

/// The kinds of a reader whose lines end at `\n` alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Trailing,
    TooDeep { limit: usize },
}

impl Reason for Kind {
    const ENDS: Ends = Ends::Newline;

    fn name(self) -> &'static str {
        match self {
            Self::Trailing => "trailing",
            Self::TooDeep { .. } => "too_deep",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Trailing => f.write_str("something follows the value"),
            Self::TooDeep { limit } => write!(f, "the text nests deeper than {limit}"),
        }
    }
}

/// The same kinds, of a reader whose lines end at any line end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Any(Kind);

impl Reason for Any {
    const ENDS: Ends = Ends::All;

    fn name(self) -> &'static str {
        self.0.name()
    }
}

impl fmt::Display for Any {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[test]
fn a_refusal_says_its_kind_its_byte_and_its_line() {
    let refusal = Refusal::new(Kind::TooDeep { limit: 2 }, "a\nb\rc", 4);
    assert_eq!(refusal.reason(), Kind::TooDeep { limit: 2 });
    assert_eq!(refusal.kind(), "too_deep");
    assert_eq!((refusal.at(), refusal.line()), (4, 2));
    assert_eq!(refusal.place(), Place::new("a\nb\rc", Ends::Newline, 4));
    assert_eq!(refusal.to_string(), "line 2: the text nests deeper than 2");
    assert_eq!(
        format!("{refusal:?}"),
        "Error { kind: TooDeep { limit: 2 }, at: 4, line: 2 }"
    );
}

#[test]
fn the_line_is_counted_by_the_reader_s_line_ends() {
    let newline = Refusal::new(Kind::Trailing, "a\rb\r\nc", 5);
    let any = Refusal::new(Any(Kind::Trailing), "a\rb\r\nc", 5);
    assert_eq!((newline.line(), any.line()), (2, 3));
    assert_eq!(any.kind(), "trailing");
    assert_eq!(any.to_string(), "line 3: something follows the value");
}

#[test]
fn bytes_are_counted_in_the_longest_start_of_them_that_is_text() {
    let whole = Refusal::in_bytes(Kind::Trailing, b"a\nb\nc", 4);
    assert_eq!(whole, Refusal::new(Kind::Trailing, "a\nb\nc", 4));
    let broken = Refusal::in_bytes(Kind::Trailing, b"a\nb\xff\nc\nd", 7);
    assert_eq!(broken, Refusal::new(Kind::Trailing, "a\nb", 7));
    assert_eq!((broken.at(), broken.line()), (7, 2));
    let first = Refusal::in_bytes(Kind::Trailing, b"\xff\n\n", 0);
    assert_eq!((first.at(), first.line()), (0, 1));
    let cut = Refusal::in_bytes(Kind::Trailing, "a\n\u{e9}".as_bytes().get(..3).unwrap(), 3);
    assert_eq!(cut, Refusal::new(Kind::Trailing, "a\n", 3));
}

#[test]
fn a_byte_past_the_end_is_kept_on_the_last_line() {
    let refusal = Refusal::new(Kind::Trailing, "a\nb", 99);
    assert_eq!((refusal.at(), refusal.line()), (99, 2));
    let error: &dyn std::error::Error = &refusal;
    assert!(error.source().is_none());
}
