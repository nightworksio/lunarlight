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
fn bytes_are_counted_whole_whether_or_not_they_are_text() {
    let whole = Refusal::in_bytes(Kind::Trailing, b"a\nb\nc", 4);
    assert_eq!(whole, Refusal::new(Kind::Trailing, "a\nb\nc", 4));
    // The line ends after a byte that is no text still end their lines:
    // `d` is on the fourth, where an editor shows it.
    let broken = Refusal::in_bytes(Kind::Trailing, b"a\nb\xff\nc\nd", 7);
    assert_eq!((broken.at(), broken.line()), (7, 4));
    let first = Refusal::in_bytes(Kind::Trailing, b"\xff\n\n", 0);
    assert_eq!((first.at(), first.line()), (0, 1));
    let cut = Refusal::in_bytes(Kind::Trailing, "a\n\u{e9}".as_bytes().get(..3).unwrap(), 3);
    assert_eq!(cut, Refusal::new(Kind::Trailing, "a\n", 3));
}

#[test]
fn bytes_count_their_line_ends_as_a_text_does() {
    // A `\r\n` is one line end, which a byte between its halves is not
    // past, a lone `\r` is one where the reader's ends say so, and a byte
    // past the end is on the last line.
    for (bytes, at, any, newline) in [
        (&b"a\r\nb"[..], 1, 1, 1),
        (b"a\r\nb", 2, 1, 1),
        (b"a\r\nb", 3, 2, 2),
        (b"a\rb\xfe\rc", 5, 3, 1),
        (b"a\n\xfe", 99, 2, 2),
        (b"", 0, 1, 1),
    ] {
        let counted = (
            Refusal::in_bytes(Any(Kind::Trailing), bytes, at).line(),
            Refusal::in_bytes(Kind::Trailing, bytes, at).line(),
        );
        assert_eq!(counted, (any, newline), "{bytes:?} at {at}");
    }
}

#[test]
fn a_byte_past_the_end_is_kept_on_the_last_line() {
    let refusal = Refusal::new(Kind::Trailing, "a\nb", 99);
    assert_eq!((refusal.at(), refusal.line()), (99, 2));
    let error: &dyn std::error::Error = &refusal;
    assert!(error.source().is_none());
}

#[test]
fn a_refusal_at_a_place_that_is_known_is_the_one_counted_there() {
    let place = Place::new("a\nb\rc", Ends::Newline, 4);
    assert_eq!(
        Refusal::on(Kind::Trailing, place),
        Refusal::new(Kind::Trailing, "a\nb\rc", 4)
    );
}

/// Another language has the sentence of the kind within the one that names
/// the line, as English has it.
#[test]
fn a_refusal_whose_kinds_are_messages_says_the_line_and_the_kind_within_it() {
    #[derive(Debug, Clone, Copy)]
    struct Worded;

    impl fmt::Display for Worded {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("it is off")
        }
    }

    impl Says for Worded {
        fn said(&self) -> lunarlight_said::Said<'_> {
            lunarlight_said::Message::plain("acme.off", "it is off").into()
        }
    }

    impl Reason for Worded {
        const ENDS: Ends = Ends::All;

        fn name(self) -> &'static str {
            "off"
        }
    }

    let refusal = Refusal::new(Worded, "a\nb", 2);
    assert_eq!(refusal.to_string(), "line 2: it is off");
    assert_eq!(refusal.kind(), "off");
    assert_eq!(
        refusal.said().json(),
        r#"{"id":"lines.on_line","arguments":{"line":2,"fault":{"id":"acme.off","arguments":{}}}}"#
    );
}
