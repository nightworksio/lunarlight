use lunarlight_testkit::Seeded;

use super::examples::{all, backslash, html, piped, plain, shown};
use super::inert::{check as inert, check_literal as literal_inert};
use super::*;
use crate::{Kind, Limits};

const SAMPLE: &str = "# Added\n\nSome **bold**, *em*, ~~gone~~ and `code`.\n\n- one\n- two\n  - nested\n\n1. first\n2. second\n\n> quoted\n> line\n\n```rust\nlet x = 1 < 2;\n```\n\n[the release](https://example.org/r) and <https://example.org/auto>\n\n<b>raw</b> [bad](javascript:alert(1)) a_b*c\n\n---\n\nend";

fn body(markdown: &str, profile: &Profile) -> String {
    profile.convert(markdown).unwrap().body
}

fn markup(markdown: &str, profile: &Profile) -> Option<String> {
    profile.convert(markdown).unwrap().html
}

#[test]
fn markdown_becomes_a_markdown_dialect_with_its_text_escaped() {
    assert_eq!(
        backslash().convert(SAMPLE).unwrap(),
        Message {
            body: "# Added\n\nSome **bold**\\, *em*\\, ~~gone~~ and `code`\\.\n\n- one\n- two\n  - nested\n\n1. first\n2. second\n\n> quoted\n> line\n\n```rust\nlet x = 1 < 2;\n```\n\nthe release (<https://example.org/r>) and <https://example.org/auto>\n\n\\<b\\>raw\\<\\/b\\> bad a\\_b\\*c\n\n───\n\nend".to_owned(),
            html: None,
        }
    );
}

#[test]
fn markdown_becomes_a_piped_markup_with_its_control_characters_escaped() {
    assert_eq!(
        piped().convert(SAMPLE).unwrap(),
        Message {
            body: "*Added*\n\nSome *bold*, _em_, ~gone~ and `code`.\n\n• one\n• two\n  • nested\n\n1. first\n2. second\n\n> quoted\n> line\n\n```\nlet x = 1 &lt; 2;\n```\n\n<https://example.org/r|the release> and <https://example.org/auto>\n\n&lt;b&gt;raw&lt;/b&gt; bad a_b*c\n\n───\n\nend".to_owned(),
            html: None,
        }
    );
}

#[test]
fn markdown_becomes_plain_text_with_links_spelled_out() {
    assert_eq!(
        plain().convert(SAMPLE).unwrap(),
        Message {
            body: "Added\n\nSome bold, em, gone and code.\n\n- one\n- two\n  - nested\n\n1. first\n2. second\n\n> quoted\n> line\n\nlet x = 1 < 2;\n\nthe release (https://example.org/r) and https://example.org/auto\n\n<b>raw</b> bad a_b*c\n\n───\n\nend".to_owned(),
            html: None,
        }
    );
}

#[test]
fn markdown_becomes_a_dialect_that_shows_each_link_under_its_own_target() {
    assert_eq!(
        body(SAMPLE, &shown()),
        "**Added**\n\nSome **bold**\\, _em_\\, gone and code\\.\n\n- one\n- two\n  - nested\n\n1. first\n2. second\n\n> quoted\n> line\n\nlet x \\= 1 \\< 2\\;\n\nthe release ([https\\:\\/\\/example\\.org\\/r](https://example.org/r)) and [https\\:\\/\\/example\\.org\\/auto](https://example.org/auto)\n\n\\<b\\>raw\\<\\/b\\> bad a\\_b\\*c\n\n───\n\nend"
    );
    assert_eq!(
        body(
            "[a](https://example.org/a_b) <https://example.org/c>",
            &shown()
        ),
        "a ([https\\:\\/\\/example\\.org\\/a\\_b](https://example.org/a_b)) [https\\:\\/\\/example\\.org\\/c](https://example.org/c)"
    );
}

