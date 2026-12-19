use super::*;
use crate::{Kind, parse};

fn mdx() -> Options {
    Options::new().gfm().mdx()
}

/// The closing `#`s of each heading of `text` that may hold an element,
/// read as MDX with GitHub's additions.
fn found(text: &str) -> Vec<&str> {
    let closed = closings(text, &mdx()).expect("it is read");
    closed
        .into_iter()
        .map(|sequence| text.get(sequence).unwrap_or_default())
        .collect()
}

/// Asserts that `parse` refuses `text`, read as MDX with GitHub's
/// additions, as an element left open at `at`.
fn refused(text: &str, at: usize) {
    let error = parse(text, &mdx()).expect_err(text);
    assert_eq!(
        (error.reason(), error.at(), error.rule()),
        (Kind::Syntax, at, Some("end-tag-mismatch")),
        "{text:?}"
    );
}

/// Asserts that `closings` refuses `text`, as an element left open in the
/// text of a heading with an underline, at `at`, and `parse` with it.
fn underlined(text: &str, at: usize) {
    let error = closings(text, &mdx()).expect_err(text);
    assert_eq!(
        (error.reason(), error.at(), error.rule()),
        (Kind::Syntax, at, Some("end-tag-mismatch")),
        "{text:?}"
    );
    refused(text, at);
}

#[test]
fn a_line_of_text_that_is_ruled_is_not_an_underline() {
    // The first `--` starts the paragraph the second underlines, so the
    // heading's text is both lines before the second.
    underlined("--\n[^a b]: <div>\n--", 16);
    underlined("==\n<X>a\n==\n", 7);
    underlined("> --\n> <X>a\n> --\n", 11);
}

#[test]
fn a_line_read_on_into_a_container_after_an_underline_stays_there() {
    // `b <X>` continues no container, and is read on into the list item
    // after the underline, where `--` cannot underline it, as it is lazy.
    let text = "- a <Y/>\n  --\nb <X>\n--";
    assert!(closings(text, &mdx()).is_ok());
    let error = parse(text, &mdx()).expect_err(text);
    assert_eq!((error.reason(), error.at()), (Kind::Syntax, 19));
    // Within the item, `--` underlines it.
    underlined("- a <Y/>\n  --\nb <X>\n  --", 19);
    underlined("> a <Y/>\n> --\nb <X\n> c>\n> --", 23);
    underlined("`a`\r\n-\t< \r\n\t -\n-<X> -|\n  --", 22);
}

#[test]
fn a_line_of_a_heading_s_text_is_read_as_its_container_reads_it() {
    // A lazy line of `-` or `=`, or one that could be a table's delimiter
    // row, is a line of the paragraph, and is read as one on its own.
    underlined("> a <X>\n--\n> --\n", 10);
    underlined("> a <X b=\"|\">\n-|\n> --\n", 16);
    underlined("> a <X>\n> b\n=\n> ==\n", 13);
    // Nor is a line that starts an import, which a paragraph of a
    // container may start with.
    underlined("- import <X>\n  --\n", 12);
}

#[test]
fn a_hash_that_opens_a_heading_does_not_close_one() {
    // `- #` is an empty heading in an item; read as text, the `#` would
    // leave a `-` that underlines the paragraph before it.
    assert_eq!(found("<a b\n> ~~~\n- #"), Vec::<&str>::new());
    assert!(parse("<a b\n> ~~~\n- #", &mdx()).is_err());
    assert_eq!(found("# #\n- # <X>\n- # <X> #\n"), ["#"]);
    refused("- # <X> #\n", 9);
}

#[test]
fn each_closed_heading_with_a_tag_in_it_has_its_sequence_found() {
    let text = "# a #\n\nb <X/>\n===\n\n## <Z> ##\t\n\n> ### <Y/> #\n\nd\n-\n";
    assert_eq!(found(text), ["##", "#"]);
}

#[test]
fn an_escaped_or_unspaced_hash_closes_nothing() {
    for text in ["# a <X>\\#\n", "# a <X>#\n", "# <X>\n", "#\t<X>\t\n"] {
        assert_eq!(found(text), Vec::<&str>::new(), "{text:?}");
    }
    assert_eq!(closing("#"), None);
    assert_eq!(closing("# #"), Some(2..3));
    assert_eq!(closing("  ##\t## \t"), Some(5..7));
    assert_eq!(closing("# a\\#"), None);
}

#[test]
fn a_heading_is_read_with_its_closing_hashes_as_text() {
    assert_eq!(unheaded("é#a#", &[]), "é#a#");
    let text = "# a <X> # #\nb <X/>\n--\n";
    let closed = closings(text, &mdx()).expect("it is read");
    assert_eq!(unheaded(text, &closed), "# a <X> # x\nb <X/>\n--\n");
    // Read blank, the last `#` of its text would close the heading.
    refused("# a <X> # #", 11);
    refused("# a <X> ## a ##  #", 18);
}

#[test]
fn a_closed_element_in_a_heading_is_read() {
    for text in [
        "# <X>a</X> #\n",
        "<X>a</X>\n===\n",
        "--\n[^a b]: <div/>\n--",
        "- # <X/> #\n",
        "a <X>b</X>\n-\n",
        "> a <X\n>    c>  b</X>\n> --\n",
        "- a <Y/>\n  --\nb <X/>\n  --",
    ] {
        assert!(parse(text, &mdx()).is_ok(), "{text:?}");
    }
}

#[test]
fn only_a_text_with_a_line_that_could_end_a_heading_is_parsed() {
    for text in ["# a #", "===", "> --- ", "  =\r\n", "\t--\t", "b #"] {
        assert!(could_end(text), "{text:?}");
    }
    for text in ["a\nb", "b\\#", "# c#", "#", "- =", "=-", ""] {
        assert!(!could_end(text), "{text:?}");
    }
    // Not parsed, the text is not refused here, however it would be read.
    let read = closings("<X>\n{", &mdx()).map_err(|error| error.reason());
    assert_eq!(read, Ok(vec![]));
}

#[test]
fn the_parses_are_refused_as_the_document_is() {
    let error = closings("{\n--", &mdx()).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::Syntax);
    let error = closings("1. ~~~\n-", &mdx()).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::OpenBlock);
    // A heading's text the parser refuses is refused where it ends.
    let error = closings("a <X> {\nb\n--", &mdx()).expect_err("it is refused");
    assert_eq!((error.reason(), error.at()), (Kind::Syntax, 9));
}
