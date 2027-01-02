//! How an `&` is escaped: only before a reference `CommonMark` decodes,
//! looked for no further than the longest reference takes.

#[cfg(feature = "parse")]
use markdown::mdast::Node;

use super::super::escape::MOST_REFERENCE_BYTES;
use super::*;
#[cfg(feature = "parse")]
use crate::{Options, parse, tree};

/// The text a `CommonMark` reader finds in `markdown`, every piece of it in
/// order.
#[cfg(feature = "parse")]
fn read_text(markdown: &str) -> String {
    let document = parse(markdown, &Options::new()).unwrap();
    let mut text = String::new();
    tree::walk(document.tree(), |node, _| {
        if let Node::Text(piece) = node {
            text.push_str(&piece.value);
        }
    });
    text
}

/// HTML with an `&` in its text, and the Markdown it is written as.
const AMPERSANDS: &[(&str, &str)] = &[
    ("<p>a &amp; c</p>", "a & c"),
    ("<p>AT&amp;T and Q&amp;A</p>", "AT&T and Q&A"),
    ("<p>&amp;copy;</p>", "\\&copy;"),
    (
        "<p>Only &amp;mystery; a summary</p>",
        "Only &mystery; a summary",
    ),
    // A `#` is escaped, so no `&` before one starts a reference.
    (
        "<p>&amp;#38; &amp;#x26; &amp;#12345678;</p>",
        "&\\#38; &\\#x26; &\\#12345678;",
    ),
    (
        "<p>&amp;Amp; &amp;AMP; &amp;copy</p>",
        "&Amp; \\&AMP; &copy",
    ),
    // A reference that text written later ends, with an element that
    // adds nothing between, is escaped once it is ended.
    ("<p>a &amp;<span></span>copy; b</p>", "a \\&copy; b"),
    ("<p>&amp;co<span>p</span>y;</p>", "\\&copy;"),
    ("<p>&amp;co<span>p</span>y</p>", "&copy"),
    // The longest name, ended across an element one letter or its `;`
    // before its end.
    (
        "<p>&amp;CounterClockwiseContourIntegra<span></span>l;</p>",
        "\\&CounterClockwiseContourIntegral;",
    ),
    (
        "<p>&amp;CounterClockwiseContourIntegral<span></span>;</p>",
        "\\&CounterClockwiseContourIntegral;",
    ),
    (
        "<p>&amp;CounterClockwiseContourIntegral<span></span>s;</p>",
        "&CounterClockwiseContourIntegrals;",
    ),
    ("<p>a &amp;<span></span> copy;</p>", "a & copy;"),
    ("<p>&amp;<b>copy;</b></p>", "&**copy;**"),
    ("<ul><li>&amp;<span></span>lt;</li></ul>", "- \\&lt;"),
    // A link with no target writes nothing where it starts, and the
    // place it keeps moves on past the escape.
    ("<p>&amp;<a>lt;</a> b</p>", "\\&lt; b"),
];

#[test]
fn an_ampersand_is_escaped_only_where_commonmark_reads_a_reference() {
    for &(html, written) in AMPERSANDS {
        assert_eq!(md(html), written, "{html}");
    }
    // Code reads no reference, and nothing in it is escaped.
    assert_eq!(md("<code>&amp;copy;</code>"), "`&copy;`");
    // In a quote, the place it starts at stays where it is.
    assert_eq!(
        md("<blockquote>&amp;<span></span>lt;</blockquote>"),
        "> \\&lt;"
    );
    assert_eq!(
        md("<blockquote>a &amp;<span></span>lt;</blockquote>"),
        "> a \\&lt;"
    );
    // An `&` is held only while a reference could still end, so letters
    // written after it in many pieces are each looked at a bounded number
    // of times.
    let pieces = "a<a></a>".repeat(30_000);
    assert_eq!(
        md(&format!("<p>&amp;{pieces};</p>")),
        format!("&{};", "a".repeat(30_000))
    );
    let longest = "a".repeat(MOST_REFERENCE_BYTES);
    assert!(unfinished(&longest[1..]));
    assert!(!unfinished(&longest));
}