#[test]
fn markdown_becomes_html_beside_a_plain_body() {
    let message = html().convert(SAMPLE).unwrap();
    assert_eq!(message.body, body(SAMPLE, &plain()));
    assert_eq!(
        message.html.as_deref(),
        Some(
            "<h1>Added</h1>\n<p>Some <strong>bold</strong>, <em>em</em>, <del>gone</del> and <code>code</code>.</p>\n<ul>\n<li>one</li>\n<li>two\n<ul>\n<li>nested</li>\n</ul></li>\n</ul>\n<ol>\n<li>first</li>\n<li>second</li>\n</ol>\n<blockquote>\n<p>quoted\nline</p>\n</blockquote>\n<pre><code class=\"language-rust\">let x = 1 &lt; 2;</code></pre>\n<p>the release (<a href=\"https://example.org/r\">https://example.org/r</a>) and <a href=\"https://example.org/auto\">https://example.org/auto</a></p>\n<p>&lt;b&gt;raw&lt;/b&gt; bad a_b*c</p>\n<hr />\n<p>end</p>"
        )
    );
}

#[test]
fn a_loose_list_keeps_its_paragraphs_in_html_and_a_heading_its_level() {
    assert_eq!(
        markup("- one\n\n- two\n\n> - x\n\n###### six", &html()).as_deref(),
        Some(
            "<ul>\n<li><p>one</p></li>\n<li><p>two</p></li>\n</ul>\n<blockquote>\n<ul>\n<li>x</li>\n</ul>\n</blockquote>\n<h6>six</h6>"
        )
    );
    assert_eq!(
        markup("- > q", &html()).as_deref(),
        Some("<ul>\n<li><blockquote>\n<p>q</p>\n</blockquote></li>\n</ul>")
    );
    assert_eq!(
        markup("a  \nb\n\n- [x] done", &html()).as_deref(),
        Some("<p>a<br />\nb</p>\n<ul>\n<li>\u{2611} done</li>\n</ul>")
    );
}

#[test]
fn headings_stop_at_the_deepest_level_a_target_writes() {
    assert_eq!(body("##### deep", &backslash()), "### deep");
    assert_eq!(body("## two", &backslash()), "## two");
    let none = Profile::new(Escape::Neutral, Links::Spelled).heading(Heading::Hashes(0));
    assert_eq!(body("# flat", &none), "flat");
    assert_eq!(body("a\n\n# flat", &none), "a\n\nflat");
}

#[test]
fn inline_code_holding_a_backtick_takes_a_double_fence() {
    assert_eq!(body("``a`b``", &backslash()), "``a`b``");
    assert_eq!(body("`` `a ``", &backslash()), "`` `a ``");
    assert_eq!(body("`` a` ``", &backslash()), "`` a` ``");
}

#[test]
fn a_piped_link_cannot_end_early_or_split_on_its_url() {
    assert_eq!(
        body("[x](https://example.org/a|b>c)", &piped()),
        "<https://example.org/a%7Cb%3Ec|x>"
    );
    let quoted = piped().convert("> [a\nb](https://example.org)").unwrap();
    assert_eq!(quoted.body, "> <https://example.org|a b>");
    assert_eq!(inert(&quoted, &piped()), Ok(()));
}

#[test]
fn a_mail_link_is_kept_and_an_image_becomes_its_link() {
    assert_eq!(
        body("[mail](mailto:a@example.org)", &plain()),
        "mail (mailto:a@example.org)"
    );
    assert_eq!(
        body("![logo](https://example.org/logo.png)", &backslash()),
        "logo (<https://example.org/logo.png>)"
    );
    assert_eq!(
        body("![](https://example.org/logo.png)", &plain()),
        "https://example.org/logo.png"
    );
    assert_eq!(
        body("![alt](javascript:x) ![](javascript:x)", &plain()),
        "alt"
    );
}

#[test]
fn a_reference_link_leads_where_its_first_definition_says() {
    let markdown =
        "[a][r] ![i][r] [b][r]\n\n[r]: https://example.org/first\n[r]: https://example.org/second";
    assert_eq!(
        body(markdown, &plain()),
        "a (https://example.org/first) i (https://example.org/first) b (https://example.org/first)"
    );
    assert_eq!(body("[a][r]\n\n[r]: javascript:alert(1)", &plain()), "a");
}

#[test]
fn html_shows_each_link_s_target_once_and_keeps_its_formatting() {
    assert_eq!(
        markup(
            "[![i](https://img.example/i.png) **docs**](https://example.org/d)",
            &html()
        )
        .as_deref(),
        Some(
            "<p>i <strong>docs</strong> (<a href=\"https://example.org/d\">https://example.org/d</a>)</p>"
        )
    );
    assert_eq!(
        markup("3. three", &html()).as_deref(),
        Some("<ol start=\"3\">\n<li>three</li>\n</ol>")
    );
    assert_eq!(
        markup("[a](https://x.example/?a=1&b=2)", &html()).as_deref(),
        Some(
            "<p>a (<a href=\"https://x.example/?a=1&amp;b=2\">https://x.example/?a=1&amp;b=2</a>)</p>"
        )
    );
}

