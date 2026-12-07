use super::*;
use crate::split::line_of;

const UNITS: [Unit; 3] = [Unit::Byte, Unit::Char, Unit::Utf16];
const ENDS: [Ends; 2] = [Ends::All, Ends::Newline];

/// The position of `offset` worked out the slow way: the line from every
/// line end before it, and the column by counting the line's text before
/// it in `unit`.
fn slowly(text: &str, ends: Ends, offset: usize, unit: Unit) -> Option<Position> {
    let before = text.get(..offset);
    if unit != Unit::Byte {
        before?;
    }
    let line = split(text, ends)
        .find(|line| line.whole.contains(&offset) || line.content.end == line.whole.end)?;
    let bytes = &text.as_bytes()[line.whole.start..offset];
    let column = match unit {
        Unit::Byte => bytes.len(),
        Unit::Char => std::str::from_utf8(bytes).ok()?.chars().count(),
        Unit::Utf16 => std::str::from_utf8(bytes).ok()?.encode_utf16().count(),
    };
    Some(Position::new(line.number, column.saturating_add(1)))
}

/// Texts whose lines and characters fall across the steps every way.
fn texts() -> Vec<String> {
    let mut texts: Vec<String> = [
        "",
        "a",
        "\n",
        "\r",
        "\r\n",
        "ab\ncd\n\nef",
        "a\nb\r\nc\rd",
        "\r\r\n\n\r",
        "é👩x\r\né\u{1f469}\n€",
    ]
    .map(String::from)
    .into();
    texts.push("éàüïöç\n".repeat(40));
    texts.push("x".repeat(64));
    texts.push("x".repeat(65));
    texts.push(format!("{}👩{}", "x".repeat(62), "y\r".repeat(40)));
    texts.push("👩é\r\n".repeat(30));
    texts
}

#[test]
fn every_offset_has_the_position_counted_the_slow_way() {
    for text in texts() {
        for ends in ENDS {
            let lines = Lines::with_ends(&text, ends);
            for offset in 0..=text.len() {
                for unit in UNITS {
                    let expected = slowly(&text, ends, offset, unit);
                    let found = lines.position(offset, unit);
                    assert_eq!(found.ok(), expected, "{text:?} {ends:?} {offset} {unit:?}");
                }
            }
        }
    }
}

