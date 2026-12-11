use lunarlight_testkit::Seeded;
use markdown::mdast::Node;

use super::escape::LONGEST;
use super::*;
use crate::{Options, parse, tree};

fn md(html: &str) -> String {
    markdown(html, Limits::default()).unwrap()
}

fn plain(html: &str) -> String {
    text(html, Limits::default()).unwrap()
}

fn title(html: &str) -> String {
    line(html, Limits::default()).unwrap()
}

/// The raw HTML and the link targets a reader of `markdown` finds in it.
/// GitHub's reader also makes a link of an address in text, which shows
/// where it leads; every other link has to be one the HTML had.
fn read_back(markdown: &str) -> (Vec<String>, Vec<String>) {
    let document = parse(markdown, &Options::new()).unwrap();
    let mut tags = Vec::new();
    let mut links = Vec::new();
    tree::walk(document.tree(), |node, _| match node {
        Node::Html(html) => tags.push(html.value.clone()),
        Node::Link(link) => links.push(link.url.clone()),
        Node::Image(image) => links.push(image.url.clone()),
        Node::Definition(definition) => links.push(definition.url.clone()),
        _ => {}
    });
    (tags, links)
}

fn tags(markdown: &str) -> Vec<String> {
    read_back(markdown).0
}

#[test]
fn paragraphs_headings_and_emphasis_become_markdown() {
    assert_eq!(
        md(
            "<h2>What&rsquo;s new</h2><p>A <strong>bold</strong> and <em>quiet</em>\n   change.</p><p>Second<br>line</p>"
        ),
        "## What’s new\n\nA **bold** and *quiet* change.\n\nSecond  \nline"
    );
    assert_eq!(
        md("<b>b</b><i>i</i><del>d</del><hr><s>s</s><strike>t</strike>"),
        "**b***i*~~d~~\n\n---\n\n~~s~~~~t~~"
    );
    assert_eq!(md("<h7>x</h7>"), "x");
    assert_eq!(md("<H3>Loud</H3>"), "### Loud");
}

#[test]
fn code_and_preformatted_text_keep_what_they_hold() {
    assert_eq!(
        md(
            "<p>Run <code>tool *init*</code>.</p><pre><code>let a = 1;\n  let b = *a;</code></pre>after"
        ),
        "Run `tool *init*`.\n\n```\nlet a = 1;\n  let b = *a;\n```\n\nafter"
    );
    assert_eq!(md("<pre>x\n</pre>"), "```\nx\n```");
    assert_eq!(md("<pre>\nx</pre>"), "```\nx\n```");
    assert_eq!(md("</code></pre>text"), "text");
    assert_eq!(md("<code>a</code>*b*"), "`a`\\*b\\*");
    assert_eq!(md("<code>a<span>b</span>c</code>"), "`abc`");
    assert_eq!(md("<code></code>x"), "x");
}

#[test]
fn backticks_in_code_never_end_it_early() {
    let converted = md("<code>a`&lt;b&gt;`</code>");
    assert_eq!(converted, "`a`\\``<b>`\\`");
    assert_eq!(tags(&converted), Vec::<String>::new());
    let fenced = md("<pre>````\n&lt;b&gt;</pre>");
    assert_eq!(fenced, "`````\n````\n<b>\n`````");
    assert_eq!(tags(&fenced), Vec::<String>::new());
}

#[test]
fn preformatted_text_is_one_block_of_its_text_and_line_breaks() {
    assert_eq!(md("<pre>a<pre>b</pre>c</pre>d"), "```\nabc\n```\n\nd");
    assert_eq!(md("<pre><b>x</b><br>y<img alt=z></pre>"), "```\nx\ny\n```");
    assert_eq!(md("<pre>x"), "```\nx\n```");
    let unended = md("<pre><pre>a<p");
    assert_eq!(unended, "```\na\n```");
    assert_eq!(tags(&unended), Vec::<String>::new());
}

#[test]
fn lists_number_and_nest() {
    assert_eq!(
        md(
            "<ul><li>one</li><li>two<ul><li>inner</li></ul></li></ul><ol start=\"9\"><li>nine</li><li>ten<ol><li>a</li></ol></li></ol><ol><li>first</li></ol>"
        ),
        "- one\n- two\n  - inner\n\n9. nine\n10. ten\n    1. a\n\n1. first"
    );
    assert_eq!(md("<li>stray</li>"), "- stray");
    assert_eq!(md("<ol start=x><li>a"), "1. a");
    assert_eq!(md("<ul><li>- not a list</li></ul>"), "- \\- not a list");
}