#[test]
fn a_bare_url_in_plain_text_is_kept_apart_from_what_follows() {
    assert_eq!(
        body("<https://a.example>@x and more", &plain()),
        "https://a.example @\u{200B}x and more"
    );
    assert_eq!(
        body("<https://a.example> then", &plain()),
        "https://a.example then"
    );
    assert_eq!(
        body("[docs](https://a.example)x", &plain()),
        "docs (https://a.example)x"
    );
    assert_eq!(
        body("<https://a.example>x", &backslash()),
        "<https://a.example>x"
    );
    assert_eq!(body("<https://a.example>x", &html()), "https://a.example x");
}

#[test]
fn backticks_outside_code_reach_a_piped_markup_unbroken() {
    assert_eq!(body("a ``` b", &piped()), "a ``` b");
}

#[test]
fn a_link_leads_where_its_markdown_says_on_a_target_that_reads_entities() {
    assert_eq!(
        body("[text](https://x.example/?a=1&lt=2)", &piped()),
        "<https://x.example/?a=1&amp;lt=2|text>"
    );
    assert_eq!(
        body("<https://x.example/?a=1&b=2>", &piped()),
        "<https://x.example/?a=1&amp;b=2>"
    );
    for (links, written) in [
        (Links::Bracketed, "a (<https://x.example/?a&amp;b>)"),
        (Links::Spelled, "a (https://x.example/?a&amp;b)"),
        (
            Links::Shown,
            "a ([https://x.example/?a&amp;b](https://x.example/?a&amp;b))",
        ),
    ] {
        let profile = Profile::new(Escape::Entities, links);
        let message = profile.convert("[a](https://x.example/?a&b)").unwrap();
        assert_eq!(message.body, written, "{links:?}");
        assert_eq!(inert(&message, &profile), Ok(()), "{links:?}");
    }
}

/// Each link in `written`, read back as Markdown: its target and its text.
fn links(written: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    crate::tree::walk(
        crate::parse(written, &crate::Options::new())
            .unwrap()
            .tree(),
        |node, _| {
            if let crate::mdast::Node::Link(link) = node {
                found.push((link.url.clone(), node.to_string()));
            }
        },
    );
    found
}

#[test]
fn a_link_shown_under_its_target_shows_the_target_as_its_text() {
    // Each mark a dialect reads in a link's text is in one of these.
    for url in [
        "https://x.example/*a*/_b_/~~c~~/d",
        "https://x.example/a_b*c~d!e#f$g%25h+i,j-k.l:m;n=o?p@q",
        "https://x.example/?a=1&amp;b&#42;c",
        "https://x.example/`[x](y)`",
    ] {
        let written = body(&format!("[a]({url}) <{url}>"), &shown());
        let found = links(&written);
        assert_eq!(found.len(), 2, "{written}");
        for (target, text) in found {
            assert_eq!(text, target, "{written}");
        }
        assert_eq!(
            inert(&shown().convert(&format!("[a]({url})")).unwrap(), &shown()),
            Ok(())
        );
    }
    assert_eq!(
        body("<https://x.example/*a*_b_~c~>", &shown()),
        "[https\\:\\/\\/x\\.example\\/\\*a\\*\\_b\\_\\~c\\~](https://x.example/*a*_b_~c~)"
    );
    // A sigil in the text is left whole, as it is in the target.
    assert_eq!(
        body("<https://x.example/@a#b>", &shown()),
        "[https\\:\\/\\/x\\.example\\/@a\\#b](https://x.example/@a#b)"
    );
    // A target that reads no backslash shows the target as it writes it.
    assert_eq!(
        body(
            "<https://x.example/*a*>",
            &Profile::new(Escape::Entities, Links::Shown)
        ),
        "[https://x.example/*a*](https://x.example/*a*)"
    );
    assert_eq!(
        body(
            "<https://x.example/*a*>",
            &Profile::new(Escape::Neutral, Links::Shown)
        ),
        "[https://x.example/*a*](https://x.example/*a*)"
    );
}

