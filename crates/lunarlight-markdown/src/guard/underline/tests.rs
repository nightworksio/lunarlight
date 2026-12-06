use super::*;
use crate::{Options, parse};

/// Where `text` is refused.
fn refused(text: &str) -> usize {
    let error = underline(text, false).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::LooseUnderline, "{text:?}");
    error.at()
}

#[test]
fn an_underline_after_a_definition_before_text_with_its_own_is_refused() {
    for (text, at) in [
        ("[a]: b\n---\ntext\n---", 7),
        ("[a]: b\n===\ntext\n===\n", 7),
        ("[a]:b\n-\na\n=", 6),
        ("x\n\n[a]: b\n===\ntext\nmore\n---", 10),
        ("[a]: b\n[c]: d\n=\nt\n=", 14),
        // A definition over several lines.
        ("[a]:\nb\n=\nt\n=", 7),
        ("[a\nb]: c\n=\nt\n=", 9),
        ("[a]: b 't\nu'\n=\nt\n=", 13),
        // A definition after another block.
        ("# h\n[a]: b\n=\nt\n=", 11),
        // Indented, and with spaces after it.
        ("[a]: b\n  ===  \ntext\n   =", 7),
    ] {
        assert_eq!(refused(text), at, "{text:?}");
        for options in [Options::new(), Options::new().gfm(), Options::new().mdx()] {
            let error = parse(text, &options).expect_err("it is refused");
            assert_eq!(error.reason(), Kind::LooseUnderline, "{text:?}");
            assert_eq!(error.at(), at, "{text:?}");
        }
    }
}

#[test]
fn a_footnote_s_definition_is_a_definition_where_no_footnotes_are_read() {
    for (text, at) in [("[^a]:-\n-\n[^a]\n-", 7), ("[^a]: b\n===\ntext\n===", 8)] {
        assert_eq!(refused(text), at, "{text:?}");
        for options in [Options::new(), Options::new().mdx()] {
            let error = parse(text, &options).expect_err("it is refused");
            assert_eq!((error.reason(), error.at()), (Kind::LooseUnderline, at));
        }
    }
}

#[test]
fn an_underline_after_an_underline_before_text_with_its_own_is_refused() {
    for (text, at) in [
        ("a\n=\n=\nb\n=", 4),
        ("a\n=\n--\nb\n-", 4),
        ("Title\n=====\n-----\nText\n-----\n", 12),
        ("a\n---\n---\nb\nc\n===", 6),
        // The underline straight before the text is the one named.
        ("a\n=\n=\n=\nb\n=", 6),
    ] {
        assert_eq!(refused(text), at, "{text:?}");
        let error = parse(text, &Options::new()).expect_err("it is refused");
        assert_eq!((error.reason(), error.at()), (Kind::LooseUnderline, at));
    }
}

#[test]
fn the_shape_is_refused_within_what_holds_it_too() {
    // The parser reads each of these. Which it reads cannot be told
    // without it, so the shape is refused wherever it is.
    for (text, at) in [
        ("> [a]: b\n> =\n> t\n> =", 9),
        ("- [a]: b\n  =\n  t\n  =", 9),
        ("1. > [a]: b\n   > ==\n   > t\n   >  --  ", 12),
    ] {
        assert_eq!(refused(text), at, "{text:?}");
    }
}

#[test]
fn headings_and_underlines_the_parser_reads_are_read() {
    for text in [
        "Title\n=====\nSubtitle\n--------\n",
        "Title\n=====\nSubtitle\n--------\nMore\n----\n",
        // No text with an underline of its own follows.
        "[a]: b\n===\ntext",
        "[a]: b\n===\ntext\n\n===",
        "[a]: b\n===\n===",
        "a\n=\n=\nb",
        // A blank line after the first underline.
        "[a]: b\n===\n\ntext\n===",
        "[a]: b\n===\n \t\ntext\n===",
        "a\n=\n=\n\nb\n=",
        // A blank line before it.
        "[a]: b\n\nt\n===\nu\n---",
        // An underline with no line before the one before it.
        "---\n---\ntext\n---",
        "a\n\n---\n---\ntext\n---",
        // A line that starts with a bracket and is no definition, and a
        // `]:` with no bracket before it.
        "[link](x) text\n===\nmore\n---",
        "see ]: x\n===\nmore\n---",
        "x ]: y\n[a] b\n===\nmore\n---",
        // Lines of other marks.
        "[a]: b\n***\ntext\n***",
        "[a]: b\n=-\ntext\n-=",
    ] {
        assert!(underline(text, false).is_ok(), "{text:?}");
        assert!(underline(text, true).is_ok(), "{text:?}");
        assert!(parse(text, &Options::new()).is_ok(), "{text:?}");
    }
}

#[test]
fn a_definition_starts_after_the_markers_of_what_holds_it() {
    for notes in [false, true] {
        assert!(starts_with_bracket("[a]: b", notes));
        assert!(starts_with_bracket("  > - 1. [a]: b", notes));
        assert!(starts_with_bracket("[^a b]: c", notes));
        assert!(!starts_with_bracket("a [b]: c", notes));
        assert!(!starts_with_bracket("-[a]: b", notes));
        assert!(!starts_with_bracket("", notes));
        assert!(!starts_with_bracket("-", notes));
    }
}

#[test]
fn an_underline_is_one_mark_alone_on_its_line() {
    for line in ["=", "---", "  ==\t", "> > -", ">\t=== "] {
        assert!(is_underline(line), "{line:?}");
    }
    for line in ["", " ", ">", "=-", "- -", "== =", "=a", "a=", "***"] {
        assert!(!is_underline(line), "{line:?}");
    }
}

#[test]
fn a_footnote_s_definition_holds_what_follows_it_where_footnotes_are_read() {
    let text = "[^a]: b\n===\ntext\n===";
    assert!(underline(text, true).is_ok());
    assert!(parse(text, &Options::new().gfm()).is_ok());
    // A definition within the footnote's is one.
    let within = "[^a]: [b]: c\n    =\n    t\n    =";
    assert_eq!(underline(within, true).expect_err("it is refused").at(), 13);
    assert!(starts_with_bracket("> [^a]:[^b]: - [c]", true));
    assert!(!starts_with_bracket("[^a]: b", true));
    assert!(!starts_with_bracket("[^a]:", true));
}

#[test]
fn only_what_the_parser_is_certain_to_read_as_a_footnote_is_one() {
    assert_eq!(note(b"[^a]: b"), 5);
    assert_eq!(note(b"[^ab]:"), 6);
    for label in [
        "[^]: b",
        "[^a b]: c",
        "[^a\tb]: c",
        "[^a[b]: c",
        "[^a\\]]: c",
        "[^a]b]: c",
        "[^a] : b",
        "[^a",
        "[^a]",
        "[a]: b",
        "^a]: b",
        "",
    ] {
        assert_eq!(note(label.as_bytes()), 0, "{label:?}");
        assert_eq!(
            starts_with_bracket(label, true),
            label.starts_with('['),
            "{label:?}"
        );
    }
    let longest = format!("[^{}]: b", "a".repeat(999));
    assert_eq!(note(longest.as_bytes()), 1003);
    let longer = format!("[^{}]: b", "a".repeat(1000));
    assert_eq!(note(longer.as_bytes()), 0);
    // Each is a definition to the parser, and stops it as one does.
    for text in ["[^a b]: c\n=\nt\n=", "[^a\\]]: c\n=\nt\n="] {
        let error = parse(text, &Options::new().gfm()).expect_err("it is refused");
        assert_eq!(error.reason(), Kind::LooseUnderline, "{text:?}");
    }
}
