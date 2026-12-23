use super::*;
use crate::{Language, Writer};

/// `text` as `language` writes it in a doc comment.
fn written(language: Language, text: &str) -> String {
    let mut writer = Writer::new(language);
    writer.doc(text);
    writer.finish()
}

#[test]
fn each_mark_is_written_after_a_backslash_wherever_it_stands() {
    for mark in ESCAPED {
        assert_eq!(inert(&String::from(mark)), format!("\\{mark}"));
        assert_eq!(
            inert(&format!("a{mark}b{mark}")),
            format!("a\\{mark}b\\{mark}")
        );
    }
    assert_eq!(ESCAPED.iter().collect::<String>(), "\\`*_[]|~@");
}

#[test]
fn what_html_reads_is_written_as_the_entity_that_names_it() {
    assert_eq!(inert("a<b>&c"), "a&lt;b&gt;&amp;c");
    assert_eq!(inert("<"), "&lt;");
    assert_eq!(inert(">"), "&gt;");
    assert_eq!(inert("&"), "&amp;");
    // An entity that is written is no entity either.
    assert_eq!(inert("&lt;&#x202e;"), "&amp;lt;&amp;#x202e;");
    assert_eq!(
        NAMED.to_vec(),
        [('&', "&amp;"), ('<', "&lt;"), ('>', "&gt;")]
    );
}

#[test]
fn a_mark_that_starts_a_line_is_escaped_there_and_nowhere_else() {
    for mark in START {
        assert_eq!(inert(&format!("{mark} a")), format!("\\{mark} a"));
        assert_eq!(inert(&String::from(mark)), format!("\\{mark}"));
        assert_eq!(
            inert(&format!("a {mark} b{mark}")),
            format!("a {mark} b{mark}")
        );
        assert_eq!(
            inert(&format!("a\n{mark}{mark}\n  {mark}")),
            format!("a\n\\{mark}{mark}\n\\{mark}")
        );
    }
    assert_eq!(START.iter().collect::<String>(), "#+-=:.");
}

#[test]
fn no_mark_is_in_two_of_the_tables() {
    for mark in ESCAPED {
        assert!(!START.contains(&mark), "{mark}");
        assert!(NAMED.iter().all(|(named, _)| *named != mark), "{mark}");
    }
    for mark in START {
        assert!(NAMED.iter().all(|(named, _)| *named != mark), "{mark}");
    }
}

#[test]
fn the_mark_after_the_digits_a_line_starts_with_is_escaped() {
    assert_eq!(inert("1. a"), "1\\. a");
    assert_eq!(inert("1) a"), "1\\) a");
    assert_eq!(inert("1234567890."), "1234567890\\.");
    assert_eq!(inert("3.14.15"), "3\\.14.15");
    assert_eq!(inert("1)2)"), "1\\)2)");
    // No digit starts these lines, or another character follows the digits.
    assert_eq!(inert(")"), ")");
    assert_eq!(inert(") a"), ") a");
    assert_eq!(inert("a1. b"), "a1. b");
    assert_eq!(inert("1a. b"), "1a. b");
    assert_eq!(inert("1 . b"), "1 . b");
    assert_eq!(inert("12"), "12");
    assert_eq!(inert("1, 2. 3) 4"), "1, 2. 3) 4");
    assert_eq!(inert("١. a"), "١. a");
}