#[test]
fn a_target_kept_as_written_is_shown_with_only_its_marks_escaped() {
    let written = shown().targets_as_written();
    assert!(written.keeps_targets_as_written());
    assert!(!shown().keeps_targets_as_written());
    assert_eq!(
        body(
            "[a](https://example.org/a_b) <https://example.org/c>",
            &written
        ),
        "a ([https://example.org/a_b](https://example.org/a_b)) [https://example.org/c](https://example.org/c)"
    );
    // A mark is escaped, and an `&` that could start a reference, as it
    // is in the target; a run of `_` inside a word is not.
    assert_eq!(
        body(
            "[x](https://x.example/*a*_b_~c~/d__e?f=1&amp;lt;g)",
            &written
        ),
        "x ([https://x.example/\\*a\\*\\_b\\_\\~c\\~/d__e?f=1\\&lt;g](https://x.example/*a*_b_~c~/d__e?f=1\\&lt;g))"
    );
    // What could end the link is percent-encoded in the text as in the
    // target.
    assert_eq!(
        body("[x](<https://x.example/a(b)[c] d>)", &written),
        "x ([https://x.example/a%28b%29%5Bc%5D%20d](https://x.example/a%28b%29%5Bc%5D%20d))"
    );
    for url in [
        "https://x.example/*a*/_b_/~~c~~/d",
        "https://x.example/a_b*c~d!e#f$g%25h+i,j-k.l:m;n=o?p@q",
        "https://x.example/?a=1&amp;b&#42;c&amp;lt;d",
        "https://x.example/`[x](y)`",
        "https://x.example/a__b_/__c",
    ] {
        let markdown = format!("[a]({url}) <{url}>");
        let found = links(&body(&markdown, &written));
        assert_eq!(found.len(), 2, "{url}");
        for (target, text) in found {
            assert_eq!(text, target, "{url}");
        }
        assert_eq!(
            inert(&written.convert(&markdown).unwrap(), &written),
            Ok(())
        );
    }
    // The oracle refuses a text that shows a mark a dialect would read.
    let marked = Message::from_parts(
        "[https://x.example/*a*](https://x.example/*a*)".to_owned(),
        None,
    );
    assert!(inert(&marked, &written).is_err());
    let reference = Message::from_parts(
        "[https://x.example/&lt;](https://x.example/\\&lt;)".to_owned(),
        None,
    );
    assert!(inert(&reference, &written).is_err());
    let edge = Message::from_parts(
        "[https://x.example/_a](https://x.example/_a)".to_owned(),
        None,
    );
    assert!(inert(&edge, &written).is_err());
    // A link in angle brackets is read whole, so a sigil in its target is
    // no mention.
    for profile in [backslash(), piped()] {
        let mail = profile
            .convert("[a](mailto:a@b.example) <mailto:c@d.example>")
            .unwrap();
        assert_eq!(inert(&mail, &profile), Ok(()), "{mail:?}");
    }
    // A link shown under its own target is one only where the profile
    // writes links so: in a dialect that writes them in angle brackets, a
    // bracket is a link masked by text the profile never wrote.
    let under = Message::from_parts(
        "[https\\:\\/\\/x\\.example\\/b](https://x.example/b)".to_owned(),
        None,
    );
    assert_eq!(inert(&under, &shown()), Ok(()));
    assert!(inert(&under, &backslash()).is_err());
    // Punctuation that is no mark stands unescaped only in a target kept
    // as written.
    let bare = Message::from_parts(
        "[https://x.example/b.c](https://x.example/b.c)".to_owned(),
        None,
    );
    assert_eq!(inert(&bare, &written), Ok(()));
    assert!(inert(&bare, &shown()).is_err());
    // A target that white space or a bracket would end is no link.
    for spaced in [
        "[https\\:\\/\\/x\\.example\\/b c](https://x.example/b c)",
        "[https\\:\\/\\/x\\.example\\/b\\[c](https://x.example/b[c)",
    ] {
        let spaced = Message::from_parts(spaced.to_owned(), None);
        assert!(inert(&spaced, &shown()).is_err(), "{spaced:?}");
    }
    let spaced = Message::from_parts(
        "[https://x.example/b c](https://x.example/b c)".to_owned(),
        None,
    );
    assert!(inert(&spaced, &written).is_err());
    let inside = Message::from_parts(
        "[https://x.example/a_b](https://x.example/a_b)".to_owned(),
        None,
    );
    assert_eq!(inert(&inside, &written), Ok(()));
    assert!(inert(&inside, &shown()).is_err());
    // Every other profile writes each target as it is already.
    for profile in [backslash(), piped(), plain(), html()] {
        assert_eq!(
            profile.targets_as_written().convert(SAMPLE),
            profile.convert(SAMPLE)
        );
    }
}