/// An empty item's marker alone is a line of `-`, which Markdown reads as
/// the underline of a heading, or a number and a dot, which it reads as
/// text: the item is left out of the Markdown, and its number stays taken.
#[test]
fn an_item_that_holds_nothing_is_left_out_of_markdown() {
    assert_eq!(md("a<ul><li></li><li>b</li></ul>"), "a\n- b");
    assert_eq!(md("a<ul><li> <p></p></li></ul>"), "a");
    assert_eq!(md("<ol><li></li><li>b</li><li></ol>"), "2. b");
    assert_eq!(md("<ul><li>a<li><ul><li></ul><li><li>b</ul>"), "- a\n- b");
    assert_eq!(md("<ul><li><ul><li>x</ul></ul>"), "- - x");
    assert_eq!(plain("a<ul><li></li><li>b</li></ul>"), "a\n-\n- b");
    let fuzzed = "<l<li><li>i><<AA><X><li><li><lii><li>i><<AA><X><li><li><li><";
    let written = md(fuzzed);
    assert_eq!(written, "- i\\>\\<\n- i\\>\\<\n- \\<");
    assert_eq!(read_back(&written), (vec![], vec![]));
    let headed = parse(&md("a<ul><li></li></ul>"), &Options::new()).unwrap();
    assert!(matches!(
        headed.tree().children().and_then(|nodes| nodes.first()),
        Some(Node::Paragraph(_))
    ));
}

#[test]
fn a_quote_prefixes_each_of_its_lines() {
    assert_eq!(
        md("<blockquote><p>said</p><p>twice</p></blockquote>done"),
        "> said\n>\n> twice\n\ndone"
    );
    assert_eq!(md("</blockquote>x"), "x");
    assert_eq!(
        md("<blockquote>a<blockquote>b</blockquote></blockquote>"),
        "> a\n>\n> > b"
    );
}

#[test]
fn a_link_keeps_its_target_only_on_the_web_or_mail() {
    let converted = md(
        "<a href=\"https://example.org/a b)\">site</a> <a href='mailto:x@example.org'>mail</a> <a href=javascript:alert(1)>bad</a> <a>none</a>",
    );
    assert_eq!(
        converted,
        "[site](https://example.org/a%20b%29) [mail](mailto:x@example.org) bad none"
    );
    assert_eq!(
        read_back(&converted).1,
        ["https://example.org/a%20b%29", "mailto:x@example.org"]
    );
    let broken = md("<a href=\"https://example.org/a\nb<i>\">site</a>");
    assert_eq!(broken, "[site](https://example.org/a%0Ab%3Ci%3E)");
    assert_eq!(tags(&broken), Vec::<String>::new());
    assert_eq!(
        md("<a href=https://example.org>bare</a>"),
        "[bare](https://example.org)"
    );
    assert_eq!(
        md("<A HREF=' https://example.org '>case</A>"),
        "[case](https://example.org)"
    );
    assert_eq!(md("x</a>"), "x");
    let referenced = md("<a href=\"https://example.org/?q=1&amp;lt;b=2&amp;c=3\">x</a>");
    assert_eq!(referenced, "[x](https://example.org/?q=1\\&lt;b=2&c=3)");
    assert_eq!(
        read_back(&referenced).1,
        ["https://example.org/?q=1&lt;b=2&c=3"]
    );
}

#[test]
fn a_link_with_no_text_shows_its_target_and_a_link_in_a_link_is_text() {
    assert_eq!(
        md("<a href=\"https://example.org/a_b\"> </a>"),
        "[https://example.org/a\\_b](https://example.org/a_b)"
    );
    assert_eq!(
        md("<a href=\"https://a.example\">a <a href=\"https://b.example\">b</a></a>"),
        "[a](https://a.example) [b](https://b.example)"
    );
    assert_eq!(
        md("<a href=\"https://a.example\"><p>one</p><p>two</p></a>"),
        "[one two](https://a.example)"
    );
    assert_eq!(
        md("<a href=\"https://a.example\">unended"),
        "[unended](https://a.example)"
    );
    assert_eq!(
        md(
            "<blockquote>q <a href=\"https://a.example\">a<br><h2>b</h2><ul><li>c</li></ul><pre>&lt;https://x.example&gt;</pre><blockquote>d</blockquote><hr>e</a></blockquote>"
        ),
        "> q [a b c \\<https://x.example\\> d e](https://a.example)"
    );
}

