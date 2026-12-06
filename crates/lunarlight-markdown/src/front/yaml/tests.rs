use super::*;

/// What `bare` leaves of all of `written`.
fn left(written: &str) -> &str {
    let at = bare(written, 0..written.len());
    written.get(at).expect("it is in the text")
}

#[test]
fn a_scalar_s_text_starts_after_its_anchor_its_tag_and_its_comments() {
    for (written, text) in [
        ("Kelp", "Kelp"),
        ("&anchor Kelp", "Kelp"),
        ("!!str Kelp", "Kelp"),
        ("&anchor\t!local  Kelp", "Kelp"),
        ("!tag # a note\n  # another\r  'q'", "'q'"),
        ("&anchor", ""),
        ("&anchor  ", ""),
        ("# a note", ""),
        ("", ""),
    ] {
        assert_eq!(left(written), text, "{written:?}");
    }
}

#[test]
fn white_space_other_than_yaml_s_own_is_part_of_what_it_is_in() {
    // A no-break space starts a value, and an ideographic space is part of
    // an anchor's name.
    assert_eq!(left("\u{a0}Kelp"), "\u{a0}Kelp");
    assert_eq!(left("&a\u{3000}b Kelp"), "Kelp");
    assert_eq!(left("&a \u{3000}Kelp"), "\u{3000}Kelp");
}

#[test]
fn an_empty_value_is_placed_after_its_colon_and_any_other_range_is_kept() {
    assert_eq!(bare("a:", 1..1), 2..2);
    assert_eq!(bare("a: b", 3..4), 3..4);
    assert_eq!(bare("a: &x b", 3..7), 6..7);
}

#[test]
fn a_block_is_indented_as_its_first_line_that_holds_more_than_spaces() {
    let block = |written: &str, style| match layout(written, &(0..written.len()), style) {
        Layout::Block {
            head,
            indent,
            end,
            newline,
        } => (head, indent, end, newline),
        other => panic!("{other:?} is no block"),
    };
    let four = |end: &str, newline| ("|".to_owned(), "    ".to_owned(), end.to_owned(), newline);
    assert_eq!(block("|\n    a\n", ScalarStyle::Literal), four("\n", "\n"));
    assert_eq!(
        block("|\n  \n\n    a", ScalarStyle::Literal),
        four("", "\n")
    );
    assert_eq!(
        block("|\r\n    a\r\n", ScalarStyle::Literal),
        four("\r\n", "\r\n")
    );
    // A tab is no indent, but what the line holds.
    assert_eq!(block(">-\n  \ta", ScalarStyle::Folded).1, "  ");
    // A block with no line yet is indented two spaces.
    assert_eq!(block("|", ScalarStyle::Literal).1, "  ");
    for (style, written) in [
        (ScalarStyle::Plain, Style::Plain),
        (ScalarStyle::SingleQuoted, Style::Single),
        (ScalarStyle::DoubleQuoted, Style::Double),
    ] {
        assert_eq!(layout("a", &(0..1), style), Layout::Inline(written));
    }
}