#[test]
fn a_link_leads_where_its_markdown_says_in_a_markdown_dialect() {
    // `&amp;lt;` is read as `&lt;`, which a dialect would read as `<`.
    let source = "[a](https://x.example/?q=1&amp;lt;b=2&c=3)";
    let written = body(source, &shown());
    assert_eq!(
        written,
        "a ([https\\:\\/\\/x\\.example\\/\\?q\\=1\\&lt\\;b\\=2\\&c\\=3](https://x.example/?q=1\\&lt;b=2&c=3))"
    );
    assert_eq!(
        links(&written),
        [(
            "https://x.example/?q=1&lt;b=2&c=3".to_owned(),
            "https://x.example/?q=1&lt;b=2&c=3".to_owned()
        )]
    );
    assert_eq!(
        body(source, &Profile::new(Escape::Backslash, Links::Spelled)),
        "a (https://x.example/?q=1\\&lt;b=2&c=3)"
    );
    // In angle brackets a dialect reads neither a reference nor a
    // backslash, and plain text and HTML read no reference in text.
    assert_eq!(
        body(source, &backslash()),
        "a (<https://x.example/?q=1&lt;b=2&c=3>)"
    );
    assert_eq!(
        body(source, &plain()),
        "a (https://x.example/?q=1&lt;b=2&c=3)"
    );
    assert_eq!(
        markup(source, &html()).as_deref(),
        Some(
            "<p>a (<a href=\"https://x.example/?q=1&amp;lt;b=2&amp;c=3\">https://x.example/?q=1&amp;lt;b=2&amp;c=3</a>)</p>"
        )
    );
}

#[test]
fn a_link_inside_a_link_is_its_text_alone() {
    assert_eq!(
        body(
            "[![logo](https://example.org/i.png) docs](https://example.org/d)",
            &piped()
        ),
        "<https://example.org/d|logo docs>"
    );
    assert_eq!(
        body("[a [b](https://b.example) c](https://a.example)", &plain()),
        "[a b (https://b.example) c](https://a.example)"
    );
}

#[test]
fn lists_quotes_and_breaks_keep_their_shape() {
    assert_eq!(body("- item\n\n  > said", &plain()), "- item\n> said");
    assert_eq!(body("- one\n\n- two", &plain()), "- one\n- two");
    assert_eq!(body("3. three\n4. four", &piped()), "3. three\n4. four");
    assert_eq!(body("one  \ntwo", &backslash()), "one\ntwo");
    assert_eq!(
        body("- [x] done\n- [ ] open", &plain()),
        "- \u{2611} done\n- \u{2610} open"
    );
    assert_eq!(
        body("<div>\nhi\n</div>", &piped()),
        "&lt;div&gt;\nhi\n&lt;/div&gt;"
    );
    assert_eq!(
        body(
            "> # Title\n>\n> - one\n>\n> ```\n> code\n> ```",
            &backslash()
        ),
        "> # Title\n>\n> - one\n>\n> ```\n> code\n> ```"
    );
}

#[test]
fn a_sigil_cannot_start_a_mention() {
    assert_eq!(
        body("@everyone `@here`", &backslash()),
        "@\u{200B}everyone `@\u{200B}here`"
    );
    assert_eq!(
        body("@user@example.social #tag", &plain()),
        "@\u{200B}user@\u{200B}example.social #\u{200B}tag"
    );
    let message = html().convert("@room `@room`").unwrap();
    assert_eq!(message.body, "@\u{200B}room @\u{200B}room");
    assert_eq!(
        message.html.as_deref(),
        Some("<p>@\u{200B}room <code>@\u{200B}room</code></p>")
    );
    assert_eq!(body("@here", &piped()), "@here");
    assert_eq!(body("@here", &plain().sigils(&['#'])), "@here");
}

