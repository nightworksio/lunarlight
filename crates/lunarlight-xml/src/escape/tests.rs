use lunarlight_testkit::Seeded;

use super::*;
use crate::{Error, Kind, Options, parse};

/// What a reader reads back from `<a b="…">…</a>` with `text` written in
/// both places.
fn read_back(escape: Escape, text: &str, quote: Quote) -> (String, String) {
    let q = quote.char();
    let value = escape.attribute(text, quote).unwrap();
    let written = format!("<a b={q}{value}{q}>{}</a>", escape.text(text).unwrap());
    let document = parse(&written, Options::new(8)).expect("it is XML");
    let root = document.root();
    (
        root.value("b").unwrap_or_default().to_owned(),
        root.own_text(),
    )
}

#[test]
fn what_is_written_is_read_back() {
    let texts = [
        "",
        "plain",
        "a & b < c > d",
        "]]>",
        "]]]>]]>",
        "it's \"quoted\"",
        "line\nline\r\nline\rline",
        "\ttab",
        "&amp; written out",
        "<b>not a tag</b>",
        "\u{e9}\u{263a}\u{1f600}",
    ];
    let escapes = [
        Escape::new(),
        Escape::new().greater(true),
        Escape::new().line(LineEnd::CrLf),
    ];
    for escape in escapes {
        for quote in [Quote::Double, Quote::Single] {
            for text in texts {
                let (value, said) = read_back(escape, text, quote);
                assert_eq!(value, text, "{escape:?} {quote:?}");
                assert_eq!(said, text, "{escape:?}");
            }
        }
    }
}

#[test]
fn text_is_escaped_as_little_as_it_can_be() {
    let escape = Escape::new();
    assert!(matches!(
        escape.text("a > b\n").unwrap(),
        Cow::Borrowed("a > b\n")
    ));
    assert_eq!(escape.text("a&b").unwrap(), "a&amp;b");
    // A line's end stays as it is where the text is escaped for another
    // reason; read back, `\r\n` would not tell the two apart.
    assert_eq!(escape.text("a&\nb").unwrap(), "a&amp;\nb");
    assert_eq!(escape.text("a<b").unwrap(), "a&lt;b");
    assert_eq!(escape.text("]]>").unwrap(), "]]&gt;");
    assert_eq!(escape.text("] ]>").unwrap(), "] ]>");
    assert_eq!(escape.text("\r").unwrap(), "&#13;");
    assert_eq!(escape.text("]]").unwrap(), "]]");
    let greater = Escape::new().greater(true);
    assert_eq!(greater.text("a>b").unwrap(), "a&gt;b");
    assert!(matches!(greater.text("ab").unwrap(), Cow::Borrowed("ab")));
    let crlf = Escape::new().line(LineEnd::CrLf);
    assert_eq!(crlf.text("a\nb").unwrap(), "a\r\nb");
    assert!(matches!(crlf.text("a>b").unwrap(), Cow::Borrowed("a>b")));
    assert_eq!(Escape::default(), Escape::new());
    assert_eq!(LineEnd::default(), LineEnd::Lf);
}

#[test]
fn a_value_is_escaped_for_its_quote() {
    let escape = Escape::new();
    assert_eq!(
        escape.attribute("a\"b'c", Quote::Double).unwrap(),
        "a&quot;b'c"
    );
    assert_eq!(
        escape.attribute("a\"b'c", Quote::Single).unwrap(),
        "a\"b&apos;c"
    );
    assert_eq!(
        escape.attribute("&<>", Quote::Double).unwrap(),
        "&amp;&lt;>"
    );
    assert_eq!(
        escape.attribute("\t\n\r", Quote::Double).unwrap(),
        "&#9;&#10;&#13;"
    );
    assert!(matches!(
        escape.attribute("a>b'", Quote::Double).unwrap(),
        Cow::Borrowed(_)
    ));
    assert!(matches!(
        escape.attribute("a\"", Quote::Single).unwrap(),
        Cow::Borrowed(_)
    ));
    for special in ["&", "<", "\t", "\n", "\r"] {
        assert!(
            matches!(
                escape.attribute(special, Quote::Double).unwrap(),
                Cow::Owned(_)
            ),
            "{special:?}"
        );
    }
    let greater = Escape::new().greater(true);
    assert_eq!(greater.attribute("a>b", Quote::Double).unwrap(), "a&gt;b");
    assert!(matches!(
        greater.attribute("ab", Quote::Double).unwrap(),
        Cow::Borrowed("ab")
    ));
}

