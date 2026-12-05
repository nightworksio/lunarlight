use super::*;
use crate::{Options, parse};

/// What a reader reads back from `<a b="…">…</a>` with `text` written in
/// both places.
fn read_back(escape: Escape, text: &str, quote: Quote) -> (String, String) {
    let q = quote.char();
    let value = escape.attribute(text, quote);
    let written = format!("<a b={q}{value}{q}>{}</a>", escape.text(text));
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
    assert!(matches!(escape.text("a > b\n"), Cow::Borrowed("a > b\n")));
    assert_eq!(escape.text("a&b"), "a&amp;b");
    // A line's end stays as it is where the text is escaped for another
    // reason; read back, `\r\n` would not tell the two apart.
    assert_eq!(escape.text("a&\nb"), "a&amp;\nb");
    assert_eq!(escape.text("a<b"), "a&lt;b");
    assert_eq!(escape.text("]]>"), "]]&gt;");
    assert_eq!(escape.text("] ]>"), "] ]>");
    assert_eq!(escape.text("\r"), "&#13;");
    assert_eq!(escape.text("]]"), "]]");
    let greater = Escape::new().greater(true);
    assert_eq!(greater.text("a>b"), "a&gt;b");
    assert!(matches!(greater.text("ab"), Cow::Borrowed("ab")));
    let crlf = Escape::new().line(LineEnd::CrLf);
    assert_eq!(crlf.text("a\nb"), "a\r\nb");
    assert!(matches!(crlf.text("a>b"), Cow::Borrowed("a>b")));
    assert_eq!(Escape::default(), Escape::new());
    assert_eq!(LineEnd::default(), LineEnd::Lf);
}

#[test]
fn a_value_is_escaped_for_its_quote() {
    let escape = Escape::new();
    assert_eq!(escape.attribute("a\"b'c", Quote::Double), "a&quot;b'c");
    assert_eq!(escape.attribute("a\"b'c", Quote::Single), "a\"b&apos;c");
    assert_eq!(escape.attribute("&<>", Quote::Double), "&amp;&lt;>");
    assert_eq!(escape.attribute("\t\n\r", Quote::Double), "&#9;&#10;&#13;");
    assert!(matches!(
        escape.attribute("a>b'", Quote::Double),
        Cow::Borrowed(_)
    ));
    assert!(matches!(
        escape.attribute("a\"", Quote::Single),
        Cow::Borrowed(_)
    ));
    for special in ["&", "<", "\t", "\n", "\r"] {
        assert!(
            matches!(escape.attribute(special, Quote::Double), Cow::Owned(_)),
            "{special:?}"
        );
    }
    let greater = Escape::new().greater(true);
    assert_eq!(greater.attribute("a>b", Quote::Double), "a&gt;b");
    assert!(matches!(
        greater.attribute("ab", Quote::Double),
        Cow::Borrowed("ab")
    ));
}

#[test]
fn markup_that_is_kept_is_written_as_it_is() {
    let keep = |tag: &str| tag.starts_with("<x");
    let escape = Escape::new().line(LineEnd::CrLf);
    assert_eq!(
        escape.text_keeping("a<x id=\">\"/>&<b>]]>\n\r", keep),
        "a<x id=\">\"/>&amp;&lt;b>]]&gt;\r\n&#13;"
    );
    let greater = Escape::new().greater(true);
    assert_eq!(greater.text_keeping("<b>", keep), "&lt;b&gt;");
    assert_eq!(greater.text_keeping("<x", keep), "&lt;x");
    let all = |_: &str| true;
    assert_eq!(
        Escape::new().text_keeping("<!-- c -->&<?p?><y a='>'>", all),
        "<!-- c -->&amp;<?p?><y a='>'>"
    );
    assert_eq!(Escape::new().text_keeping("<!-- c", all), "&lt;!-- c");
    assert_eq!(Escape::new().text_keeping("<?p", all), "&lt;?p");
}

#[test]
fn a_tag_ends_at_the_first_unquoted_greater_than() {
    assert_eq!(markup("<a b='>' c=\">\">rest"), Some(15));
    assert_eq!(markup("<a b='\"'>"), Some(9));
    assert_eq!(markup("<!--x-->y"), Some(8));
    assert_eq!(markup("<?p?>y"), Some(5));
    assert_eq!(markup("<a b='>"), None);
}

#[test]
fn a_quote_is_its_character() {
    assert_eq!(Quote::Double.char(), '"');
    assert_eq!(Quote::Single.char(), '\'');
}