#[test]
fn a_mention_link_is_its_text_alone_and_an_image_a_link() {
    let markdown = "[pill](https://mention.example/@a) ![logo](https://example.org/i.png)";
    assert_eq!(
        markup(markdown, &html()).as_deref(),
        Some(
            "<p>pill logo (<a href=\"https://example.org/i.png\">https://example.org/i.png</a>)</p>"
        )
    );
    assert_eq!(
        body("[pill](https://mention.example/@a)", &backslash()),
        "pill (<https://mention.example/@a>)"
    );
}

#[test]
fn a_url_is_encoded_past_anything_that_could_close_it() {
    assert_eq!(
        body("[x](<https://a.example/b c\"d>)", &plain()),
        "x (https://a.example/b%20c%22d)"
    );
}

#[test]
fn a_code_language_that_is_no_language_is_dropped() {
    assert_eq!(
        body("```@everyone\ncode\n```", &backslash()),
        "```\ncode\n```"
    );
    assert_eq!(
        body("```rust extra\ncode\n```", &backslash()),
        "```rust\ncode\n```"
    );
    assert_eq!(
        markup("```a\"b\ncode\n```", &html()).as_deref(),
        Some("<pre><code>code</code></pre>")
    );
    let bare = backslash().fences(Fences::Bare);
    assert_eq!(body("```rust\ncode\n```", &bare), "```\ncode\n```");
}

#[test]
fn code_cannot_close_its_own_fence() {
    assert_eq!(
        body("~~~\na```b\n~~~", &backslash()),
        "```\na`\u{200B}`\u{200B}`b\n```"
    );
    assert_eq!(
        body("~~~\na```b\n~~~", &piped()),
        "```\na`\u{200B}`\u{200B}`b\n```"
    );
    assert_eq!(body("``a`b``", &piped()), "a`b");
    assert_eq!(body("`a<b`", &piped()), "`a&lt;b`");
    assert_eq!(body("`a*b`", &shown()), "a\\*b");
    assert_eq!(body("    a*b", &shown()), "a\\*b");
}

#[test]
fn literal_text_is_escaped_for_each_markup() {
    let text = "a*b @c <d>";
    assert_eq!(backslash().literal(text).body, "a\\*b @\u{200B}c \\<d\\>");
    assert_eq!(piped().literal(text).body, "a*b @c &lt;d&gt;");
    assert_eq!(plain().literal(text).body, "a*b @\u{200B}c <d>");
    let message = html().literal(text);
    assert_eq!(message.body, "a*b @\u{200B}c <d>");
    assert_eq!(message.html.as_deref(), Some("a*b @\u{200B}c &lt;d&gt;"));
    assert_eq!(plain().literal(text).html, None);
}

#[test]
fn a_profile_s_symbols_mark_tasks_draw_rules_and_bullet_its_lists() {
    let markdown = "- [x] done\n- [ ] open\n\n---\n\n- one";
    let symbols = |profile: Profile<'static>| profile.tasks("v", "o").rule("===");
    assert_eq!(
        body(markdown, &symbols(plain().bullet("* "))),
        "* v done\n* o open\n\n===\n\n* one"
    );
    assert_eq!(
        body(markdown, &symbols(piped())),
        "\u{2022} v done\n\u{2022} o open\n\n===\n\n\u{2022} one"
    );
    assert_eq!(
        body(markdown, &symbols(backslash())),
        "- v done\n- o open\n\n===\n\n- one"
    );
    assert_eq!(
        body(markdown, &plain()),
        "- \u{2611} done\n- \u{2610} open\n\n───\n\n- one"
    );
}

#[test]
fn a_mark_the_target_lacks_is_left_out() {
    assert_eq!(body("~~gone~~ *em*", &shown()), "gone _em_");
    assert_eq!(body("**a** *b* ~c~", &plain()), "a b c");
}

#[test]
fn markdown_past_the_profile_s_limits_is_refused() {
    let tiny = plain().limits(Limits::default().bytes(3).depth(128));
    let error = tiny.convert("abcd").unwrap_err();
    assert_eq!(error.reason(), Kind::TooLarge { limit: 3 });
    let shallow = plain().limits(Limits::default().bytes(1024).depth(2));
    let error = shallow.convert("> > > deep").unwrap_err();
    assert_eq!(error.reason(), Kind::TooDeep { limit: 2 });
    assert_eq!(plain().convert("").unwrap(), Message::default());
    assert_eq!(
        html().convert("").unwrap(),
        Message {
            body: String::new(),
            html: Some(String::new())
        }
    );
}