#[test]
fn markup_that_is_kept_is_written_as_it_is() {
    let keep = |tag: &str| tag.starts_with("<x");
    let escape = Escape::new().line(LineEnd::CrLf);
    assert_eq!(
        escape
            .text_keeping("a<x id=\">\"/>&<b>]]>\n\r", keep)
            .unwrap(),
        "a<x id=\">\"/>&amp;&lt;b>]]&gt;\r\n&#13;"
    );
    let greater = Escape::new().greater(true);
    assert_eq!(greater.text_keeping("<b>", keep).unwrap(), "&lt;b&gt;");
    assert_eq!(greater.text_keeping("<x", keep).unwrap(), "&lt;x");
    let all = |_: &str| true;
    assert_eq!(
        Escape::new()
            .text_keeping("<!-- c -->&<?p?><y a='>'>", all)
            .unwrap(),
        "<!-- c -->&amp;<?p?><y a='>'>"
    );
    assert_eq!(
        Escape::new().text_keeping("<!-- c", all).unwrap(),
        "&lt;!-- c"
    );
    assert_eq!(Escape::new().text_keeping("<?p", all).unwrap(), "&lt;?p");
}

/// Where the markup at each `<` of `text` ends.
fn ends(text: &str) -> Vec<Option<usize>> {
    markup_ends(text.bytes().rev(), text.len())
}

/// Where the markup at the start of `text` ends, found by searching from
/// there: what [`markup_ends`] answers for each `<` at once.
fn searched(text: &str) -> Option<usize> {
    for (open, close) in [("<!--", "-->"), ("<?", "?>")] {
        if let Some(rest) = text.strip_prefix(open) {
            let inside = rest.find(close)?;
            return Some([open.len(), inside, close.len()].iter().sum());
        }
    }
    let mut quote = None;
    for (at, char) in text.char_indices() {
        match (quote, char) {
            (None, '"' | '\'') => quote = Some(char),
            (Some(open), _) if open == char => quote = None,
            (None, '>') => return Some(at.saturating_add(1)),
            _ => {}
        }
    }
    None
}

#[test]
fn a_tag_ends_at_the_first_unquoted_greater_than() {
    assert_eq!(ends("<a b='>' c=\">\">rest"), [Some(15)]);
    assert_eq!(ends("<a b='\"'>"), [Some(9)]);
    assert_eq!(ends("<!--x-->y"), [Some(8)]);
    assert_eq!(ends("<?p?>y"), [Some(5)]);
    assert_eq!(ends("<a b='>"), [None]);
    assert_eq!(ends("<a \"'\">"), [Some(7)]);
    assert_eq!(ends("<a '\"'>"), [Some(7)]);
    // A comment's `-->` and an instruction's `?>` are after what opens it.
    assert_eq!(ends("<!-->"), [None]);
    assert_eq!(ends("<!--->"), [None]);
    assert_eq!(ends("<!---->"), [Some(7)]);
    assert_eq!(ends("<?>"), [None]);
    assert_eq!(ends("<??>"), [Some(4)]);
    assert_eq!(ends("<!-x>"), [Some(5)]);
    assert_eq!(ends("x<é>"), [Some(5)]);
    assert_eq!(ends("<a<b>'<c>'>"), [Some(5), Some(5), Some(9)]);
    assert_eq!(ends(""), Vec::<Option<usize>>::new());
}

#[test]
fn every_end_is_where_a_search_from_its_lt_finds_it() {
    let bytes = b"<>\"'!-?a";
    let mut text = Vec::new();
    for length in 0..=6_u32 {
        for mut number in 0..bytes.len().pow(length) {
            text.clear();
            for _ in 0..length {
                text.push(bytes[number % bytes.len()]);
                number /= bytes.len();
            }
            let text = std::str::from_utf8(&text).unwrap();
            let expected: Vec<_> = text
                .match_indices('<')
                .map(|(at, _)| searched(&text[at..]).map(|length| at + length))
                .collect();
            assert_eq!(ends(text), expected, "{text}");
        }
    }
}

