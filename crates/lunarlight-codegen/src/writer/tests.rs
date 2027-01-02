use super::*;
use crate::random::Random;
use crate::read;

fn written(language: Language, write: impl FnOnce(&mut Writer)) -> String {
    let mut writer = Writer::new(language);
    write(&mut writer);
    writer.finish()
}

#[test]
fn lines_are_indented_to_the_depth_they_are_opened_to() {
    let text = written(Language::Rust, |writer| {
        writer
            .open("fn main() {")
            .open("if ready {")
            .line("go();\nstop();")
            .blank()
            .line("")
            .close("}")
            .close("}");
    });
    assert_eq!(
        text,
        "fn main() {\n    if ready {\n        go();\n        stop();\n\n\n    }\n}\n"
    );
}

#[test]
fn a_level_is_what_the_indent_says() {
    let mut writer = Writer::indented(Language::Python, Indent::Tab);
    writer
        .open("def f():")
        .line("pass")
        .dedent()
        .dedent()
        .dedent()
        .line("x = 1");
    assert_eq!(writer.depth(), 0);
    assert_eq!(writer.text(), "def f():\n\tpass\nx = 1\n");
    let mut writer = Writer::indented(Language::Php, Indent::Spaces(0));
    writer.indent().indent().line("echo 1;");
    assert_eq!(writer.depth(), 2);
    assert_eq!(writer.finish(), "echo 1;\n");
    let mut writer = Writer::new(Language::TypeScript);
    writer.indent().line("a;").indent().line("b;");
    assert_eq!(writer.finish(), "  a;\n    b;\n");
}

#[test]
fn a_line_of_code_is_split_at_every_line_end_and_kept_as_it_is() {
    let text = written(Language::Php, |writer| {
        writer.indent().line("a  \r\nb\rc\n\nd\n");
    });
    assert_eq!(text, "    a  \n    b\n    c\n\n    d\n");
    assert_eq!(
        written(Language::Php, |writer| {
            writer.line("\n");
        }),
        "\n"
    );
    assert_eq!(
        written(Language::Php, |writer| {
            writer.line("a\r");
        }),
        "a\n"
    );
}

#[test]
fn rust_writes_a_doc_line_by_line() {
    let text = written(Language::Rust, |writer| {
        writer
            .module_doc("The notes.")
            .blank()
            .indent()
            .doc("First line.  \n\nSecond */ line\u{202e}\u{1b}\tend.\n")
            .doc("");
    });
    assert_eq!(
        text,
        "//! The notes.\n\n    /// First line.\n    ///\n    /// Second */ line\\u{202e}\\u{1b}\tend.\n    ///\n"
    );
}

#[test]
fn typescript_and_php_write_a_block_that_nothing_ends_early() {
    for language in [Language::TypeScript, Language::Php] {
        let one = written(language, |writer| {
            writer
                .doc("Ends here */ not.")
                .doc("")
                .module_doc("@package notes");
        });
        assert_eq!(
            one,
            "/** Ends here *\\/ not. */\n/** */\n/** @package notes */\n"
        );
    }
    let text = "First.\n\n  Indented\u{2028}text.\r\n**/";
    let typescript = written(Language::TypeScript, |writer| {
        writer.indent().doc(text);
    });
    assert_eq!(
        typescript,
        "  /**\n   * First.\n   *\n   *   Indented\\u2028text.\n   * **\\/\n   */\n"
    );
    let php = written(Language::Php, |writer| {
        writer.indent().doc(text);
    });
    assert_eq!(
        php,
        "    /**\n     * First.\n     *\n     *   Indented\\u{2028}text.\n     * **\\/\n     */\n"
    );
}

#[test]
fn python_writes_a_docstring_that_reads_back_as_its_text() {
    let one = written(Language::Python, |writer| {
        writer.doc("Say \"hi\"").doc("a\\b \"\"\" c").doc("");
    });
    assert_eq!(
        one,
        "\"\"\"Say \"hi\\\"\"\"\"\n\"\"\"a\\\\b \"\\\"\\\" c\"\"\"\n\"\"\"\"\"\"\n"
    );
    let block = written(Language::Python, |writer| {
        writer
            .line("x = 1")
            .line("y = 2")
            .open("def f():")
            .doc("First \"line\"\n\nThird\u{202e}.");
    });
    assert_eq!(
        block,
        "x = 1\ny = 2\ndef f():\n    \"\"\"First \"line\"\n\n    Third\\u202e.\n    \"\"\"\n"
    );
}

#[test]
fn a_comment_is_written_line_by_line_in_its_language() {
    let rust = written(Language::Rust, |writer| {
        writer.comment("a\u{2028}b\n\nc ?> d");
    });
    assert_eq!(rust, "// a\\u{2028}b\n//\n// c ?> d\n");
    let typescript = written(Language::TypeScript, |writer| {
        writer.comment("a\u{2028}b");
    });
    assert_eq!(typescript, "// a\\u2028b\n");
    let php = written(Language::Php, |writer| {
        writer.comment("c ?> d ?>?>");
    });
    assert_eq!(php, "// c ?\\> d ?\\>?\\>\n");
    let python = written(Language::Python, |writer| {
        writer.line("x = 1").line("y = 2").comment("Note:\t\u{85}");
    });
    assert_eq!(python, "x = 1\ny = 2\n# Note:\t\\x85\n");
}