#[test]
fn scripts_styles_comments_and_unknown_elements_leave_nothing_but_their_text() {
    assert_eq!(
        md(
            "<!DOCTYPE html><?xml x?><!-- hidden --><script>alert('<b>')</script><STYLE>p{}</STYLE><span class=x>kept</span><svg><text>drawn</text></svg>"
        ),
        "kept"
    );
    assert_eq!(md("<script>never closed"), "");
    assert_eq!(md("<!-- never closed"), "");
    assert_eq!(md("<!never closed"), "");
    assert_eq!(md("<img src=x alt=\"a picture\"> <img src=y>"), "a picture");
    assert_eq!(md("<table><tr><td>a</td><td>b</td></tr></table>"), "a b");
    assert_eq!(md("<head><title>t</title></head><p>body</p>"), "body");
}

#[test]
fn text_that_would_read_as_markup_is_escaped() {
    assert_eq!(
        md("1 < 2 > 0 *not* _em_ [x] #h ~s~ a|b \\ `c` &amp;copy;"),
        "1 \\< 2 \\> 0 \\*not\\* \\_em\\_ \\[x\\] \\#h \\~s\\~ a\\|b \\\\ \\`c\\` \\&copy;"
    );
    assert_eq!(
        md(
            "<p>- not a list</p><p>+ nor this</p><p>1. nor this</p><p>12) nor this</p><p>= nor this</p>"
        ),
        "\\- not a list\n\n\\+ nor this\n\n1\\. nor this\n\n12\\) nor this\n\n\\= nor this"
    );
    assert_eq!(md("<p>a - b 1. c</p>"), "a - b 1. c");
    assert_eq!(
        md("<p>1234567890. ten digits</p>"),
        "1234567890. ten digits"
    );
    assert_eq!(md("a &lt;b&gt; &amp; c"), "a \\<b\\> & c");
    assert_eq!(md("1 &lt; 2 &amp; *star*"), "1 \\< 2 & \\*star\\*");
    assert_eq!(md("<p>  </p> <p> spaced </p>"), "spaced");
    assert_eq!(md("a<b> </b>c"), "a** **c");
    assert_eq!(md("a <br>b"), "a  \nb");
    assert_eq!(md("a<br> b"), "a  \nb");
    assert_eq!(md("a<br>- b"), "a  \n\\- b");
    assert_eq!(md("a<br> <b>x</b>"), "a  \n**x**");
    assert_eq!(md("a<div>b"), "a\n\nb");
    assert_eq!(md("a&nbsp;&nbsp;b"), "a\u{a0}\u{a0}b");
}

#[test]
fn a_tag_the_text_ends_in_is_dropped_as_a_browser_drops_it() {
    assert_eq!(md("a < b"), "a \\< b");
    assert_eq!(md("<p class=\"x"), "");
    assert_eq!(md("<b>bold <i>it"), "**bold *it***");
    assert_eq!(md("<1>"), "\\<1\\>");
    assert_eq!(md("<p =x>y"), "y");
    assert_eq!(md("<input disabled value=\"v\"/>z"), "z");
    assert_eq!(md("<img title=\"t\"alt=\"pic\">"), "pic");
    assert_eq!(md("<img alt=\"\" title>"), "");
    let unended = md("\u{e}<script");
    assert_eq!(unended, "\u{e}");
    assert_eq!(tags(&unended), Vec::<String>::new());
}

#[test]
fn a_dropped_element_closes_whatever_case_it_is_written_in() {
    assert_eq!(md("<p>a</p><SVG><text>b</text></sVg >c"), "a\n\nc");
    // A paragraph ends a drawing, as a browser ends it, so it is shown.
    assert_eq!(md("<p>a</p><SVG><p>b</p></sVg >c"), "a\n\nb\n\nc");
    assert_eq!(md("<p>a</p><script>never closed"), "a");
    assert_eq!(md("<script>a</b><b></script>after"), "after");
    assert_eq!(md("<template><p>x</p></template>y"), "y");
}

#[test]
fn plain_text_keeps_blocks_lists_quotes_and_link_targets() {
    assert_eq!(
        plain(
            "<h2>Title</h2><p>A <b>bold</b> <a href=\"https://example.org/r\">release</a> and <a href=\"https://example.org/s\">https://example.org/s</a>.</p><ul><li>one</li><li>*two*</li></ul><blockquote>said</blockquote><pre>  code\n  more</pre><p>a<br>b <code>c*d</code> <a href=\"https://example.org/e\"></a></p><hr>"
        ),
        "Title\n\nA bold release (https://example.org/r) and https://example.org/s.\n\n- one\n- *two*\n\n> said\n\n  code\n  more\n\na\nb c*d https://example.org/e\n\n---"
    );
}