#[test]
fn every_byte_is_read_once_however_many_lt_there_are() {
    let mut texts = vec!["<".repeat(1 << 20), "a<b ".repeat(1 << 18)];
    texts.push(format!("{}>", "<'".repeat(1 << 19)));
    texts.push("<!--".repeat(1 << 18));
    texts.push("<?".repeat(1 << 19));
    for text in &texts {
        let mut read = 0_usize;
        let back = text.bytes().rev().inspect(|_| read += 1);
        let found = markup_ends(back, text.len());
        assert_eq!(read, text.len());
        assert_eq!(found.len(), text.matches('<').count());
    }
}

#[test]
fn text_of_many_lt_is_escaped_and_kept_in_one_pass() {
    let text = "<".repeat(1 << 20);
    let escaped = "&lt;".repeat(1 << 20);
    assert_eq!(Escape::new().text(&text).unwrap(), escaped);
    let asked = std::cell::Cell::new(0_usize);
    let keep = |_: &str| {
        asked.set(asked.get() + 1);
        true
    };
    assert_eq!(Escape::new().text_keeping(&text, keep).unwrap(), escaped);
    // No `<` is the start of markup, so none is asked about.
    assert_eq!(asked.get(), 0);
    let text = format!("{}>", "<'".repeat(1 << 19));
    let kept = Escape::new().text_keeping(&text, keep).unwrap();
    // The first `<` is the start of a tag that runs to the end.
    assert_eq!(kept, text);
    assert_eq!(asked.get(), 1);
}

#[test]
fn a_quote_is_its_character() {
    assert_eq!(Quote::Double.char(), '"');
    assert_eq!(Quote::Single.char(), '\'');
}

/// The ends of each range XML 1.0's `Char` leaves out, and just past them.
const REFUSED: [char; 8] = [
    '\u{0}', '\u{8}', '\u{b}', '\u{c}', '\u{e}', '\u{1f}', '\u{fffe}', '\u{ffff}',
];

/// The ends of each range it takes in.
const ACCEPTED: [char; 8] = [
    '\t',
    '\n',
    '\r',
    '\u{20}',
    '\u{d7ff}',
    '\u{e000}',
    '\u{fffd}',
    '\u{10000}',
];

#[test]
fn a_character_no_spelling_makes_xml_is_refused_wherever_it_would_go() {
    let escape = Escape::new();
    let keep = |_: &str| true;
    for char in REFUSED {
        let text = format!("a&{char}b");
        let refused = Unwritable { char, at: 2 };
        assert_eq!(escape.text(&text), Err(refused), "{char:?}");
        assert_eq!(
            escape.attribute(&text, Quote::Double),
            Err(refused),
            "{char:?}"
        );
        assert_eq!(escape.text_keeping(&text, keep), Err(refused), "{char:?}");
        assert!(!crate::is_char(char), "{char:?}");
    }
    // Markup that would be kept is refused too: it is written as it is.
    let tag = "<x a='\u{1}'/>";
    assert_eq!(
        escape.text_keeping(tag, keep),
        Err(Unwritable {
            char: '\u{1}',
            at: 6
        })
    );
    // The first of several is named.
    assert_eq!(
        escape
            .text("\u{e9}\u{0}\u{1}")
            .map_err(|refused| (refused.char(), refused.at())),
        Err(('\u{0}', 2))
    );
}

#[test]
fn every_character_xml_holds_is_written() {
    let escape = Escape::new();
    for char in ACCEPTED {
        let text = format!("a{char}b");
        assert!(crate::is_char(char), "{char:?}");
        assert!(escape.text(&text).is_ok(), "{char:?}");
        assert!(escape.attribute(&text, Quote::Single).is_ok(), "{char:?}");
        assert!(escape.text_keeping(&text, |_| true).is_ok(), "{char:?}");
        let (value, said) = read_back(escape, &text, Quote::Double);
        assert_eq!(
            (value.as_str(), said.as_str()),
            (text.as_str(), text.as_str())
        );
    }
}