#[test]
fn an_address_is_written_so_that_none_is_linked() {
    assert_eq!(inert("https://a.example/b"), "https\\://a.example/b");
    assert_eq!(inert("a:/b"), "a\\:/b");
    assert_eq!(inert("a: /b :b/ a:"), "a: /b :b/ a:");
    assert_eq!(inert("a/:"), "a/:");
    assert_eq!(inert("see www.a.example"), "see www\\.a.example");
    assert_eq!(
        inert("WWW.a Www.a wWw.a wwW.a"),
        "WWW\\.a Www\\.a wWw\\.a wwW\\.a"
    );
    assert_eq!(inert("wwww.a"), "wwww\\.a");
    assert_eq!(inert("ww.a w.a"), "ww.a w.a");
    assert_eq!(inert("xww.a wxw.a wwx.a"), "xww.a wxw.a wwx.a");
    assert_eq!(inert("www a.b wwwx.a"), "www a.b wwwx.a");
    assert_eq!(inert("ww\nw.a"), "ww\nw.a");
    // A line's own start is escaped once.
    assert_eq!(inert("://a"), "\\://a");
    assert_eq!(inert("a@b.example"), "a\\@b.example");
}

#[test]
fn a_line_loses_the_spaces_and_tabs_around_it() {
    assert_eq!(inert("    exit(1);"), "exit(1);");
    assert_eq!(inert("\texit(1);  "), "exit(1);");
    assert_eq!(inert(" \t a  b \t "), "a  b");
    assert_eq!(inert("a\n    b\n\n\tc  \nd"), "a\nb\n\nc\nd");
    assert_eq!(inert("   # a"), "\\# a");
    assert_eq!(inert("  1. a"), "1\\. a");
    // A space of another kind is no indentation, and the writer shows it.
    assert_eq!(inert("\u{a0}# a"), "\u{a0}# a");
    assert_eq!(inert("\u{3000}a\u{3000}"), "\u{3000}a\u{3000}");
}

#[test]
fn each_line_is_a_line_and_an_empty_one_stays() {
    assert_eq!(inert(""), "");
    assert_eq!(inert("a"), "a");
    assert_eq!(inert("a\nb"), "a\nb");
    assert_eq!(inert("a\r\nb\rc"), "a\nb\nc");
    assert_eq!(inert("a\n\nb"), "a\n\nb");
    assert_eq!(inert("\na"), "\na");
    assert_eq!(inert("a\n"), "a");
    assert_eq!(inert("a\n\n"), "a\n");
    assert_eq!(inert("   \n \t "), "\n");
}

#[test]
fn what_no_reader_gives_a_meaning_is_left() {
    let plain = "Hello {name}, it's \"5 (five)\" % done; 3 - 2 = 1 + 0! a/b? #1 $x ^ a.b: c";
    assert_eq!(inert(plain), plain);
    assert_eq!(inert("größer — 日本語 🎉"), "größer — 日本語 🎉");
}

#[test]
fn what_is_inert_stays_so_when_it_is_written_again() {
    // Each backslash and entity is escaped in its turn, so a text that was
    // written for a reader unescapes to itself and no further.
    assert_eq!(inert("\\*"), "\\\\\\*");
    assert_eq!(inert("\\"), "\\\\");
    assert_eq!(inert("a\\"), "a\\\\");
    assert_eq!(inert(&inert("<*>")), "&amp;lt;\\\\\\*&amp;gt;");
}

#[test]
fn a_block_rustdoc_would_run_is_text() {
    let fenced =
        "A pet.\n\n```\nstd::process::exit(1);\n```\n\n    exit(2);\n\n~~~rust\nexit(3);\n~~~";
    assert_eq!(
        written(Language::Rust, &inert(fenced)),
        "/// A pet.\n///\n/// \\`\\`\\`\n/// std::process::exit(1);\n/// \\`\\`\\`\n///\n/// exit(2);\n///\n\
         /// \\~\\~\\~rust\n/// exit(3);\n/// \\~\\~\\~\n"
    );
    assert_eq!(
        written(
            Language::Rust,
            &inert("[`std::process::exit`] [a]: b\n<script>x</script>")
        ),
        "/// \\[\\`std::process::exit\\`\\] \\[a\\]: b\n/// &lt;script&gt;x&lt;/script&gt;\n"
    );
}

