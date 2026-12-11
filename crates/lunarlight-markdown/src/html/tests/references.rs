//! How an `&` is escaped: only before a reference `CommonMark` decodes,
//! looked for no further than the longest reference takes.

use super::super::escape::LONGEST;
use super::*;

/// The text a `CommonMark` reader finds in `markdown`, every piece of it in
/// order.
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

#[test]
fn an_ampersand_is_escaped_only_where_commonmark_reads_a_reference() {
    for (html, written) in [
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
    ] {
        let markdown = md(html);
        assert_eq!(markdown, written, "{html}");
        // What a reader of the Markdown finds is the text, a list's marker
        // aside.
        let text = plain(html);
        assert_eq!(
            read_text(&markdown),
            text.trim_start_matches("- "),
            "{html}"
        );
    }
    // Code reads no reference, and nothing in it is escaped.
    assert_eq!(md("<code>&amp;copy;</code>"), "`&copy;`");
    // In a quote, the place it starts at stays where it is.
    assert_eq!(
        md("<blockquote>&amp;<span></span>lt;</blockquote>"),
        "> \\&lt;"
    );
    // An `&` is held only while a reference could still end, so letters
    // written after it in many pieces are each looked at a bounded number
    // of times.
    let pieces = "a<a></a>".repeat(30_000);
    assert_eq!(
        md(&format!("<p>&amp;{pieces};</p>")),
        format!("&{};", "a".repeat(30_000))
    );
    let longest = "a".repeat(LONGEST);
    assert!(unfinished(&longest[1..]));
    assert!(!unfinished(&longest));
}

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
        Some(LONGEST - 1)
    );
    assert!(reference("CounterClockwiseContourIntegral;"));
    // A `;` past them ends no reference, whatever comes before it.
    assert!(!reference(&format!("{};", "a".repeat(LONGEST))));
    // Each `&` is looked past no further, so a long text of them costs
    // what its length does: a million bytes before their one `;`.
    let many = format!("{};", "&a".repeat(500_000));
    assert_eq!(unreferenced(&many), many);
}

#[test]
fn a_link_s_target_escapes_an_ampersand_only_before_a_reference() {
    let markdown = md(r#"<a href="https://e.example/?a=1&amp;b=2&amp;copy;=3&amp;mystery;">x</a>"#);
    assert_eq!(
        markdown,
        "[x](https://e.example/?a=1&b=2\\&copy;=3&mystery;)"
    );
    let (_, links) = read_back(&markdown);
    assert_eq!(links, ["https://e.example/?a=1&b=2&copy;=3&mystery;"]);
    // A number is a reference in decimal or in hexadecimal digits.
    let numbered = md(r#"<a href="https://e.example/?a=&amp;#38;&amp;#x26;&amp;#X2g;">x</a>"#);
    assert_eq!(numbered, "[x](https://e.example/?a=\\&#38;\\&#x26;&#X2g;)");
    let (_, links) = read_back(&numbered);
    assert_eq!(links, ["https://e.example/?a=&#38;&#x26;&#X2g;"]);
}