#[test]
fn one_line_drops_tags_targets_and_collapses_whitespace() {
    assert_eq!(
        title(
            "<b>Hello</b>,\n <i>world</i>&nbsp;&amp; <br>all<p>x</p><a href=\"https://example.org\">link</a>"
        ),
        "Hello, world & all x link"
    );
    assert_eq!(title("<pre>a\n  b</pre>"), "a b");
}

#[test]
fn html_past_the_limits_is_refused() {
    let error = markdown("abcd", Limits::default().bytes(3).depth(128)).unwrap_err();
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooLarge { limit: 3 }, 3)
    );
    let error = text("<div><div><div>x", Limits::default().bytes(1024).depth(2)).unwrap_err();
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooDeep { limit: 2 }, 10)
    );
    assert_eq!(
        markdown("abc", Limits::default().bytes(3).depth(128)).unwrap(),
        "abc"
    );
}

#[test]
fn markup_free_text_keeps_its_words() {
    let mut seed = Seeded::new(0xC0FF_EE00_D15E_A5E5);
    for _ in 0..200 {
        let words: Vec<String> = (0..=(seed.number() % 8))
            .map(|_| {
                let length = usize::try_from(seed.number() % 8 + 1).unwrap();
                "a1b2c3d4".get(..length).unwrap().to_owned()
            })
            .collect();
        let text = words.join(" ");
        assert_eq!(md(&text), text);
        assert_eq!(md(&format!("<p>{text}</p>")), text);
        assert_eq!(plain(&format!("<p>{text}</p>")), text);
    }
}

/// Pieces of HTML that try to leave a tag or a link in the Markdown.
const PIECES: &[&str] = &[
    "<pre>",
    "</pre>",
    "<code>",
    "</code>",
    "`",
    "```",
    "&lt;b&gt;",
    "&#96;",
    "<b>",
    "</b>",
    "\n",
    "<p>",
    "<br>",
    "<li>",
    "<ul>",
    "</ul>",
    "<ol>",
    "<blockquote>",
    "</blockquote>",
    "<a href=\"https://e.org/\n<i>\">",
    "<a href=\"javascript:x\">",
    "</a>",
    "<h2>",
    "<script",
    "<",
    "x",
    " ",
    "-",
    "1.",
    "[",
    "](https://evil.example)",
    "&amp;",
    "&lt;!--",
    "<img alt=\"[x](https://evil.example)\">",
    "&lt;https://evil.example&gt;",
    "![",
    "<div>",
    "    ",
    "=",
    "#",
    "<a href=\"https://e.org/\">",
];

#[test]
fn no_tag_and_no_link_but_the_html_s_own_survives() {
    let mut seed = Seeded::new(0x0005_EED0_FA11);
    for _ in 0..3_000 {
        let count = usize::try_from(seed.number() % 16).unwrap();
        let html: String = (0..count)
            .map(|_| PIECES[usize::try_from(seed.number()).unwrap() % PIECES.len()])
            .collect();
        let converted = md(&html);
        let (tags, links) = read_back(&converted);
        assert_eq!(tags, Vec::<String>::new(), "{html:?} {converted:?}");
        for link in links {
            let own = ["https://e.org/", "https://e.org/%0A%3Ci%3E"];
            assert!(
                own.contains(&link.as_str()),
                "{link:?} in {converted:?} from {html:?}"
            );
        }
        let _ = plain(&html);
        let _ = title(&html);
    }
}

#[test]
fn no_script_survives() {
    for inner in ["", "a b", "</p><p>c", "<b>x</b>"] {
        let html = format!("<p>a</p><script>{inner}</script><p>b</p>");
        assert_eq!(md(&html), "a\n\nb", "{inner}");
    }
}

#[test]
fn crafted_html_is_read_in_time_linear_in_its_length() {
    let kib = 1 << 17;
    let limits = Limits::default().bytes(1 << 20).depth(128);
    for crafted in [
        "<svg></svg>".repeat(kib / 11),
        "<SVG>x</Svg >".repeat(kib / 13),
        "<a href=\"x\" ".repeat(kib / 12),
        "<".repeat(kib),
        "<b".repeat(kib / 2),
        "<blockquote>a</blockquote>".repeat(kib / 26),
    ] {
        assert!(markdown(&crafted, limits).is_ok());
    }
}