#[test]
fn every_position_leads_back_to_its_offset() {
    for text in texts() {
        for ends in ENDS {
            let lines = Lines::with_ends(&text, ends);
            for offset in 0..=text.len() {
                for unit in UNITS {
                    if let Ok(position) = lines.position(offset, unit) {
                        assert_eq!(
                            lines.offset(position, unit),
                            Ok(offset),
                            "{text:?} {ends:?} {position} {unit:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn every_offset_is_on_the_line_the_lines_put_it_on() {
    for text in texts() {
        for ends in ENDS {
            let lines = Lines::with_ends(&text, ends);
            assert_eq!(lines.count(), split(&text, ends).count());
            for offset in 0..=text.len() + 2 {
                assert_eq!(lines.line_of(offset), line_of(&text, ends, offset));
            }
            for line in split(&text, ends) {
                assert_eq!(lines.line(line.number), Some(line));
            }
        }
    }
}

#[test]
fn lines_and_columns_start_at_one() {
    let lines = Lines::with_ends("ab\ncd\n\nef", Ends::Newline);
    let at = |offset| {
        lines
            .position(offset, Unit::Char)
            .map(|at| (at.line, at.column))
    };
    assert_eq!(at(0), Ok((1, 1)));
    assert_eq!(at(1), Ok((1, 2)));
    assert_eq!(at(2), Ok((1, 3)));
    assert_eq!(at(3), Ok((2, 1)));
    assert_eq!(at(8), Ok((4, 2)));
    let crlf = Lines::with_ends("ab\r\ncd", Ends::Newline);
    assert_eq!(crlf.position(5, Unit::Char), Ok(Position::new(2, 2)));
}

#[test]
fn a_column_counts_its_unit() {
    let lines = Lines::new("éé\né\u{1f469}x");
    let x = lines.text().len() - 1;
    assert_eq!(lines.position(x, Unit::Char), Ok(Position::new(2, 3)));
    assert_eq!(lines.position(x, Unit::Utf16), Ok(Position::new(2, 4)));
    assert_eq!(lines.position(x, Unit::Byte), Ok(Position::new(2, 7)));
}

#[test]
fn a_column_is_right_wherever_it_falls_among_the_steps() {
    // Two bytes to a character and seven characters to a line, so lines
    // and characters both fall across the steps.
    let text = "éàüïöç\n".repeat(40);
    let lines = Lines::new(&text);
    for (nth, (start, _)) in text.char_indices().enumerate() {
        let expected = Position::new(nth / 7 + 1, nth % 7 + 1);
        assert_eq!(lines.position(start, Unit::Char), Ok(expected));
        assert_eq!(lines.offset(expected, Unit::Char), Ok(start));
    }
}

#[test]
fn the_end_of_a_text_has_a_position_at_any_length() {
    for length in [0, 1, 63, 64, 65, 128] {
        let text = "x".repeat(length);
        let lines = Lines::new(&text);
        for unit in UNITS {
            assert_eq!(
                lines.position(length, unit),
                Ok(Position::new(1, length + 1))
            );
            assert_eq!(lines.offset(Position::new(1, length + 1), unit), Ok(length));
        }
    }
}

#[test]
fn an_offset_past_the_end_has_no_position_and_is_on_the_last_line() {
    let lines = Lines::new("ab\ncd");
    let past = Error::PastEnd {
        offset: 6,
        length: 5,
    };
    for unit in UNITS {
        assert_eq!(lines.position(6, unit), Err(past));
    }
    assert_eq!(lines.line_of(6), 2);
    assert_eq!(lines.line_of(usize::MAX), 2);
}

#[test]
fn an_offset_inside_a_character_has_a_column_in_bytes_alone() {
    let lines = Lines::new("a\né👩");
    for (offset, start) in [(3, 2), (5, 4), (6, 4), (7, 4)] {
        let inside = Err(Error::InsideCharacter { start });
        assert_eq!(lines.position(offset, Unit::Char), inside);
        assert_eq!(lines.position(offset, Unit::Utf16), inside);
        let column = offset - 1;
        assert_eq!(
            lines.position(offset, Unit::Byte),
            Ok(Position::new(2, column))
        );
        assert_eq!(
            lines.offset(Position::new(2, column), Unit::Byte),
            Ok(offset)
        );
    }
}

#[test]
fn no_column_falls_between_the_halves_of_a_surrogate_pair() {
    let lines = Lines::new("a👩b");
    assert_eq!(lines.offset(Position::new(1, 2), Unit::Utf16), Ok(1));
    assert_eq!(
        lines.offset(Position::new(1, 3), Unit::Utf16),
        Err(Error::InsideCharacter { start: 1 })
    );
    assert_eq!(lines.offset(Position::new(1, 4), Unit::Utf16), Ok(5));
    assert_eq!(lines.offset(Position::new(1, 3), Unit::Char), Ok(5));
}

#[test]
fn a_line_the_text_does_not_have_is_refused() {
    let lines = Lines::new("a\nb");
    for line in [0, 3, usize::MAX] {
        for unit in UNITS {
            assert_eq!(
                lines.offset(Position::new(line, 1), unit),
                Err(Error::NoLine { line, lines: 2 })
            );
        }
        assert_eq!(lines.line(line), None);
    }
}

#[test]
fn a_column_its_line_does_not_have_is_refused() {
    let lines = Lines::new("ab\r\ncd");
    for unit in UNITS {
        let refused = |line, column| {
            assert_eq!(
                lines.offset(Position::new(line, column), unit),
                Err(Error::NoColumn { line, column }),
                "{line}:{column} {unit:?}"
            );
        };
        refused(1, 0);
        refused(1, 5);
        refused(2, 4);
        refused(2, usize::MAX);
        // The columns of a line run through its line end.
        assert_eq!(lines.offset(Position::new(1, 3), unit), Ok(2));
        assert_eq!(lines.offset(Position::new(1, 4), unit), Ok(3));
        assert_eq!(lines.offset(Position::new(2, 3), unit), Ok(6));
    }
}

#[test]
fn a_column_far_along_a_long_line_is_found() {
    let text = format!("{}\n{}", "é".repeat(500), "👩".repeat(500));
    let lines = Lines::new(&text);
    assert_eq!(lines.offset(Position::new(1, 400), Unit::Char), Ok(798));
    assert_eq!(
        lines.offset(Position::new(2, 801), Unit::Utf16),
        Ok(1001 + 1600)
    );
    assert_eq!(
        lines.offset(Position::new(2, 802), Unit::Utf16),
        Err(Error::InsideCharacter { start: 1001 + 1600 })
    );
    assert_eq!(
        lines.offset(Position::new(2, 1002), Unit::Utf16),
        Err(Error::NoColumn {
            line: 2,
            column: 1002
        })
    );
    assert_eq!(
        lines.offset(Position::new(2, 1001), Unit::Utf16),
        Ok(text.len())
    );
}

#[test]
fn a_line_has_its_bytes_with_and_without_its_line_end() {
    let lines = Lines::new("a\nb\r\nc\rd");
    let line = lines.line(2);
    assert_eq!(line.as_ref().map(|line| line.number), Some(2));
    assert_eq!(line.as_ref().map(|line| line.content.clone()), Some(2..3));
    assert_eq!(line.map(|line| line.whole), Some(2..5));
    assert_eq!(lines.line(4).map(|line| line.whole), Some(7..8));
    let newline = Lines::with_ends("a\rb", Ends::Newline);
    assert_eq!(newline.line(1).map(|line| line.content), Some(0..3));
}

#[test]
fn the_lines_know_their_text_and_their_line_ends() {
    let lines = Lines::with_ends("a\rb", Ends::Newline);
    assert_eq!(lines.text(), "a\rb");
    assert_eq!(lines.ends(), Ends::Newline);
    assert_eq!(lines.count(), 1);
    assert_eq!(Lines::new("a\rb").ends(), Ends::All);
    assert_eq!(Lines::new("a\rb").count(), 2);
}

#[test]
fn the_debug_of_the_lines_never_shows_the_text() {
    let lines = Lines::new("password=hunter2\nnext");
    assert_eq!(
        format!("{lines:?}"),
        "Lines { lines: 2, bytes: 21, ends: All, .. }"
    );
}