#[test]
fn a_refusal_names_its_character_and_where_it_is() {
    let refused = Escape::new().text("Bell\u{7}").unwrap_err();
    assert_eq!(
        (refused.char(), refused.at(), refused.kind()),
        ('\u{7}', 4, "unwritable")
    );
    assert_eq!(
        refused.to_string(),
        "U+0007 at byte 4 is a character XML cannot hold"
    );
    let high = Escape::new().text("\u{ffff}").unwrap_err();
    assert_eq!(
        high.to_string(),
        "U+FFFF at byte 0 is a character XML cannot hold"
    );
}

/// Text made of every kind of character that matters to the escaper, and of
/// characters drawn from the whole range: what is written is read back as
/// it was given, or it is refused at a character XML cannot hold.
/// `text` with each character that would be markup written by reference,
/// and every other as it is.
fn spelled_out(text: &str) -> String {
    text.chars()
        .map(|char| match char {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            other => other.to_string(),
        })
        .collect()
}

#[test]
fn text_is_read_back_as_it_was_given_or_refused() {
    let alphabet = [
        '&',
        '<',
        '>',
        ']',
        '"',
        '\'',
        '\t',
        '\n',
        '\r',
        ' ',
        'a',
        '\u{e9}',
        '\u{0}',
        '\u{1f}',
        '\u{7f}',
        '\u{fffe}',
        '\u{ffff}',
        '\u{d7ff}',
        '\u{e000}',
        '\u{1f600}',
    ];
    let mut seeded = Seeded::new(0x9E37_79B9);
    let escapes = [
        Escape::new(),
        Escape::new().greater(true),
        Escape::new().line(LineEnd::CrLf),
    ];
    for round in 0..2_000 {
        let length = seeded.below(12);
        let text: String = (0..length)
            .map(|_| {
                if seeded.below(3) == 0 {
                    let drawn = u32::try_from(seeded.below(0x11_0000)).unwrap();
                    char::from_u32(drawn).unwrap_or('\u{fffd}')
                } else {
                    alphabet[seeded.below(alphabet.len())]
                }
            })
            .collect();
        let escape = escapes[round % escapes.len()];
        let quote = if round % 2 == 0 {
            Quote::Double
        } else {
            Quote::Single
        };
        let first = text.char_indices().find(|(_, char)| !crate::is_char(*char));
        // Written raw, with only what is markup spelled out, it is refused
        // where the escaper refuses it.
        let raw = spelled_out(&text);
        let written = format!("<a b=\"{raw}\">{raw}</a>");
        let refusal = raw
            .find(|char| !crate::is_char(char))
            .map(|at| Error::new(Kind::Character, &written, "<a b=\"".len() + at));
        let read = parse(&written, Options::new(8)).map(|_| ());
        assert_eq!(read, refusal.map_or(Ok(()), Err), "{written:?}");
        if let Some((at, char)) = first {
            let refused = Unwritable { char, at };
            assert_eq!(escape.text(&text), Err(refused), "{text:?}");
            assert_eq!(escape.attribute(&text, quote), Err(refused), "{text:?}");
        } else {
            let (value, said) = read_back(escape, &text, quote);
            assert_eq!(value, text, "{escape:?} {quote:?}");
            assert_eq!(said, text, "{escape:?}");
        }
    }
}