#[test]
fn go_and_swift_write_a_doc_line_by_line() {
    let text = "First */.  \n\n\\u{202e}\u{202e}.";
    for (language, expected) in [
        (
            Language::Go,
            "// Of it.\n\t// First */.\n\t//\n\t// \\u{202e}\\U0000202e.\n\t// \\a\n",
        ),
        (
            Language::Swift,
            "/// Of it.\n    /// First */.\n    ///\n    /// \\u{202e}\\u{202e}.\n    // \\a\n",
        ),
    ] {
        let said = written(language, |writer| {
            writer
                .module_doc("Of it.")
                .indent()
                .doc(text)
                .comment("\\a");
        });
        assert_eq!(said, expected, "{language:?}");
    }
}

/// Java reads `\u002a\u002f` as `*/` before it reads a comment, and a `\u`
/// that no four digits follow is no Java at all.
#[test]
fn nothing_in_a_comment_of_java_begins_an_escape() {
    let text = written(Language::Java, |writer| {
        writer
            .doc("\\u002a\\u002f */ <b>\t\u{202e}")
            .doc("")
            .module_doc("One.\n\nC:\\users  ")
            .comment("C:\\users \\u000a\u{1f}");
    });
    assert_eq!(
        text,
        "/** &#x5c;u002a&#x5c;u002f *&#x2f; <b>\t&#x202e; */\n/** */\n/**\n * One.\n *\n * C:&#x5c;users\n */\n// C:\\\\users \\\\u000a\\u001f\n"
    );
}

#[test]
fn no_comment_in_the_first_two_lines_of_python_names_an_encoding() {
    let text = written(Language::Python, |writer| {
        writer
            .comment("-*- coding: latin-1 -*-")
            .doc("# vim: set fileencoding=latin-1")
            .comment("coding: latin-1");
    });
    assert_eq!(
        text,
        "# -*- coding : latin-1 -*-\n\"\"\"# vim: set fileencoding=latin-1\"\"\"\n# coding: latin-1\n"
    );
    let text = written(Language::Python, |writer| {
        writer.doc("\n# coding=latin-1\n# coding=latin-1");
    });
    assert_eq!(
        text,
        "\"\"\"\n# coding =latin-1\n# coding=latin-1\n\"\"\"\n"
    );
    let code = written(Language::Python, |writer| {
        writer.line("# -*- coding: utf-8 -*-");
    });
    assert_eq!(code, "# -*- coding: utf-8 -*-\n");
    let rust = written(Language::Rust, |writer| {
        writer.comment("coding: latin-1");
    });
    assert_eq!(rust, "// coding: latin-1\n");
}

#[test]
fn a_python_docstring_says_its_text_whatever_the_text_holds() {
    let pieces = [
        "a", " ", "\"", "\\", "\n", "\t", "'", "\u{202e}", "\u{e9}", "x", "N", "{",
    ];
    let mut random = Random::new(0xd0c5_7a1e_d0c5_7a1e);
    for _ in 0..5_000 {
        let text = random.text(&pieces);
        let doc = written(Language::Python, |writer| {
            writer.doc(&text);
        });
        let said = read::python(doc.trim_end_matches('\n'), true);
        let expected: Vec<&str> = lines(&text)
            .map(|line| line.trim_end_matches([' ', '\t']))
            .collect();
        let mut expected = expected.join("\n");
        if expected.contains('\n') {
            expected.push('\n');
        }
        assert_eq!(
            said.as_deref(),
            Some(expected.as_str()),
            "{text:?} as {doc}"
        );
    }
}

#[test]
fn no_comment_holds_what_ends_it_or_hides() {
    let pieces = [
        "a", " ", "*/", "/", "*", "?>", "\n", "\r", "\u{2028}", "\u{202e}", "\u{1b}", "\t",
    ];
    let mut random = Random::new(0xc0de_c0de_c0de_c0de);
    for _ in 0..3_000 {
        let text = random.text(&pieces);
        for language in Language::ALL {
            let text = written(language, |writer| {
                writer.comment(&text).doc(&text).module_doc(&text);
            });
            for line in text.lines() {
                assert!(!line.contains('\r'), "{line:?}");
                assert!(
                    line.chars().all(|c| c == '\t' || !hidden(c, false)),
                    "{line:?}"
                );
                assert!(!line.ends_with(' ') && !line.ends_with('\t'), "{line:?}");
                if language == Language::Php && line.starts_with("//") {
                    assert!(!line.contains("?>"), "{line:?}");
                }
                if matches!(
                    language,
                    Language::TypeScript | Language::Php | Language::Java
                ) && !line.starts_with("//")
                {
                    let inside = line.strip_suffix("*/").unwrap_or(line);
                    assert!(!inside.contains("*/"), "{line:?}");
                }
            }
        }
    }
}

#[test]
fn the_lines_of_a_text_end_at_each_line_end() {
    let split = |text| lines(text).collect::<Vec<_>>();
    assert_eq!(split(""), [""]);
    assert_eq!(split("\n"), [""]);
    assert_eq!(split("\r\n"), [""]);
    assert_eq!(split("a\n\n"), ["a", ""]);
    assert_eq!(split("a\r\r\nb"), ["a", "", "b"]);
    assert_eq!(split("a\n\rb\r"), ["a", "", "b"]);
}