#[test]
fn a_tag_of_php_or_typescript_is_text() {
    let tags = "@var int\n@psalm-type A = B\n{@inheritdoc} {@link a} ends */ here";
    let block = "/**\n * \\@var int\n * \\@psalm-type A = B\n * {\\@inheritdoc} {\\@link a} ends \\*\\/ here\n */\n";
    assert_eq!(written(Language::Php, &inert(tags)), block);
    assert_eq!(written(Language::TypeScript, &inert(tags)), block);
    assert_eq!(
        written(Language::TypeScript, &inert("[a](javascript:b) ![c](d)")),
        "/** \\[a\\](javascript:b) !\\[c\\](d) */\n"
    );
}

#[test]
fn a_docstring_of_python_holds_no_test_and_is_not_closed() {
    assert_eq!(
        written(Language::Python, &inert(">>> exit()\n  >>> exit()\n\"\"\"")),
        "\"\"\"&gt;&gt;&gt; exit()\n&gt;&gt;&gt; exit()\n\"\\\"\\\"\n\"\"\"\n"
    );
    assert_eq!(
        written(
            Language::Python,
            &inert(".. include:: /etc/passwd\n:param a: `b`_")
        ),
        "\"\"\"\\\\.. include:: /etc/passwd\n\\\\:param a: \\\\`b\\\\`\\\\_\n\"\"\"\n"
    );
}

#[test]
fn a_character_that_hides_or_ends_a_line_is_shown_by_the_writer() {
    let hidden = "a\u{202e}b\u{2066}c\u{2028}# d\u{2029}e\u{85}f\u{1b}";
    assert_eq!(inert(hidden), hidden);
    assert_eq!(
        written(Language::Rust, &inert(hidden)),
        "/// a\\u{202e}b\\u{2066}c\\u{2028}# d\\u{2029}e\\u{85}f\\u{1b}\n"
    );
    assert_eq!(
        written(Language::TypeScript, &inert("\u{2028}@a")),
        "/** \\u2028\\@a */\n"
    );
}

#[test]
fn a_span_is_between_runs_longer_than_any_it_holds() {
    assert_eq!(span("a"), "`a`");
    assert_eq!(span("user.name"), "`user.name`");
    assert_eq!(span("a`b"), "``a`b``");
    assert_eq!(span("a``b"), "```a``b```");
    assert_eq!(span("a``b`c"), "```a``b`c```");
    assert_eq!(span("a`b``c"), "```a`b``c```");
    assert_eq!(span("a`b`c"), "``a`b`c``");
    assert_eq!(span("a```b"), "````a```b````");
}

#[test]
fn a_span_that_starts_or_ends_with_a_backtick_or_a_space_is_padded() {
    assert_eq!(span("`a"), "`` `a ``");
    assert_eq!(span("a`"), "`` a` ``");
    assert_eq!(span("`"), "`` ` ``");
    assert_eq!(span("``"), "``` `` ```");
    assert_eq!(span(" a"), "`  a `");
    assert_eq!(span("a "), "` a  `");
    assert_eq!(span(" a "), "`  a  `");
    assert_eq!(span("a b"), "`a b`");
    // Markdown takes no space off a span of spaces alone.
    assert_eq!(span(" "), "` `");
    assert_eq!(span("  "), "`  `");
    assert_eq!(span(""), "` `");
    assert_eq!(span("\t"), "`\t`");
}

#[test]
fn a_span_is_one_line_and_escapes_nothing() {
    assert_eq!(span("a\nb\r\nc\rd"), "`a b c d`");
    assert_eq!(span("a\n"), "`a`");
    assert_eq!(span("\n"), "` `");
    assert_eq!(span("\na"), "`  a `");
    assert_eq!(span("<b>*a*</b> @x [y] \\"), "`<b>*a*</b> @x [y] \\`");
    assert_eq!(
        written(
            Language::Php,
            &format!("The key {}.", span("a*/`b\u{202e}"))
        ),
        "/** The key ``a*\\/`b\\u{202e}``. */\n"
    );
}