#[test]
fn html_text_and_values_are_written_in_one_pass_with_both_quotes() {
    let escape = HtmlEscape::new();
    for (text, written) in [
        ("", ""),
        ("plain", "plain"),
        ("a & b < c > d", "a &amp; b &lt; c &gt; d"),
        (r#"it's "quoted""#, "it&#39;s &quot;quoted&quot;"),
        ("&amp;", "&amp;amp;"),
        (
            "line\nline\r\nline\rline\ttab\u{c}feed",
            "line\nline\r\nline\rline\ttab\u{c}feed",
        ),
        ("\u{e9}\u{263a}\u{1f600}", "\u{e9}\u{263a}\u{1f600}"),
        ("]]>", "]]&gt;"),
    ] {
        assert_eq!(escape.escape(text), written, "{text:?}");
    }
    assert!(matches!(escape.escape("plain"), Cow::Borrowed("plain")));
    assert!(matches!(escape.escape("a\u{1}b"), Cow::Borrowed(_)));
    assert_eq!(HtmlEscape::default(), HtmlEscape::new());
}

#[test]
fn html_text_alone_may_keep_its_quotes() {
    let text = HtmlEscape::new().quotes(false);
    assert_eq!(text.escape(r#"it's "a" <b>"#), r#"it's "a" &lt;b&gt;"#);
    assert!(matches!(text.escape(r#"it's "a""#), Cow::Borrowed(_)));
}

#[test]
fn html_element_text_has_only_its_ampersands_and_less_thans_escaped() {
    for escape in [HtmlEscape::new(), HtmlEscape::new().quotes(false)] {
        for (text, written) in [
            ("", ""),
            ("plain", "plain"),
            ("a & b < c > d", "a &amp; b &lt; c > d"),
            (r#"it's "quoted""#, r#"it's "quoted""#),
            ("&amp;", "&amp;amp;"),
            ("<b>not a tag</b>", "&lt;b>not a tag&lt;/b>"),
            ("]]>", "]]>"),
            (
                "line\nline\r\nline\rline\ttab\u{c}feed",
                "line\nline\r\nline\rline\ttab\u{c}feed",
            ),
            ("\u{e9}\u{263a}\u{1f600}", "\u{e9}\u{263a}\u{1f600}"),
        ] {
            assert_eq!(escape.text(text), written, "{text:?}");
        }
        assert!(matches!(escape.text(r#"a > "b" 'c'"#), Cow::Borrowed(_)));
        assert!(matches!(escape.text("a\u{1}b"), Cow::Borrowed(_)));
        assert!(matches!(escape.text("a & b"), Cow::Owned(_)));
        assert!(matches!(escape.text("a < b"), Cow::Owned(_)));
    }
}

#[test]
fn html_element_text_keeps_or_drops_a_control_character_as_asked() {
    let controls = "a\u{0}b\u{1}c\u{7f}d\u{9f}e";
    assert_eq!(HtmlEscape::new().text(controls), controls);
    let dropped = HtmlEscape::new().controls(Controls::Dropped);
    assert_eq!(dropped.text(controls), "abcde");
    assert_eq!(dropped.text("\u{0}<\u{1}'>\""), "&lt;'>\"");
    assert!(matches!(dropped.text("\t\n\r'\">"), Cow::Borrowed(_)));
}

#[test]
fn a_control_character_html_takes_in_no_spelling_is_kept_or_dropped_as_asked() {
    let controls = "a\u{0}b\u{1}c\u{8}d\u{b}e\u{e}f\u{1f}g\u{7f}h\u{80}i\u{9f}j";
    assert_eq!(HtmlEscape::new().escape(controls), controls);
    assert_eq!(
        HtmlEscape::new().controls(Controls::Kept).escape(controls),
        controls
    );
    let dropped = HtmlEscape::new().controls(Controls::Dropped);
    assert_eq!(dropped.escape(controls), "abcdefghij");
    assert_eq!(dropped.escape("\u{0}<\u{1}'"), "&lt;&#39;");
    assert_eq!(dropped.escape("\t\n\u{c}\r \u{a0}"), "\t\n\u{c}\r \u{a0}");
    assert!(matches!(dropped.escape("\t\n\r"), Cow::Borrowed(_)));
    assert_eq!(Controls::default(), Controls::Kept);
}

#[cfg(feature = "html")]
#[test]
fn what_html_escape_writes_an_html_reader_reads_back() {
    let escape = HtmlEscape::new().controls(Controls::Dropped);
    for text in [
        "a & b < c > d",
        r#"it's "quoted""#,
        "&amp; written out",
        "<b>not a tag</b>",
        "a > b ]]> c",
        "&copy &notit; &#x41",
        "line\nline\ttab",
        "\u{e9}\u{263a}\u{1f600}",
    ] {
        let value = escape.escape(text);
        for quote in ['"', '\''] {
            let written = format!("<a b={quote}{value}{quote}>{value}</a>");
            let document = parse(&written, Options::new(8).html()).expect("it is HTML");
            let root = document.root();
            assert_eq!(root.value("b"), Some(text), "{written}");
            assert_eq!(root.own_text(), text, "{written}");
        }
        let written = format!("<a>{}</a>", escape.text(text));
        let document = parse(&written, Options::new(8).html()).expect("it is HTML");
        assert_eq!(document.root().own_text(), text, "{written}");
    }
}