#[test]
fn the_oracle_refuses_what_could_mention_or_link() {
    let text = |body: &str| Message {
        body: body.to_owned(),
        html: None,
    };
    let markup = |html: &str| Message {
        body: String::new(),
        html: Some(html.to_owned()),
    };
    assert!(inert(&text("@everyone"), &plain()).is_err());
    assert!(inert(&text("[x"), &backslash()).is_err());
    assert!(inert(&text("`x"), &backslash()).is_err());
    assert!(inert(&text("<@&1>"), &backslash()).is_err());
    assert!(inert(&markup("<p"), &html()).is_err());
    assert!(inert(&text("x\n-# small"), &backslash()).is_err());
    assert!(inert(&text(">>> quote"), &backslash()).is_err());
    assert!(inert(&text("a & b"), &piped()).is_err());
    assert!(inert(&text("<https://a.example/?a&b>"), &piped()).is_err());
    assert!(inert(&text("<https://a.example/|a & b>"), &piped()).is_err());
    assert_eq!(
        inert(&text("<https://a.example/?a&amp;b|a &lt; b>"), &piped()),
        Ok(())
    );
    assert!(
        inert(
            &text("[https\\:\\/\\/a\\.example\\/\\&lt\\;](https://a.example/&lt;)"),
            &shown()
        )
        .is_err()
    );
    assert_eq!(
        inert(
            &text("[https\\:\\/\\/a\\.example\\/\\&lt\\;\\&b](https://a.example/\\&lt;&b)"),
            &shown()
        ),
        Ok(())
    );
    // A shown text is read as a dialect reads text: a mark in it with no
    // backslash, or one it reads as another address, is refused.
    for unread in [
        "[https://a.example/\\&lt;&b](https://a.example/\\&lt;&b)",
        "[https\\:\\/\\/a\\.example\\/*b*](https://a.example/*b*)",
        "[https\\:\\/\\/a\\.example\\/\\b](https://a.example/b)",
        "[https\\:\\/\\/a\\.example\\/\\&b](https://a.example/b)",
        "[https\\:\\/\\/a\\.example\\/\\](https://a.example/)",
    ] {
        assert!(inert(&text(unread), &shown()).is_err(), "{unread}");
    }
    assert!(inert(&text("#tag"), &plain()).is_err());
    assert!(inert(&text("\u{FF20}everyone"), &backslash()).is_err());
    assert!(inert(&text("<https://a.example>"), &shown()).is_err());
    assert!(inert(&text("[x](https://a.example)"), &shown()).is_err());
    assert!(inert(&text("[https://a.example](https://b.example)"), &shown()).is_err());
    assert!(inert(&text("[javascript:x](javascript:x)"), &shown()).is_err());
    assert!(
        inert(
            &text("[https://a.example/(](https://a.example/()"),
            &shown()
        )
        .is_err()
    );
    assert_eq!(
        inert(
            &text("[https\\:\\/\\/a\\.example](https://a.example) b"),
            &shown()
        ),
        Ok(())
    );
    let masked = Message {
        body: "https://a.example".to_owned(),
        html: Some("<a href=\"https://a.example\">b</a>".to_owned()),
    };
    assert!(inert(&masked, &html()).is_err());
    // A link to the web that the profile reads as a mention is no link,
    // though the body shows it.
    let mentioned = Message {
        body: "https://mention.example/u".to_owned(),
        html: Some(
            "<a href=\"https://mention.example/u\">https://mention.example/u</a>".to_owned(),
        ),
    };
    assert!(inert(&mentioned, &html()).is_err());
    let shown_link = Message {
        body: "https://a.example/u".to_owned(),
        html: Some("<a href=\"https://a.example/u\">https://a.example/u</a>".to_owned()),
    };
    assert_eq!(inert(&shown_link, &html()), Ok(()));
    let unshown = Message {
        body: "nothing".to_owned(),
        html: Some("<a href=\"https://a.example\">https://a.example</a>".to_owned()),
    };
    assert!(inert(&unshown, &html()).is_err());
    assert!(inert(&text("a > b"), &piped()).is_err());
    assert!(inert(&text("<!channel>"), &piped()).is_err());
    assert!(inert(&markup("<script>x</script>"), &html()).is_err());
    assert!(inert(&markup("<input type=\"checkbox\"/>"), &html()).is_err());
    assert!(
        inert(
            &markup("<a href=\"https://mention.example/@a\">https://mention.example/@a</a>"),
            &html()
        )
        .is_err()
    );
    assert!(inert(&text("plain"), &html()).is_err());
    assert!(inert(&markup("<p>x</p>"), &plain()).is_err());
    assert_eq!(inert(&markup("<p>x</p>"), &html()), Ok(()));
    assert_eq!(inert(&html().convert("3. three").unwrap(), &html()), Ok(()));
    assert!(inert(&markup("<ol start=\"x\">"), &html()).is_err());
    assert!(literal_inert(&text("a*b"), &backslash()).is_err());
    assert!(literal_inert(&text("<https://x.example>"), &piped()).is_err());
    assert!(literal_inert(&markup("<p>x</p>"), &html()).is_err());
}

