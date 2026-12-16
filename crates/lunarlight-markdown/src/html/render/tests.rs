use super::*;
use crate::Kind;

fn safe(markdown: &str) -> String {
    render(markdown, Options::new()).unwrap()
}

fn trusted(markdown: &str) -> String {
    let options = Options::new().raw(Raw::Kept).schemes(Schemes::Any);
    render(markdown, options).unwrap()
}

fn gfm(markdown: &str) -> String {
    render(markdown, Options::new().gfm()).unwrap()
}

#[test]
fn blocks_are_written_each_on_lines_of_their_own() {
    assert_eq!(safe(""), "");
    assert_eq!(
        safe("# One\n\nSome *text* and **more**.\n\n---\n\n> quoted\n"),
        "<h1>One</h1>\n<p>Some <em>text</em> and <strong>more</strong>.</p>\n<hr />\n<blockquote>\n<p>quoted</p>\n</blockquote>\n"
    );
    assert_eq!(
        safe("```rust extra\nfn x() {}\n```\n\n    indented\n"),
        "<pre><code class=\"language-rust\">fn x() {}\n</code></pre>\n<pre><code>indented\n</code></pre>\n"
    );
    assert_eq!(safe("```\n```\n"), "<pre><code></code></pre>\n");
    assert_eq!(safe("a  \nb\\\nc"), "<p>a<br />\nb<br />\nc</p>\n");
}

#[test]
fn a_list_is_tight_unless_a_blank_line_parts_its_items_or_their_blocks() {
    assert_eq!(safe("- a\n- b\n"), "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n");
    assert_eq!(
        safe("- a\n\n- b\n"),
        "<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n</ul>\n"
    );
    assert_eq!(
        safe("- a\n\n  b\n- c\n"),
        "<ul>\n<li>\n<p>a</p>\n<p>b</p>\n</li>\n<li>\n<p>c</p>\n</li>\n</ul>\n"
    );
    assert_eq!(
        safe("1. a\n2. b\n"),
        "<ol>\n<li>a</li>\n<li>b</li>\n</ol>\n"
    );
    assert_eq!(safe("7) a\n"), "<ol start=\"7\">\n<li>a</li>\n</ol>\n");
    assert_eq!(safe("-\n"), "<ul>\n<li></li>\n</ul>\n");
    assert_eq!(
        safe("- a\n  - b\n"),
        "<ul>\n<li>a\n<ul>\n<li>b</li>\n</ul>\n</li>\n</ul>\n"
    );
}

#[test]
fn text_escapes_what_html_reads_as_markup_and_values_escape_their_quotes() {
    assert_eq!(
        safe("a & b < c > d \"e\" 'f' &amp; &copy;"),
        "<p>a &amp; b &lt; c > d \"e\" 'f' &amp; ©</p>\n"
    );
    assert_eq!(
        safe("[x](</a?b=1&c=\"2\"> \"it's\")"),
        "<p><a href=\"/a?b=1&amp;c=%222%22\" title=\"it&#39;s\">x</a></p>\n"
    );
    assert_eq!(
        safe("![a \"b\" & c](/i.png)"),
        "<p><img src=\"/i.png\" alt=\"a &quot;b&quot; &amp; c\" /></p>\n"
    );
    assert_eq!(
        safe("```a\"b\n<x>\n```"),
        "<pre><code class=\"language-a&quot;b\">&lt;x>\n</code></pre>\n"
    );
}

#[test]
fn raw_html_is_shown_as_its_text_unless_it_is_kept() {
    let markdown = "<div onclick=\"x()\">\n*a*\n</div>\n\nb <span>c</span>\n";
    assert_eq!(
        safe(markdown),
        "&lt;div onclick=\"x()\">\n*a*\n&lt;/div>\n<p>b &lt;span>c&lt;/span></p>\n"
    );
    assert_eq!(
        trusted(markdown),
        "<div onclick=\"x()\">\n*a*\n</div>\n<p>b <span>c</span></p>\n"
    );
    let shown = Options::new().raw(Raw::Shown).schemes(Schemes::Any);
    assert_eq!(render("<b>", shown).unwrap(), "&lt;b>\n");
}