/// Preformatted text whose lines, in a fenced block, would be an underline
/// that underlines nothing is written as code spans, a line apiece, and
/// reads back. Its empty lines are breaks, and the ones it ends with are
/// left out. Text whose lines would not be one stays a block.
#[test]
fn preformatted_text_a_block_would_keep_from_reading_back_is_code_spans() {
    let spanned = md("<pre>-\n---\na\n--\n\n`%\n\n</pre>");
    assert_eq!(spanned, "`-`\\\n`---`\\\n`a`\\\n`--`\\\n\\\n\\``%`");
    let quoted = md("<blockquote><pre>[a]: b</pre><hr><p>x</p><hr></blockquote>");
    assert_eq!(quoted, "> `[a]: b`\n>\n> ---\n>\n> x\n>\n> ---");
    for written in [&spanned, &quoted] {
        assert!(parse(written, &Options::new()).is_ok(), "{written}");
    }
    assert_eq!(md("<pre>x\n---\na\n--</pre>"), "```\nx\n---\na\n--\n```");
}

/// Whether a reader of `markdown` finds a heading in it.
fn headed(markdown: &str) -> bool {
    let document = parse(markdown, &Options::new()).unwrap();
    let mut found = false;
    tree::walk(document.tree(), |node, _| {
        found |= matches!(node, Node::Heading(_));
    });
    found
}

/// A block an item starts with is written beside the item's marker, which
/// alone on its line would underline the line above it, or carry on its
/// paragraph. What the block spans of more lines is indented into the item.
#[test]
fn a_block_an_item_starts_with_is_written_beside_its_marker() {
    for (html, written) in [
        ("a<ul><li><ul><li>x</ul></ul>", "a\n- - x"),
        ("a<ol><li><ol><li>x</ol></ol>", "a\n1. 1. x"),
        (
            "a<ul><li><ul><li>x<li>y</ul>z</ul>",
            "a\n- - x\n  - y\n\n  z",
        ),
        ("<ol><li><ul><li>x<li>y</ul></ol>", "1. - x\n   - y"),
        ("a<ul><li><hr></ul>", "a\n- ***"),
        ("a<ul><li><ul><li><hr></ul></ul>", "a\n- - ***"),
        ("<blockquote>a<li><ul><li><hr>", "> a\n> - - ***"),
        (
            "a<ul><li><blockquote><p>q</p><p>r</p></blockquote></ul>",
            "a\n- > q\n  >\n  > r",
        ),
        (
            "<ul><li><blockquote><ul><li>x<li>y</ul></blockquote></ul>",
            "- > - x\n  > - y",
        ),
        (
            "a<ul><li><pre>x\n\ny</pre>b</ul>",
            "a\n- ```\n  x\n\n  y\n  ```\n\n  b",
        ),
        ("a<ul><li><p>x</p></ul>", "a\n- x"),
        ("a<ul><li><br>x</ul>", "a\n- x"),
        ("a<ul><li><h2>h</h2></ul>", "a\n- ## h"),
    ] {
        let markdown = md(html);
        assert_eq!(markdown, written, "{html}");
        assert!(parse(&markdown, &Options::new()).is_ok(), "{markdown}");
    }
    let fenced = md("a<ul><li><pre>-\n---</pre></ul>");
    assert_eq!(fenced, "a\n- ```\n  -\n  ---\n  ```");
    assert!(!headed(&fenced));
    let spanned = md("<ul><li><pre>-\n---\na\n--\n\n`%</pre></ul>");
    assert_eq!(
        spanned,
        "- `-`\\\n  `---`\\\n  `a`\\\n  `--`\\\n  \\\n  \\``%`"
    );
    assert!(parse(&spanned, &Options::new()).is_ok(), "{spanned}");
    assert_eq!(plain("<ul><li><ul><li>x</ul></ul>"), "-\n  - x");
}

