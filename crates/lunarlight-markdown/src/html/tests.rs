use lunarlight_testkit::Seeded;

use super::*;

fn md(html: &str) -> String {
    markdown(html, Limits::default()).unwrap()
}

fn plain(html: &str) -> String {
    text(html, Limits::default()).unwrap()
}

fn title(html: &str) -> String {
    line(html, Limits::default()).unwrap()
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
    assert_eq!(md("<code>a`&lt;b&gt;`</code>"), "`a`\\``<b>`\\`");
    assert_eq!(md("<pre>````\n&lt;b&gt;</pre>"), "`````\n````\n<b>\n`````");
}

#[test]
fn preformatted_text_is_one_block_of_its_text_and_line_breaks() {
    assert_eq!(md("<pre>a<pre>b</pre>c</pre>d"), "```\nabc\n```\n\nd");
    assert_eq!(md("<pre><b>x</b><br>y<img alt=z></pre>"), "```\nx\ny\n```");
    assert_eq!(md("<pre>x"), "```\nx\n```");
    assert_eq!(md("<pre><pre>a<p"), "```\na\n```");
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

/// HTML a fuzzer found, of items that hold nothing but what reads as tags.
const FUZZED: &str = "<l<li><li>i><<AA><X><li><li><lii><li>i><<AA><X><li><li><li><";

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
    assert_eq!(md(FUZZED), "- i\\>\\<\n- i\\>\\<\n- \\<");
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

/// Links to the web, to mail, to a script and to nothing.
const LINKS: &str = "<a href=\"https://example.org/a b)\">site</a> <a href='mailto:x@example.org'>mail</a> <a href=javascript:alert(1)>bad</a> <a>none</a>";

#[test]
fn a_link_keeps_its_target_only_on_the_web_or_mail() {
    assert_eq!(
        md(LINKS),
        "[site](https://example.org/a%20b%29) [mail](mailto:x@example.org) bad none"
    );
    assert_eq!(
        md("<a href=\"https://example.org/a\nb<i>\">site</a>"),
        "[site](https://example.org/a%0Ab%3Ci%3E)"
    );
    assert_eq!(
        md("<a href=https://example.org>bare</a>"),
        "[bare](https://example.org)"
    );
    assert_eq!(
        md("<A HREF=' https://example.org '>case</A>"),
        "[case](https://example.org)"
    );
    assert_eq!(md("x</a>"), "x");
    assert_eq!(
        md("<a href=\"https://example.org/?q=1&amp;lt;b=2&amp;c=3\">x</a>"),
        "[x](https://example.org/?q=1\\&lt;b=2&c=3)"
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
    // What a dropped element holds after an element of its own is dropped.
    assert_eq!(md("<svg><g>a</g>hidden</svg>shown"), "shown");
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
    // A space after an element is no line's start.
    assert_eq!(md("<p>a <i>b</i> - c</p>"), "a *b* - c");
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
    assert_eq!(md("\u{e}<script"), "\u{e}");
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
    "&#13;",
    "<noembed>",
    "\u{0}",
];

/// HTML of up to fifteen of the [`PIECES`], three thousand of them, the
/// same on every run.
fn mixes() -> impl Iterator<Item = String> {
    let mut seed = Seeded::new(0x0005_EED0_FA11);
    (0..3_000).map(move |_| {
        let count = seed.below(16);
        (0..count)
            .map(|_| PIECES[seed.below(PIECES.len())])
            .collect()
    })
}

#[test]
fn every_mix_of_the_pieces_is_read() {
    for html in mixes() {
        let _ = md(&html);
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
/// that underlines nothing, alone and in a quote and in an item: the
/// Markdown it is written as reads back.
const SPANNED: [&str; 3] = [
    "<pre>-\n---\na\n--\n\n`%\n\n</pre>",
    "<blockquote><pre>[a]: b</pre><hr><p>x</p><hr></blockquote>",
    "<ul><li><pre>-\n---\na\n--\n\n`%</pre></ul>",
];

/// Preformatted text whose lines, in a fenced block, would be an underline
/// that underlines nothing is written as code spans, a line apiece, and
/// reads back. Its empty lines are breaks, and the ones it ends with are
/// left out. Text whose lines would not be one stays a block.
#[test]
fn preformatted_text_a_block_would_keep_from_reading_back_is_code_spans() {
    assert_eq!(
        SPANNED.map(md),
        [
            "`-`\\\n`---`\\\n`a`\\\n`--`\\\n\\\n\\``%`",
            "> `[a]: b`\n>\n> ---\n>\n> x\n>\n> ---",
            "- `-`\\\n  `---`\\\n  `a`\\\n  `--`\\\n  \\\n  \\``%`",
        ]
    );
    assert_eq!(md("<pre>x\n---\na\n--</pre>"), "```\nx\n---\na\n--\n```");
}

/// HTML whose items each start with a block, and the Markdown it is
/// written as.
const ITEM_STARTS: &[(&str, &str)] = &[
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
];

/// Preformatted text an item starts with whose lines, out of a fenced
/// block, would underline the line above it.
const FENCED_ITEM: &str = "a<ul><li><pre>-\n---</pre></ul>";

/// A block an item starts with is written beside the item's marker, which
/// alone on its line would underline the line above it, or carry on its
/// paragraph. What the block spans of more lines is indented into the item.
#[test]
fn a_block_an_item_starts_with_is_written_beside_its_marker() {
    for &(html, written) in ITEM_STARTS {
        assert_eq!(md(html), written, "{html}");
    }
    assert_eq!(md(FENCED_ITEM), "a\n- ```\n  -\n  ---\n  ```");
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

/// HTML whose items hold more than one block, or whose lists hold more
/// than their items, and the Markdown it is written as.
const HELD: &[(&str, &str)] = &[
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
];

/// Every block an item holds after its first is indented into the item,
/// after a blank line. Text in a list outside its items is a block of its
/// own, in the item before it, or before the list where no item is, and an
/// item outside its list's items is a list of its own.
#[test]
fn every_block_an_item_holds_stays_in_it() {
    for &(html, written) in HELD {
        assert_eq!(md(html), written, "{html}");
    }
}

/// HTML with breaks, and the Markdown it is written as.
const BREAKS: &[(&str, &str)] = &[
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
];

/// A break ends a line of its paragraph, and a second one a line of a
/// backslash alone, which keeps the paragraph going where a blank line
/// would end it; it is written only once text follows, as a backslash
/// that ends a paragraph is itself. A break at the start of a block shows
/// nothing, and one in a heading is a space, as a heading is one line.
#[test]
fn a_break_keeps_its_paragraph_and_its_heading() {
    for &(html, written) in BREAKS {
        assert_eq!(md(html), written, "{html}");
    }
    assert_eq!(plain("a<br><br>b"), "a\n\nb");
}

/// HTML that holds a carriage return a reference gives, and the Markdown
/// it is written as. The first is what fuzzing found: a return read as a
/// line's end would make two underlines of its line, the code spans those
/// are written as would open a quote at the `>` after it and leave a
/// span's backtick unmatched, and the tag after it would read as HTML. The
/// rest keep a fence from ending early, a span to its line and a block to
/// its item.
const RETURNS: &[(&str, &str)] = &[
    (
        "<pre>=\n=&#xd><noembed>\n=\r<H>",
        "```\n=\n= >\n=\n<H>\n```",
    ),
    (
        "<pre>-\n---\na&#13;>b\n--</pre>",
        "`-`\\\n`---`\\\n`a >b`\\\n`--`",
    ),
    ("<pre>a&#x0D;```\n&lt;b&gt;</pre>", "````\na ```\n<b>\n````"),
    (
        "<ul><li><pre>a&#13;b\nc</pre></ul>",
        "- ```\n  a b\n  c\n  ```",
    ),
    ("<code>a&#xD;&lt;b&gt;</code>", "`a <b>`"),
    ("<p>a&#13;&gt; b&#13;=</p>", "a \\> b ="),
];

/// A carriage return a reference gives is a space, as a browser shows it,
/// in preformatted text, code and plain text alike: Markdown reads one as
/// a line's end wherever it is. A NUL is left out, as a browser leaves it
/// out, and a reference to one is the replacement character.
#[test]
fn a_carriage_return_a_reference_gives_is_a_space() {
    for &(html, written) in RETURNS {
        assert_eq!(md(html), written, "{html}");
    }
    assert_eq!(plain("<pre>a&#13;b\r\nc</pre>"), "a b\nc");
    assert_eq!(plain("<p>a&#13;b</p>"), "a b");
    assert_eq!(title("a&#xd;b"), "a b");
    assert_eq!(md("<pre>a\u{0}b&#0;</pre>"), "```\nab\u{fffd}\n```");
    assert_eq!(md("a\u{0}b<code>c\u{0}</code>"), "ab`c`");
    assert_eq!(plain("a\u{0}b"), "ab");
}

/// A control a terminal acts on is left out of plain text, as written and
/// as a reference gives it, but a tab and a line feed; a form feed is
/// white space, a space. Markdown keeps them as text, and the controls of
/// direction are kept in both.
#[test]
fn plain_text_leaves_out_what_a_terminal_acts_on() {
    let html = "<p>ok\u{1b}[2J&#27;]0;t&#7;\u{8}\u{7f}\u{9b}\u{85}!</p>";
    assert_eq!(plain(html), "ok[2J]0;t!");
    assert_eq!(title(html), "ok[2J]0;t!");
    assert_eq!(text_flattened(html, 8), "ok[2J]0;t!");
    assert_eq!(plain("<pre>a\tb\nc&#12;d\u{b}e</pre>"), "a\tb\nc de");
    assert_eq!(plain("<p>a&#12;b</p>"), "a b");
    assert_eq!(plain("<p>a\u{202e}b\u{2066}c</p>"), "a\u{202e}b\u{2066}c");
    assert_eq!(md("<p>a&#27;b</p>"), "a\u{1b}b");
    assert_eq!(md("<pre>a&#12;b</pre>"), "```\na\u{c}b\n```");
    assert_eq!(plain("<p>plain</p>"), "plain");
}

/// A vertical tab or a no-break space a reference gives is text in
/// Markdown, and is kept at the ends as well: the `+` after it is no
/// marker, so is not escaped, and trimmed off it would start a list. The
/// first is what fuzzing found. Plain text leaves the vertical tab out, as
/// it leaves out every control but a tab and a line feed.
#[test]
fn a_character_only_unicode_calls_space_is_kept_at_the_ends() {
    assert_eq!(md(" &#11+&#11"), "\u{b}+\u{b}");
    assert_eq!(plain(" &#11+&#11"), "+");
    assert_eq!(plain(" &nbsp;+&nbsp;"), "\u{a0}+\u{a0}");
    assert_eq!(title(" &#11+&#11"), "+");
    assert_eq!(md("&nbsp;+ <br>"), "\u{a0}+");
    assert_eq!(md("+&#11"), "\\+\u{b}");
    assert_eq!(super::text_flattened(" &#11+&#11", 128), "+");
}

#[cfg(feature = "parse")]
mod read;
mod references;