#[test]
fn a_target_with_a_scheme_not_of_the_web_or_mail_is_left_out() {
    assert_eq!(
        safe("[a](javascript:alert(1)) [b](JavaScript:x) <vbscript:y>"),
        "<p>a b vbscript:y</p>\n"
    );
    assert_eq!(
        safe("![shown](data:image/png;base64,AAAA) ![kept](https://x.example/i.png)"),
        "<p>shown <img src=\"https://x.example/i.png\" alt=\"kept\" /></p>\n"
    );
    assert_eq!(
        safe("[a](/a:b) [b](?c:d) [c](#e:f) [d](g) [e](HTTPS://x) [f](mailto:a@x.example)"),
        "<p><a href=\"/a:b\">a</a> <a href=\"?c:d\">b</a> <a href=\"#e:f\">c</a> <a href=\"g\">d</a> <a href=\"HTTPS://x\">e</a> <a href=\"mailto:a@x.example\">f</a></p>\n"
    );
    assert_eq!(safe("[a](localhost:5001)"), "<p>a</p>\n");
    assert_eq!(safe("[a](http:x)"), "<p>a</p>\n");
    assert_eq!(
        trusted("[a](javascript:alert(1))"),
        "<p><a href=\"javascript:alert(1)\">a</a></p>\n"
    );
    assert_eq!(
        render(
            "<https://example.org> www.example.org",
            Options::new().gfm().links(scripted).schemes(Schemes::Any)
        )
        .unwrap(),
        "<p><a href=\"javascript:alert(1)\">https://example.org</a> <a href=\"javascript:alert(1)\">www.example.org</a></p>\n"
    );
}

#[test]
fn a_reference_takes_the_first_definition_of_its_label() {
    assert_eq!(
        safe("[a] ![b][A]\n\n[A]: /one \"One\"\n[a]: /two\n"),
        "<p><a href=\"/one\" title=\"One\">a</a> <img src=\"/one\" alt=\"b\" title=\"One\" /></p>\n"
    );
    assert_eq!(safe("![b][x]\n\n[x]: javascript:y\n"), "<p>b</p>\n");
}

#[test]
fn a_target_is_percent_encoded_as_commonmark_writes_it() {
    assert_eq!(normalized("https://x/a b"), "https://x/a%20b");
    assert_eq!(normalized("/%20%zz%2"), "/%20%25zz%252");
    assert_eq!(normalized("/é"), "/%C3%A9");
    assert_eq!(
        normalized("/[]`\\{}|^\"<>"),
        "/%5B%5D%60%5C%7B%7D%7C%5E%22%3C%3E"
    );
    assert_eq!(
        normalized(";/?:@&=+$,-_.!~*'()#aZ09"),
        ";/?:@&=+$,-_.!~*'()#aZ09"
    );
    assert_eq!(normalized("%41%"), "%41%25");
}

#[test]
fn a_target_is_safe_without_a_scheme_or_with_the_web_or_mail() {
    for kept in [
        "",
        "a",
        "mailto",
        "/a:b",
        "?a:b",
        "#a:b",
        "http://x",
        "HTTP://x",
        "https://x",
        "mailto:a",
    ] {
        assert!(super::safe(kept), "{kept}");
    }
    for refused in ["javascript:x", "data:x", "a:b/c", "http:x", "ftp://x", ":x"] {
        assert!(!super::safe(refused), "{refused}");
    }
}