/// Only a list numbered from 1 may end a paragraph: any other starts after
/// a blank line, where it would start on the line after text, or it would
/// read as more of the text. A number past nine digits is no number to
/// Markdown, and is written as the largest it reads.
#[test]
fn a_list_numbered_from_other_than_1_starts_after_a_blank_line() {
    for (html, written) in [
        ("a<ol start=\"3\"><li>x</ol>", "a\n\n3. x"),
        ("a<ol start=\"0\"><li>x</ol>", "a\n\n0. x"),
        ("a<ol><li></li><li>x<li>y</ol>", "a\n\n2. x\n3. y"),
        (
            "<ul><li>a<ol start=3><li>x<li>y</ol></ul>",
            "- a\n\n  3. x\n  4. y",
        ),
        ("<ul><li><ol start=3><li>x</ol></ul>", "- 3. x"),
        ("<ol start=3><li>x</ol>", "3. x"),
        ("<p>a</p><ol start=3><li>x</ol>", "a\n\n3. x"),
        (
            "<ol start=1234567890><li>x<li>y</ol>",
            "999999999. x\n999999999. y",
        ),
    ] {
        let markdown = md(html);
        assert_eq!(markdown, written, "{html}");
        assert!(!markdown.contains("\n\n\n"), "{markdown}");
    }
}

/// Text that looks like a marker but is none, as ten digits and a dot, is
/// text: the block after it is on a line of its own.
#[test]
fn text_that_looks_like_a_marker_is_no_marker() {
    for (html, written) in [
        (
            "<ul><li>1234567890. <ul><li>x</ul></ul>",
            "- 1234567890.\n  - x",
        ),
        (
            "<ol><li>99999999999. <ol><li>x</ol></ol>",
            "1. 99999999999.\n   1. x",
        ),
        ("1234567890. <hr>", "1234567890.\n\n---"),
        ("<p>1234567890. <h2>h</h2>", "1234567890.\n\n## h"),
        (
            "1234567890. <blockquote>q</blockquote>",
            "1234567890.\n\n> q",
        ),
    ] {
        assert_eq!(md(html), written, "{html}");
    }
}

/// Every block an item holds after its first is indented into the item,
/// after a blank line. Text in a list outside its items is a block of its
/// own, in the item before it, or before the list where no item is, and an
/// item outside its list's items is a list of its own.
#[test]
fn every_block_an_item_holds_stays_in_it() {
    for (html, written) in [
        (
            "<ul><li><p>a</p><p>b</p></li><li>c</ul>",
            "- a\n\n  b\n\n- c",
        ),
        (
            "<ol><li>a<h2>h</h2></li><li>c</ol>",
            "1. a\n\n   ## h\n\n2. c",
        ),
        ("<ul><li><h1>t</h1>more</ul>", "- # t\n\n  more"),
        ("<ul><li>a<hr>b</ul>", "- a\n\n  ---\n\n  b"),
        (
            "<ul><li>a<pre>x\ny</pre></ul>",
            "- a\n\n  ```\n  x\n  y\n  ```",
        ),
        (
            "<ul><li>a<blockquote>q<p>r</blockquote></ul>",
            "- a\n\n  > q\n  >\n  > r",
        ),
        (
            "<ul><li>a<b>b</b><p><i>c</i> <a href=\"https://e.org\">d</a>",
            "- a**b**\n\n  *c* [d](https://e.org)",
        ),
        ("<ul><li>a</li>b<li>c</li>d</ul>", "- a\n\n  b\n- c\n\n  d"),
        ("<ul><li>a<ul><li></ul>b</ul>", "- a\n\n  b"),
        ("a<ul>b<li>c</ul>", "a\n\nb\n- c"),
        (
            "<ol><li>a<blockquote><li>b</blockquote></ol>",
            "1. a\n\n   > - b",
        ),
        ("<ol><h2>t<li>a</h2><li>b</ol>", "## t\n1. a\n\n2. b"),
        (
            "<ul><li><blockquote><ul><li>x<pre>a\nb</pre></ul></blockquote></ul>",
            "- > - x\n  >\n  >   ```\n  >   a\n  >   b\n  >   ```",
        ),
    ] {
        let markdown = md(html);
        assert_eq!(markdown, written, "{html}");
        assert_eq!(
            normal(found(&markdown)),
            normal(shown(&dom(html))),
            "{html}"
        );
    }
}

