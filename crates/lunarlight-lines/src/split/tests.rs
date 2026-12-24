use super::*;

/// The content and the whole of each line of `text`, as text.
fn lines(text: &str, ends: Ends) -> Vec<(&str, &str)> {
    split(text, ends)
        .map(|line| (&text[line.content], &text[line.whole]))
        .collect()
}

#[test]
fn every_line_end_ends_a_line_and_crlf_is_one() {
    assert_eq!(
        lines("a\nb\r\nc\rd", Ends::All),
        [("a", "a\n"), ("b", "b\r\n"), ("c", "c\r"), ("d", "d")]
    );
    assert_eq!(
        lines("\r\r\n\n\r", Ends::All),
        [("", "\r"), ("", "\r\n"), ("", "\n"), ("", "\r"), ("", "")]
    );
}

#[test]
fn each_kind_of_line_end_ends_a_line_and_the_last_has_none() {
    let lines: Vec<_> = split("ab\ncd\r\n\r\ref", Ends::All)
        .map(|line| (line.content, line.whole.end))
        .collect();
    assert_eq!(
        lines,
        [(0..2, 3), (3..5, 7), (7..7, 8), (8..8, 9), (9..11, 11)]
    );
}

#[test]
fn a_lone_carriage_return_is_part_of_its_line_where_only_newlines_end_one() {
    assert_eq!(
        lines("a\nb\r\nc\rd", Ends::Newline),
        [("a", "a\n"), ("b", "b\r\n"), ("c\rd", "c\rd")]
    );
    assert_eq!(
        lines("\r\r\n\n\r", Ends::Newline),
        [("\r", "\r\r\n"), ("", "\n"), ("\r", "\r")]
    );
}

#[test]
fn a_text_has_one_line_more_than_it_has_line_ends() {
    for ends in [Ends::All, Ends::Newline] {
        assert_eq!(lines("", ends), [("", "")]);
        assert_eq!(lines("a", ends), [("a", "a")]);
        assert_eq!(lines("a\n", ends), [("a", "a\n"), ("", "")]);
        assert_eq!(lines("\n", ends), [("", "\n"), ("", "")]);
    }
}

#[test]
fn lines_are_numbered_from_one_and_follow_each_other() {
    let text = "é\r\n👩\rx\n";
    for ends in [Ends::All, Ends::Newline] {
        let mut next = 0;
        for (index, line) in split(text, ends).enumerate() {
            assert_eq!(line.number, index + 1);
            assert_eq!(line.whole.start, next);
            assert_eq!(line.content.start, line.whole.start);
            assert!(line.content.end <= line.whole.end);
            next = line.whole.end;
        }
        assert_eq!(next, text.len());
    }
}

#[test]
fn the_lines_stop_after_the_last() {
    let mut lines = split("a", Ends::All);
    assert!(lines.next().is_some());
    assert_eq!(lines.next(), None);
    assert_eq!(lines.next(), None);
}

#[test]
fn a_line_end_is_on_the_line_it_ends() {
    let text = "a\nb\r\nc\rd";
    let all = [1, 1, 2, 2, 2, 3, 3, 4, 4];
    let newline = [1, 1, 2, 2, 2, 3, 3, 3, 3];
    for (offset, (all, newline)) in all.into_iter().zip(newline).enumerate() {
        assert_eq!(line_of(text, Ends::All, offset), all, "{offset}");
        assert_eq!(line_of(text, Ends::Newline, offset), newline, "{offset}");
    }
}

#[test]
fn past_the_end_every_line_end_counts() {
    assert_eq!(line_of("a\nb\r\nc\rd", Ends::All, 99), 4);
    assert_eq!(line_of("a\nb\nc", Ends::Newline, 400), 3);
    assert_eq!(line_of("a\n", Ends::Newline, 2), 2);
    assert_eq!(line_of("a\n", Ends::Newline, 9), 2);
    assert_eq!(line_of("", Ends::All, 0), 1);
    assert_eq!(line_of("", Ends::All, 5), 1);
}