#[test]
fn an_escape_moves_on_each_place_kept_after_it_and_no_other() {
    let mut writer = Writer::new(Form::Markdown);
    writer.out.push_str("[a &b");
    let item = |start, body| Item {
        start,
        body,
        alone: false,
        before: None,
    };
    let link = |from| Link { target: None, from };
    let quote = |start| Quote {
        start,
        indent: 0,
        beside: false,
    };
    writer.links = vec![link(1), link(3), link(4)];
    writer.open = vec![Open {
        name: "li".to_owned(),
        item: Some(item(3, 5)),
    }];
    writer.quotes = vec![Some(quote(2)), None, Some(quote(4))];
    writer.span_end = Some(5);
    writer.broken = Some(3);
    writer.shift(3);
    let links: Vec<usize> = writer.links.iter().map(|link| link.from).collect();
    assert_eq!(links, [1, 3, 5]);
    let items: Vec<(usize, usize)> = writer
        .open
        .iter()
        .filter_map(|open| open.item.map(|item| (item.start, item.body)))
        .collect();
    assert_eq!(items, [(3, 6)]);
    let quotes: Vec<usize> = writer
        .quotes
        .iter()
        .flatten()
        .map(|quote| quote.start)
        .collect();
    assert_eq!(quotes, [2, 5]);
    assert_eq!((writer.span_end, writer.broken), (Some(6), Some(3)));
}

/// What a reader of the Markdown finds is the text, a list's marker aside.
#[cfg(feature = "parse")]
#[test]
fn an_escaped_ampersand_reads_back_as_the_text() {
    for &(html, _) in AMPERSANDS {
        let text = plain(html);
        assert_eq!(
            read_text(&md(html)),
            text.trim_start_matches("- "),
            "{html}"
        );
    }
}

#[cfg(feature = "parse")]
#[test]
fn a_reference_is_one_the_parser_decodes_and_no_other() {
    for after in [
        "amp;",
        "AMP;",
        "Amp;",
        "mystery;",
        "amp",
        "amp ;",
        "copy;rest",
        ";",
        "é;",
        // The longest name, and one letter more, which names nothing.
        "CounterClockwiseContourIntegral;",
        "CounterClockwiseContourIntegrals;",
        "#;",
        "#x;",
        "#X;",
        "#0;",
        "#1234567;",
        "#0000065;",
        "#12345678;",
        "#12a;",
        "#x10FFFF;",
        "#X10ffff;",
        "#x123456;",
        "#x1234567;",
        "#x0010FFF;",
        "#xG;",
        "a#b;",
    ] {
        // The parser decodes a reference where the `&` reads otherwise than
        // one behind a backslash, which is the `&` alone.
        let read = markdown::to_html(&format!("&{after}"));
        let decoded = read != markdown::to_html(&format!("\\&{after}"));
        assert_eq!(reference(after), decoded, "{after} reads as {read}");
    }
}

#[test]
fn a_reference_is_looked_for_in_the_bytes_the_longest_takes() {
    // The `;` of the longest name is its last byte, and is found.
    assert_eq!(
        "CounterClockwiseContourIntegral;".find(';'),
        Some(MOST_REFERENCE_BYTES - 1)
    );
    assert!(reference("CounterClockwiseContourIntegral;"));
    // A `;` past them ends no reference, whatever comes before it.
    assert!(!reference(&format!(
        "{};",
        "a".repeat(MOST_REFERENCE_BYTES)
    )));
    // Each `&` is looked past no further, so a long text of them costs
    // what its length does: a million bytes before their one `;`.
    let many = format!("{};", "&a".repeat(500_000));
    assert_eq!(unreferenced(&many), many);
}

/// A link with named references in its target, and one with numbered ones.
const TARGETS: [&str; 2] = [
    r#"<a href="https://e.example/?a=1&amp;b=2&amp;copy;=3&amp;mystery;">x</a>"#,
    r#"<a href="https://e.example/?a=&amp;#38;&amp;#x26;&amp;#X2g;">x</a>"#,
];

#[test]
fn a_link_s_target_escapes_an_ampersand_only_before_a_reference() {
    // A number is a reference in decimal or in hexadecimal digits.
    assert_eq!(
        TARGETS.map(md),
        [
            "[x](https://e.example/?a=1&b=2\\&copy;=3&mystery;)",
            "[x](https://e.example/?a=\\&#38;\\&#x26;&#X2g;)",
        ]
    );
}

#[cfg(feature = "parse")]
#[test]
fn a_link_s_target_reads_back_as_the_html_s() {
    assert_eq!(
        TARGETS.map(|html| super::read::read_back(&md(html)).1),
        [
            ["https://e.example/?a=1&b=2&copy;=3&mystery;"],
            ["https://e.example/?a=&#38;&#x26;&#X2g;"],
        ]
    );
}