/// A break ends a line of its paragraph, and a second one a line of a
/// backslash alone, which keeps the paragraph going where a blank line
/// would end it; it is written only once text follows, as a backslash
/// that ends a paragraph is itself. A break at the start of a block shows
/// nothing, and one in a heading is a space, as a heading is one line.
#[test]
fn a_break_keeps_its_paragraph_and_its_heading() {
    for (html, written) in [
        ("a<br><br>b<br><br>", "a  \n\\\nb"),
        ("a<br><br><br><b>b</b>", "a  \n\\\n\\\n**b**"),
        ("<ul><li>a<br><br>b</ul>", "- a  \n  \\\n  b"),
        ("<blockquote>a<br><br>b</blockquote>", "> a  \n> \\\n> b"),
        ("a<br><br><p>b", "a  \n\nb"),
        ("a<p><br>b", "a\n\nb"),
        ("<ul><li>a</li><br>b</ul>", "- a\n\n  b"),
        ("a<ul><br>b<li>c</ul>", "a\n\nb\n- c"),
        ("<h2>a<br>b</h2>", "## a b"),
        ("<h2>a<p>b<br>c", "## a\n\nb  \nc"),
    ] {
        let markdown = md(html);
        assert_eq!(markdown, written, "{html}");
        assert_eq!(
            normal(found(&markdown)),
            normal(shown(&dom(html))),
            "{html}"
        );
    }
    assert_eq!(plain("a<br><br>b"), "a\n\nb");
}

/// A block as Markdown and HTML both have it: what the structural check
/// compares, without the text.
#[derive(Debug, Clone, PartialEq)]
enum Block {
    List {
        ordered: bool,
        items: Vec<Vec<Block>>,
    },
    Quote(Vec<Block>),
    Rule,
    Code,
    Heading,
    Paragraph,
    Other(String),
}

/// An HTML element, as the reader closes it, or text, which shows
/// something where it holds more than white space.
enum Dom {
    Element(String, Vec<Dom>),
    Text(bool),
}