#[test]
fn a_code_span_reads_its_line_ends_as_spaces() {
    assert_eq!(safe("``\nfoo\n``"), "<p><code>foo</code></p>\n");
    assert_eq!(safe("`` \nfoo\n ``"), "<p><code> foo </code></p>\n");
    assert_eq!(safe("``  \nfoo ``"), "<p><code>  foo</code></p>\n");
    assert_eq!(safe("` a `"), "<p><code>a</code></p>\n");
    assert_eq!(safe("`  `"), "<p><code>  </code></p>\n");
    assert_eq!(safe("`a\r\nb`"), "<p><code>a b</code></p>\n");
    assert_eq!(
        safe("> `a\n> b`"),
        "<blockquote>\n<p><code>a b</code></p>\n</blockquote>\n"
    );
}

#[test]
fn gfm_writes_tables_tasks_struck_text_and_bare_links() {
    assert_eq!(
        gfm("| a | b | c |\n| :- | :-: | -: |\n| 1 |\n| 1 | 2 | 3 | 4 |\n"),
        "<table>\n<thead>\n<tr>\n<th align=\"left\">a</th>\n<th align=\"center\">b</th>\n<th align=\"right\">c</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td align=\"left\">1</td>\n<td align=\"center\"></td>\n<td align=\"right\"></td>\n</tr>\n<tr>\n<td align=\"left\">1</td>\n<td align=\"center\">2</td>\n<td align=\"right\">3</td>\n</tr>\n</tbody>\n</table>\n"
    );
    assert_eq!(
        gfm("| a |\n| - |\n"),
        "<table>\n<thead>\n<tr>\n<th>a</th>\n</tr>\n</thead>\n</table>\n"
    );
    assert_eq!(
        gfm("- [x] done\n- [ ] to do\n"),
        "<ul>\n<li><input type=\"checkbox\" disabled=\"\" checked=\"\" /> done</li>\n<li><input type=\"checkbox\" disabled=\"\" /> to do</li>\n</ul>\n"
    );
    assert_eq!(
        gfm("- [x] done\n\n- [ ] to do\n"),
        "<ul>\n<li>\n<p><input type=\"checkbox\" disabled=\"\" checked=\"\" /> done</p>\n</li>\n<li>\n<p><input type=\"checkbox\" disabled=\"\" /> to do</p>\n</li>\n</ul>\n"
    );
    assert_eq!(
        gfm("~~gone~~ www.example.com"),
        "<p><del>gone</del> <a href=\"http://www.example.com\">www.example.com</a></p>\n"
    );
    assert_eq!(
        safe("~~kept~~ www.example.com"),
        "<p>~~kept~~ www.example.com</p>\n"
    );
}

#[test]
fn footnotes_are_numbered_by_their_first_reference_and_written_after_the_rest() {
    let markdown =
        "a[^Second] b[^first] c[^second]\n\n[^first]: One.\n[^second]: Two.\n[^unused]: Never.\n";
    assert_eq!(
        gfm(markdown),
        concat!(
            "<p>a<sup><a href=\"#user-content-fn-second\" id=\"user-content-fnref-second\" data-footnote-ref=\"\" aria-describedby=\"footnote-label\">1</a></sup>",
            " b<sup><a href=\"#user-content-fn-first\" id=\"user-content-fnref-first\" data-footnote-ref=\"\" aria-describedby=\"footnote-label\">2</a></sup>",
            " c<sup><a href=\"#user-content-fn-second\" id=\"user-content-fnref-second-2\" data-footnote-ref=\"\" aria-describedby=\"footnote-label\">1</a></sup></p>\n",
            "<section data-footnotes=\"\" class=\"footnotes\"><h2 id=\"footnote-label\" class=\"sr-only\">Footnotes</h2>\n<ol>\n",
            "<li id=\"user-content-fn-second\">\n<p>Two. <a href=\"#user-content-fnref-second\" data-footnote-backref=\"\" aria-label=\"Back to content\" class=\"data-footnote-backref\">↩</a>",
            " <a href=\"#user-content-fnref-second-2\" data-footnote-backref=\"\" aria-label=\"Back to content\" class=\"data-footnote-backref\">↩<sup>2</sup></a></p>\n</li>\n",
            "<li id=\"user-content-fn-first\">\n<p>One. <a href=\"#user-content-fnref-first\" data-footnote-backref=\"\" aria-label=\"Back to content\" class=\"data-footnote-backref\">↩</a></p>\n</li>\n",
            "</ol>\n</section>\n"
        )
    );
}

