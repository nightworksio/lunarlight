use super::*;

/// The content lines of `text`, each as text with its line, or the error.
fn lines(text: &[u8], most: usize) -> Result<Vec<(String, usize)>, Error> {
    Ok(placed(text, most)?
        .into_iter()
        .map(|(line, place)| (line, place.line()))
        .collect())
}

/// The content lines of `text`, each as text with where it starts, or the
/// error.
fn placed(text: &[u8], most: usize) -> Result<Vec<(String, Place)>, Error> {
    let mut found = Vec::new();
    joined(text, most, |line| {
        found.push((String::from_utf8(line.bytes).unwrap(), line.place));
        Ok(())
    })?;
    Ok(found)
}

#[test]
fn lines_are_folded_at_75_octets_and_never_inside_a_character() {
    let line = format!("DESCRIPTION:{}", "é".repeat(100));
    let folded = fold(&line);
    let pieces: Vec<&str> = folded.split("\r\n").collect();
    assert!(pieces.len() > 2);
    for piece in &pieces {
        assert!(piece.len() <= MOST_LINE_OCTETS);
    }
    for piece in pieces.iter().skip(1) {
        assert!(piece.starts_with(' '));
    }
    let joined: String = pieces
        .iter()
        .enumerate()
        .map(|(index, piece)| if index == 0 { *piece } else { &piece[1..] })
        .collect();
    assert_eq!(joined, line);
    assert_eq!(
        fold(&"a".repeat(100)),
        format!("{}\r\n {}", "a".repeat(75), "a".repeat(25))
    );
    assert_eq!(fold("SUMMARY:kort"), "SUMMARY:kort");
    assert_eq!(fold(&"a".repeat(75)), "a".repeat(75));
    assert_eq!(fold(""), "");
}

#[test]
fn a_character_that_would_pass_the_fold_starts_the_next_piece() {
    let folded = fold(&format!("{}😀", "a".repeat(73)));
    assert_eq!(folded, format!("{}\r\n 😀", "a".repeat(73)));
    let folded = fold(&format!("{}😀", "a".repeat(71)));
    assert_eq!(folded, format!("{}😀", "a".repeat(71)));
}

#[test]
fn a_line_ends_at_crlf_lf_or_a_lone_cr() {
    assert_eq!(
        lines(b"A:1\r\nB:2\nC:3\rD:4", 100).unwrap(),
        [
            ("A:1".to_owned(), 1),
            ("B:2".to_owned(), 2),
            ("C:3".to_owned(), 3),
            ("D:4".to_owned(), 4)
        ]
    );
    assert_eq!(lines(b"A:1\r\n", 100).unwrap(), [("A:1".to_owned(), 1)]);
}

#[test]
fn a_content_line_is_at_its_first_byte_whatever_ends_the_lines_before() {
    let at = |text: &[u8]| -> Vec<(usize, usize)> {
        placed(text, 100)
            .unwrap()
            .into_iter()
            .map(|(_, place)| (place.offset(), place.line()))
            .collect()
    };
    assert_eq!(
        at(b"A:1\r\nB:2\nC:3\rD:4"),
        [(0, 1), (5, 2), (9, 3), (13, 4)]
    );
    // A fold is part of the line it continues, which starts before it.
    assert_eq!(at(b"A:ab\r\n c\r\n\t d\nB:e"), [(0, 1), (14, 4)]);
    // Empty lines are passed over and counted, as is a byte order mark.
    assert_eq!(at(b"\xEF\xBB\xBFA:1\r\n\r\n\r\nB:2"), [(3, 1), (12, 4)]);
    // A mark anywhere else is a byte of its line.
    assert_eq!(at(b"A:1\n\xEF\xBB\xBFB:2"), [(0, 1), (4, 2)]);
}

#[test]
fn a_fold_joins_the_line_before_without_its_first_blank() {
    assert_eq!(
        lines(b"A:ab\r\n c\r\n\t d\nB:e", 100).unwrap(),
        [("A:abc d".to_owned(), 1), ("B:e".to_owned(), 4)]
    );
}

#[test]
fn a_character_cut_by_a_fold_is_whole_once_joined() {
    assert_eq!(
        lines(b"A:\xC3\r\n \xA9", 100).unwrap(),
        [("A:\u{e9}".to_owned(), 1)]
    );
}

#[test]
fn empty_lines_and_a_byte_order_mark_are_passed_over() {
    assert_eq!(
        lines(b"\xEF\xBB\xBFA:1\r\n\r\n\r\nB:2\r\n\r\n", 100).unwrap(),
        [("A:1".to_owned(), 1), ("B:2".to_owned(), 4)]
    );
    assert_eq!(lines(b"", 100).unwrap(), []);
    assert_eq!(
        lines(b"  \r\n\t\r\nA:1", 100).unwrap(),
        [("A:1".to_owned(), 3)]
    );
}

#[test]
fn a_fold_before_any_line_is_refused() {
    let error = lines(b"A:1\r\n\r\n x", 100).unwrap_err();
    assert_eq!(
        (error.kind(), error.place()),
        ("syntax", Some(Place::at(7, 3)))
    );
    let error = lines(b"\xEF\xBB\xBF x", 100).unwrap_err();
    assert_eq!(
        (error.kind(), error.place()),
        ("syntax", Some(Place::at(3, 1)))
    );
}

#[test]
fn a_line_past_its_bound_is_refused_on_the_line_it_starts_on() {
    assert_eq!(lines(b"A:12", 4).unwrap(), [("A:12".to_owned(), 1)]);
    let error = lines(b"B:1\r\nA:123", 4).unwrap_err();
    assert_eq!(error.reason(), Kind::LineTooLong { most: 4 });
    assert_eq!(error.place(), Some(Place::at(5, 2)));
    let error = lines(b"B:1\nA:1\r\n 2\r\n 3", 4).unwrap_err();
    assert_eq!(error.place(), Some(Place::at(4, 2)));
    assert_eq!(lines(b"A:1\r\n 2", 4).unwrap(), [("A:12".to_owned(), 1)]);
}

#[test]
fn what_each_line_answers_stops_the_reading() {
    let mut seen = 0;
    let error = joined(b"A:1\r\nB:2\r\nC:3", 100, |_| {
        seen += 1;
        Err(Error::on(Kind::Syntax, Place::at(40, 9)))
    })
    .unwrap_err();
    assert_eq!((seen, error.line()), (1, Some(9)));
}