/// `html` as the reader reads it, with the ends it implies.
fn dom(html: &str) -> Vec<Dom> {
    let mut reader = Reader::new(html, lunarlight_xml::Options::new(128).html());
    let mut stack = vec![(String::new(), Vec::new())];
    let close = |stack: &mut Vec<(String, Vec<Dom>)>| {
        let (name, children) = stack.pop().unwrap();
        stack
            .last_mut()
            .unwrap()
            .1
            .push(Dom::Element(name, children));
    };
    loop {
        match reader.read() {
            Ok(Event::Start(element)) => {
                stack.push((element.name().to_ascii_lowercase(), Vec::new()));
            }
            Ok(Event::End(_)) => close(&mut stack),
            Ok(Event::Text(text)) => {
                let shows = !text.as_str().trim_ascii().is_empty();
                stack.last_mut().unwrap().1.push(Dom::Text(shows));
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    while stack.len() > 1 {
        close(&mut stack);
    }
    stack.pop().unwrap().1
}

/// The blocks the HTML `nodes` show, as Markdown can hold them. Text and
/// what is inline with it is a paragraph; preformatted text is one block,
/// whatever it holds. A heading's line is its text up to the first block
/// in it, and what follows that block is blocks of its own, as Markdown's
/// heading is one line. What a list holds outside its items is in the item
/// before it that holds something, as an item that holds nothing is left
/// out, or before the list where no such item is. A list item outside its
/// list's items is in a list of its own, of the kind of the list around
/// it, or of bullets where another item or a quote is between them.
fn shown(nodes: &[Dom]) -> Vec<Block> {
    let mut blocks = Vec::new();
    shown_into(nodes, &mut blocks, &mut false, None);
    blocks
}

fn shown_into(nodes: &[Dom], blocks: &mut Vec<Block>, paragraph: &mut bool, kind: Option<bool>) {
    for node in nodes {
        let Dom::Element(name, children) = node else {
            if matches!(node, Dom::Text(true)) && !*paragraph {
                blocks.push(Block::Paragraph);
                *paragraph = true;
            }
            continue;
        };
        match name.as_str() {
            "br" | "b" | "i" | "code" | "span" | "a" => {
                shown_into(children, blocks, paragraph, kind);
                continue;
            }
            "hr" => blocks.push(Block::Rule),
            "pre" => blocks.push(Block::Code),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                blocks.push(Block::Heading);
                shown_into(children, blocks, &mut true, kind);
            }
            "blockquote" => blocks.push(Block::Quote(shown(children))),
            "li" => blocks.push(Block::List {
                ordered: kind.unwrap_or(false),
                items: vec![shown(children)],
            }),
            "ul" | "ol" => {
                let ordered = name == "ol";
                let mut items: Vec<Vec<Block>> = Vec::new();
                let mut open = false;
                for child in children {
                    if let Dom::Element(name, inner) = child
                        && name == "li"
                    {
                        items.push(shown(inner));
                        open = false;
                        continue;
                    }
                    let into = match items
                        .iter_mut()
                        .rfind(|item| !normal((*item).clone()).is_empty())
                    {
                        Some(item) => item,
                        None => &mut *blocks,
                    };
                    shown_into(std::slice::from_ref(child), into, &mut open, Some(ordered));
                }
                blocks.push(Block::List { ordered, items });
            }
            _ => shown_into(children, blocks, &mut false, kind),
        }
        *paragraph = false;
    }
}

/// The blocks a reader of `markdown` finds in it.
fn found(markdown: &str) -> Vec<Block> {
    fn blocks(nodes: &[Node]) -> Vec<Block> {
        nodes
            .iter()
            .map(|node| match node {
                Node::List(list) => Block::List {
                    ordered: list.ordered,
                    items: list
                        .children
                        .iter()
                        .map(|item| blocks(item.children().map_or(&[][..], Vec::as_slice)))
                        .collect(),
                },
                Node::Blockquote(quote) => Block::Quote(blocks(&quote.children)),
                Node::ThematicBreak(_) => Block::Rule,
                Node::Code(_) => Block::Code,
                Node::Heading(_) => Block::Heading,
                Node::Paragraph(_) => Block::Paragraph,
                other => Block::Other(format!("{other:?}")),
            })
            .collect()
    }
    let document = parse(markdown, &Options::new()).unwrap();
    blocks(document.tree().children().map_or(&[][..], Vec::as_slice))
}

/// `blocks` with what Markdown cannot hold apart taken as one: an item, a
/// list or a quote that holds nothing is left out, as the Markdown leaves
/// it out, and two lists of one kind side by side are one list, as
/// Markdown reads them.
fn normal(blocks: Vec<Block>) -> Vec<Block> {
    let mut kept: Vec<Block> = Vec::new();
    for block in blocks {
        let block = match block {
            Block::List { ordered, items } => {
                let items: Vec<Vec<Block>> = items
                    .into_iter()
                    .map(normal)
                    .filter(|item| !item.is_empty())
                    .collect();
                if items.is_empty() {
                    continue;
                }
                Block::List { ordered, items }
            }
            Block::Quote(inner) => {
                let inner = normal(inner);
                if inner.is_empty() {
                    continue;
                }
                Block::Quote(inner)
            }
            other => other,
        };
        match (kept.last_mut(), block) {
            (
                Some(Block::List { ordered, items }),
                Block::List {
                    ordered: next,
                    items: more,
                },
            ) if *ordered == next => items.extend(more),
            (_, block) => kept.push(block),
        }
    }
    kept
}

/// Every HTML of up to five of these pieces is read into Markdown that
/// reads back into the blocks the HTML shows: its lists, their items and
/// how they nest, its quotes, rules, headings, preformatted text and
/// paragraphs. An end tag with nothing of its name open before it is left
/// out by the reader, so the HTML it is in is read as a shorter one
/// already tried, and is skipped.
#[test]
fn markdown_reads_back_into_the_blocks_the_html_shows() {
    const PIECES: [&str; 16] = [
        "a",
        "1234567890. ",
        "<ul>",
        "</ul>",
        "<ol>",
        "</ol>",
        "<li>",
        "</li>",
        "<blockquote>",
        "</blockquote>",
        "<hr>",
        "<pre>",
        "<p>",
        "<br>",
        "<h2>",
        "</h2>",
    ];
    let mut read = std::collections::HashMap::new();
    let mut wrong = Vec::new();
    let mut picks = vec![0_usize; 0];
    loop {
        let pieces: Vec<&str> = picks.iter().map(|&pick| PIECES[pick]).collect();
        let stray = pieces.iter().enumerate().any(|(at, piece)| {
            piece
                .strip_prefix("</")
                .is_some_and(|name| !pieces[..at].contains(&format!("<{name}").as_str()))
        });
        if !stray {
            let html = pieces.concat();
            let markdown = md(&html);
            let back = read
                .entry(markdown.clone())
                .or_insert_with(|| normal(found(&markdown)));
            let shows = normal(shown(&dom(&html)));
            if *back != shows {
                wrong.push(format!(
                    "{html:?} -> {markdown:?}\n  shows {shows:?}\n  reads {back:?}"
                ));
            }
        }
        // The next pick of pieces, counting in base sixteen, one longer
        // once every pick of this length is done.
        match picks.iter().rposition(|&pick| pick + 1 < PIECES.len()) {
            Some(at) => {
                picks[at] += 1;
                picks[at + 1..].fill(0);
            }
            None if picks.len() < 5 => picks = vec![0; picks.len() + 1],
            None => break,
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong of {}:\n{}",
        wrong.len(),
        read.len(),
        wrong.join("\n")
    );
}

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