/// Pieces that each try to mention someone, link somewhere unshown, or
/// break out of markup, in some target.
const PIECES: &[&str] = &[
    "@everyone",
    "@here",
    "@room",
    "@user@social.example",
    "<@&123>",
    "<@123>",
    "<#1>",
    "<!channel>",
    "<!here|x>",
    "[x](https://evil.example)",
    "[https://good.example](https://evil.example)",
    "![i](javascript:alert(1))",
    "![i](https://img.example/i.png)",
    "<https://auto.example>",
    "<a href=\"https://x\">y</a>",
    "<script>x</script>",
    "https://mention.example/@a",
    "[pill](https://mention.example/@a)",
    "[x](<https://a b>)",
    "[x](https://a>b|c)",
    "[x](mailto:a@b.c)",
    "[r]",
    "\n\n[r]: https://ref.example/\n\n",
    "`",
    "``",
    "```",
    "~~~",
    "\n",
    "\n\n",
    "> ",
    "- ",
    "1. ",
    "# ",
    "**",
    "_",
    "~",
    "|",
    "&",
    "&lt;",
    "\\",
    "[",
    "]",
    "(",
    ")",
    "- [x] ",
    "    ",
    "\t",
    "<@!1>",
    "<t:1:R>",
    "</cmd:1>",
    "<:e:1>",
    "-# ",
    ">>> ",
    "<!subteam^S1>",
    "&amp;lt;",
    "&#64;everyone",
    "&#x40;here",
    "\u{FF20}everyone",
    "\u{FE6B}here",
    "#tag",
    "&lt;@1&gt;",
    "\u{200B}",
    "||spoiler||",
    "<https://a.example>@x",
    "[a](https://a.example?q=1&r=2)",
    "[a](https://a.example/?q=1&amp;lt;b)",
    "\t>>>> ",
    "e\u{301}",
    "\u{1F468}\u{200D}\u{1F469}",
    "a",
    " ",
];

/// A text of up to `pieces` of [`PIECES`], chosen by `seed`.
pub(super) fn hostile(seed: &mut Seeded, pieces: usize) -> String {
    let mut text = String::new();
    for _ in 0..seed.below(pieces.saturating_add(1)) {
        text.push_str(PIECES[seed.below(PIECES.len())]);
    }
    text
}

#[test]
fn every_two_hostile_pieces_convert_to_an_inert_message() {
    let profiles = all();
    for first in PIECES {
        for second in PIECES {
            let markdown = format!("{first}{second}");
            for profile in &profiles {
                let message = profile.convert(&markdown).unwrap();
                assert_eq!(
                    inert(&message, profile),
                    Ok(()),
                    "{markdown:?} in {profile:?}"
                );
                let shown = profile.literal(&markdown);
                assert_eq!(
                    literal_inert(&shown, profile),
                    Ok(()),
                    "{markdown:?} in {profile:?}"
                );
            }
        }
    }
}

#[test]
fn many_hostile_texts_convert_to_inert_messages() {
    let profiles = all();
    let mut seed = Seeded::new(0x2545_F491_4F6C_DD1D);
    for _ in 0..1_500 {
        let markdown = hostile(&mut seed, 24);
        for profile in &profiles {
            let message = profile.convert(&markdown).unwrap();
            assert_eq!(
                inert(&message, profile),
                Ok(()),
                "{markdown:?} in {profile:?}"
            );
            let shown = profile.literal(&markdown);
            assert_eq!(
                literal_inert(&shown, profile),
                Ok(()),
                "{markdown:?} in {profile:?}"
            );
        }
    }
}