#[test]
fn a_footnote_that_ends_in_no_paragraph_has_its_links_back_after_it() {
    let markdown = "a[^n]\n\n[^n]:\n    ```\n    code\n    ```\n";
    assert_eq!(
        gfm(markdown),
        concat!(
            "<p>a<sup><a href=\"#user-content-fn-n\" id=\"user-content-fnref-n\" data-footnote-ref=\"\" aria-describedby=\"footnote-label\">1</a></sup></p>\n",
            "<section data-footnotes=\"\" class=\"footnotes\"><h2 id=\"footnote-label\" class=\"sr-only\">Footnotes</h2>\n<ol>\n",
            "<li id=\"user-content-fn-n\">\n<pre><code>code\n</code></pre>\n",
            "<a href=\"#user-content-fnref-n\" data-footnote-backref=\"\" aria-label=\"Back to content\" class=\"data-footnote-backref\">↩</a>\n</li>\n",
            "</ol>\n</section>\n"
        )
    );
}

#[test]
fn a_footnote_referred_to_only_from_another_is_numbered_after_it() {
    let written = gfm("a[^1]\n\n[^1]: b[^2]\n[^2]: c\n");
    assert!(
        written.contains("<li id=\"user-content-fn-1\">"),
        "{written}"
    );
    assert!(written.contains(">2</a></sup>"), "{written}");
    assert!(
        written.contains("<li id=\"user-content-fn-2\">\n<p>c "),
        "{written}"
    );
}

#[test]
fn gfm_kept_html_keeps_no_filtered_tag_from_opening() {
    let options = Options::new().gfm().raw(Raw::Kept);
    assert_eq!(
        render(
            "a <script>x</script> <Title> <style/> <b> <scripts> </textarea>",
            options
        )
        .unwrap(),
        "<p>a &lt;script>x&lt;/script> &lt;Title> &lt;style/> <b> <scripts> &lt;/textarea></p>\n"
    );
    assert_eq!(trusted("<script>x</script>"), "<script>x</script>\n");
    assert_eq!(filtered("<b>plain</b>"), Cow::Borrowed("<b>plain</b>"));
    assert_eq!(filtered("<"), "<");
    assert_eq!(filtered("</iframe>"), "&lt;/iframe>");
    assert_eq!(filtered("<xmp"), "&lt;xmp");
    assert_eq!(
        filtered("<xmp\n<plaintext\t<noembed\r<noframes\x0c"),
        "&lt;xmp\n&lt;plaintext\t&lt;noembed\r&lt;noframes\x0c"
    );
    assert_eq!(filtered("<xmp-"), "<xmp-");
}

#[test]
fn front_matter_is_not_written() {
    let options = Options::new().front_matter();
    assert_eq!(
        render("---\ntitle: x\n---\n# A\n", options).unwrap(),
        "<h1>A</h1>\n"
    );
    assert_eq!(safe("---\ntitle: x\n---\n"), "<hr />\n<h2>title: x</h2>\n");
}

#[test]
fn what_parse_refuses_is_refused() {
    let small = Options::new().limits(Limits::default().bytes(3));
    assert!(matches!(
        render("abcd", small).unwrap_err().reason(),
        Kind::TooLarge { limit: 3 }
    ));
}

#[test]
fn a_deep_document_takes_no_more_stack_than_a_shallow_one() {
    let depth = 5_000;
    let markdown = format!("{}a", "> ".repeat(depth));
    let options = Options::new().limits(Limits::default().depth(depth + 10));
    let written = render(&markdown, options).unwrap();
    assert_eq!(written.matches("<blockquote>").count(), depth);
}