/// Every text of `length` characters of `alphabet` or fewer.
fn texts(alphabet: &[char], length: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut longest = vec![String::new()];
    for _ in 0..length {
        longest = longest
            .iter()
            .flat_map(|text| alphabet.iter().map(move |next| format!("{text}{next}")))
            .collect();
        all.extend(longest.iter().cloned());
    }
    all
}

#[test]
fn no_line_of_an_inert_text_opens_a_block_of_code() {
    // What Markdown opens a block of code with, and a quote and an item of
    // a list with, which a block could stand in: every text of them.
    let alphabet = [' ', '\t', '\n', '`', '~', '>', '-', '1', '.', 'a'];
    let all = texts(&alphabet, 5);
    assert_eq!(all.len(), 111_111);
    for text in all {
        for line in inert(&text).split('\n') {
            assert!(
                !line.starts_with([' ', '\t', '`', '~', '>', '-']),
                "{text:?}"
            );
            assert!(!line.contains("```") && !line.contains("~~~"), "{text:?}");
            let numbered = line.trim_start_matches('1');
            assert!(
                numbered.len() == line.len() || !numbered.starts_with('.'),
                "{text:?}"
            );
        }
    }
}

/// Whether `text` holds what Markdown opens a block of code with: three
/// of a fence's marks in a row, a tab, or four spaces in a row.
fn blocked(text: &str) -> bool {
    ["```", "~~~", "\t", "    "]
        .iter()
        .any(|opening| text.contains(*opening))
}

#[test]
fn three_of_a_fences_marks_in_a_row_are_each_written_after_a_backslash() {
    assert_eq!(blockless("```"), "\\`\\`\\`");
    assert_eq!(blockless("~~~"), "\\~\\~\\~");
    assert_eq!(blockless("`````"), "\\`\\`\\`\\`\\`");
    assert_eq!(
        blockless("a```rust b~~~~c"),
        "a\\`\\`\\`rust b\\~\\~\\~\\~c"
    );
    // Fewer are a span of code or text struck out, and stay.
    assert_eq!(blockless("`a` ``b`` ~~c~~"), "`a` ``b`` ~~c~~");
    // Three that are not one mark in a row open nothing.
    assert_eq!(blockless("``~ `~` ~~`"), "``~ `~` ~~`");
    // No other character is counted, however many stand in a row.
    assert_eq!(
        blockless("aaaa **** ---- >>>> \n\n\n\n"),
        "aaaa **** ---- >>>> \n\n\n\n"
    );
}

#[test]
fn no_line_is_left_indented_as_a_block_of_code() {
    assert_eq!(blockless("a\tb"), "a b");
    assert_eq!(blockless("\ta"), " a");
    assert_eq!(blockless("   a"), "   a");
    assert_eq!(blockless("    a"), "   a");
    assert_eq!(blockless("         a"), "   a");
    assert_eq!(blockless("a    b  c"), "a   b  c");
    // A tab reaches the column four spaces do, alone or among them.
    assert_eq!(blockless("  \t a"), "   a");
    assert_eq!(blockless("\t\t\t\ta"), "   a");
    assert_eq!(blockless("-\t\ta"), "-  a");
    // Each line is cut for itself, and its end stays.
    assert_eq!(blockless("    a\r\n     b\r\tc\n"), "   a\r\n   b\r c\n");
    assert_eq!(blockless(""), "");
}

#[test]
fn nothing_of_a_text_made_blockless_opens_a_block_of_code() {
    let all = texts(&[' ', '\t', '\n', '`', '~', 'a'], 6);
    assert_eq!(all.len(), 55_987);
    for text in all {
        let written = blockless(&text);
        assert!(!blocked(&written), "{text:?}");
        // A text that opens none is written as it is, and so is what was
        // written of one that does.
        assert_eq!(written == text, !blocked(&text), "{text:?}");
        assert_eq!(blockless(&written), written, "{text:?}");
    }
}