#[test]
fn a_byte_offset_is_on_the_line_its_newlines_put_it_on() {
    assert_eq!(line_of("a\nb\nc", Ends::Newline, 0), 1);
    assert_eq!(line_of("a\nb\nc", Ends::Newline, 2), 2);
    assert_eq!(line_of("a\nb\nc", Ends::Newline, 4), 3);
}

#[test]
fn a_byte_inside_a_character_is_on_the_character_s_line() {
    assert_eq!(line_of("a\né", Ends::All, 3), 2);
    assert_eq!(line_of("a\r👩", Ends::All, 4), 2);
    assert_eq!(line_of("a\r👩", Ends::Newline, 4), 1);
}

#[test]
fn the_debug_of_the_lines_never_shows_the_text() {
    let mut lines = split("password=hunter2\nnext", Ends::All);
    let first = format!("{lines:?}");
    assert_eq!(
        first,
        "Split { bytes: 21, ends: All, next: Some(0), number: 1 }"
    );
    lines.next();
    assert_eq!(
        format!("{lines:?}"),
        "Split { bytes: 21, ends: All, next: Some(17), number: 2 }"
    );
}

#[test]
fn every_line_end_counts_by_default() {
    assert_eq!(Ends::default(), Ends::All);
}

#[test]
fn a_text_is_written_with_the_line_end_of_its_first_line() {
    for ends in [Ends::All, Ends::Newline] {
        assert_eq!(first_end("a\nb\r\n", ends), Some(LineEnd::Lf));
        assert_eq!(first_end("a\r\nb\n", ends), Some(LineEnd::CrLf));
        assert_eq!(first_end("\n", ends), Some(LineEnd::Lf));
        assert_eq!(first_end("\r\n", ends), Some(LineEnd::CrLf));
        assert_eq!(first_end("a", ends), None);
        assert_eq!(first_end("", ends), None);
    }
}

#[test]
fn a_lone_carriage_return_is_a_text_s_line_end_only_where_it_ends_a_line() {
    assert_eq!(first_end("a\rb\n", Ends::All), Some(LineEnd::Cr));
    assert_eq!(first_end("a\rb\n", Ends::Newline), Some(LineEnd::Lf));
    assert_eq!(first_end("a\rb\r\n", Ends::All), Some(LineEnd::Cr));
    assert_eq!(first_end("a\rb\r\n", Ends::Newline), Some(LineEnd::CrLf));
    assert_eq!(first_end("a\r", Ends::All), Some(LineEnd::Cr));
    assert_eq!(first_end("a\r", Ends::Newline), None);
    // The `\r` just before the first `\n` is its line end's, whatever is
    // before that.
    assert_eq!(first_end("\r\r\n", Ends::All), Some(LineEnd::Cr));
    assert_eq!(first_end("\r\r\n", Ends::Newline), Some(LineEnd::CrLf));
}

#[test]
fn a_line_end_is_its_text_and_its_name_and_a_text_of_one_line_is_given_a_newline() {
    let said = [LineEnd::Lf, LineEnd::CrLf, LineEnd::Cr].map(|end| (end.text(), end.name()));
    assert_eq!(said, [("\n", "lf"), ("\r\n", "crlf"), ("\r", "cr")]);
    assert_eq!(LineEnd::default(), LineEnd::Lf);
}

#[test]
fn a_carriage_return_and_the_line_feed_after_it_are_one_line_end() {
    for ends in [Ends::All, Ends::Newline] {
        assert_eq!(first_end("a\r\nb", ends), Some(LineEnd::CrLf));
        assert_eq!(first_end("a\r\n", ends), Some(LineEnd::CrLf));
        // A line feed and a carriage return after it are two, the first a
        // line feed's.
        assert_eq!(first_end("a\n\rb", ends), Some(LineEnd::Lf));
    }
}

#[test]
fn a_text_with_no_line_end_shows_none_whatever_its_length() {
    for ends in [Ends::All, Ends::Newline] {
        for text in ["", "a", "ab c", "\u{2028}", "é\u{85}"] {
            assert_eq!(first_end(text, ends), None, "{text:?}");
        }
    }
}