#[test]
fn the_options_are_safe_by_default() {
    assert_eq!(
        format!("{:?}", Options::new()),
        format!("{:?}", Options::default())
    );
    assert!(Options::new().links.is_none());
    assert_eq!(Raw::default(), Raw::Shown);
    assert_eq!(Schemes::default(), Schemes::Safe);
    let options = Options::new()
        .gfm()
        .front_matter()
        .raw(Raw::Kept)
        .schemes(Schemes::Any);
    assert!(options.reading.gfm && options.reading.front_matter);
    assert_eq!((options.raw, options.schemes), (Raw::Kept, Schemes::Any));
}

/// A page's HTML where a relative link names its Markdown, as a site of
/// documents links its pages.
fn paged(target: &str) -> Cow<'_, str> {
    let end = target.find(['?', '#']).unwrap_or(target.len());
    let (path, rest) = target.split_at(end);
    match path.strip_suffix(".md") {
        Some(stem) if !path.contains(':') => Cow::Owned(format!("{stem}.html{rest}")),
        _ => Cow::Borrowed(target),
    }
}

/// A function that writes every link as a script.
fn scripted(_: &str) -> Cow<'static, str> {
    Cow::Borrowed("javascript:alert(1)")
}

#[test]
fn every_link_s_target_is_passed_through_the_caller_s_function() {
    let paged = |markdown: &str| render(markdown, Options::new().gfm().links(paged)).unwrap();
    assert_eq!(
        paged(
            "[a](a.md) [b][b] <https://example.org/c.md> [d](d.md?x#y) [e](e.txt) [f](https://example.org/f.md)\n\n[b]: b.md\n"
        ),
        "<p><a href=\"a.html\">a</a> <a href=\"b.html\">b</a> <a href=\"https://example.org/c.md\">https://example.org/c.md</a> \
         <a href=\"d.html?x#y\">d</a> <a href=\"e.txt\">e</a> <a href=\"https://example.org/f.md\">f</a></p>\n"
    );
    assert_eq!(
        paged("www.example.org/a.md"),
        "<p><a href=\"http://www.example.org/a.md\">www.example.org/a.md</a></p>\n"
    );
    assert_eq!(
        paged("![a](a.md) ![b][b]\n\n[b]: b.md\n"),
        "<p><img src=\"a.md\" alt=\"a\" /> <img src=\"b.md\" alt=\"b\" /></p>\n"
    );
    let noted = paged("A[^n].\n\n[^n]: [b](b.md)\n");
    assert!(noted.contains("href=\"#user-content-fn-n\""), "{noted}");
    assert!(noted.contains("<a href=\"b.html\">b</a>"), "{noted}");
}

#[test]
fn what_the_caller_s_function_writes_is_held_as_the_document_s_target_is() {
    let spaced = |_: &str| -> Cow<'_, str> { Cow::Borrowed("a page.html") };
    assert_eq!(
        render("[a](a)", Options::new().links(spaced)).unwrap(),
        "<p><a href=\"a%20page.html\">a</a></p>\n"
    );
    assert_eq!(
        render("[a](a.md)", Options::new().links(scripted)).unwrap(),
        "<p>a</p>\n"
    );
    assert_eq!(
        render(
            "[a](a.md)",
            Options::new().links(scripted).schemes(Schemes::Any)
        )
        .unwrap(),
        "<p><a href=\"javascript:alert(1)\">a</a></p>\n"
    );
    assert_eq!(
        render(
            "<https://example.org> www.example.org",
            Options::new().gfm().links(scripted).schemes(Schemes::Any)
        )
        .unwrap(),
        "<p><a href=\"javascript:alert(1)\">https://example.org</a> <a href=\"javascript:alert(1)\">www.example.org</a></p>\n"
    );
    assert_eq!(
        render("[a](javascript:x)", Options::new().links(paged)).unwrap(),
        "<p>a</p>\n"
    );
}
