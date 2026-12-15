use super::*;

/// What a body of at most `most` bytes is, read in `parts`.
fn read(most: usize, parts: &[&[u8]]) -> Option<Vec<u8>> {
    let mut body = Capped::new(most);
    for part in parts {
        if body.push(part).is_err() {
            break;
        }
    }
    body.finish()
}

#[test]
fn exactly_the_most_is_a_body_and_one_more_byte_is_not() {
    assert_eq!(read(4, &[b"four"]).as_deref(), Some(&b"four"[..]));
    assert_eq!(read(4, &[b"five!"]), None);
    assert_eq!(read(4, &[b"thr"]).as_deref(), Some(&b"thr"[..]));
}

#[test]
fn a_body_is_measured_whole_and_not_by_its_parts() {
    let at_most = read(4, &[b"fo", b"", b"u", b"r"]);
    assert_eq!(at_most.as_deref(), Some(&b"four"[..]));
    assert_eq!(read(4, &[b"fo", b"ur", b"!"]), None);
    assert_eq!(read(4, &[b"fou", b"r!"]), None);
    assert_eq!(read(4, &[b"f", b"o", b"u", b"r", b"!"]), None);
}

#[test]
fn a_limit_of_nothing_takes_an_empty_body_alone() {
    assert_eq!(read(0, &[]), Some(Vec::new()));
    assert_eq!(read(0, &[b"", b""]), Some(Vec::new()));
    assert_eq!(read(0, &[b"x"]), None);
    assert_eq!(read(0, &[b"", b"x"]), None);
}

#[test]
fn no_limit_is_too_large_to_measure_against() {
    let mut body = Capped::new(usize::MAX);
    assert_eq!(body.announced(Some(u64::MAX)), Ok(()));
    assert_eq!(body.push(b"any"), Ok(()));
    assert_eq!(body.push(b"thing"), Ok(()));
    assert_eq!(body.finish().as_deref(), Some(&b"anything"[..]));
}

#[test]
fn a_piece_that_does_not_fit_is_refused_and_so_is_every_piece_after_it() {
    let mut body = Capped::new(4);
    assert_eq!(body.push(b"fo"), Ok(()));
    assert_eq!(body.push(b"ur!"), Err(TooLong::new(4)));
    // It would fit in what was left, but the body it would end has a gap.
    assert_eq!(body.push(b"u"), Err(TooLong::new(4)));
    assert_eq!(TooLong::new(4).kind(), "too_long");
    assert_eq!(body.most(), 4);
    assert_eq!(body.push(b""), Err(TooLong::new(4)));
    assert_eq!(body.announced(None), Err(TooLong::new(4)));
    assert_eq!(body.push_with(0, Vec::new), Err(TooLong::new(4)));
    assert_eq!(body.finish(), None);
}

#[test]
fn an_announced_length_over_the_most_is_refused_before_anything_is_read() {
    let announced = |most, length| {
        let mut body = Capped::new(most);
        let said = body.announced(length);
        (said, body.finish())
    };
    assert_eq!(announced(4, Some(4)), (Ok(()), Some(Vec::new())));
    assert_eq!(announced(4, Some(0)), (Ok(()), Some(Vec::new())));
    assert_eq!(announced(4, None), (Ok(()), Some(Vec::new())));
    assert_eq!(announced(4, Some(5)), (Err(TooLong::new(4)), None));
    assert_eq!(announced(4, Some(u64::MAX)), (Err(TooLong::new(4)), None));
    assert_eq!(announced(0, Some(0)), (Ok(()), Some(Vec::new())));
    assert_eq!(announced(0, Some(1)), (Err(TooLong::new(0)), None));
}

#[test]
fn an_announced_length_is_the_sender_s_word_and_the_pieces_are_measured_anyway() {
    let mut body = Capped::new(4);
    assert_eq!(body.announced(Some(2)), Ok(()));
    assert_eq!(body.push(b"fo"), Ok(()));
    assert_eq!(body.push(b"ur"), Ok(()));
    assert_eq!(body.push(b"!"), Err(TooLong::new(4)));
    assert_eq!(body.finish(), None);
}

#[test]
fn an_announcement_is_of_the_whole_body_however_much_was_read() {
    let mut body = Capped::new(4);
    assert_eq!(body.push(b"fou"), Ok(()));
    assert_eq!(body.announced(Some(4)), Ok(()));
    assert_eq!(body.push(b"r"), Ok(()));
    assert_eq!(body.finish().as_deref(), Some(&b"four"[..]));
}

#[test]
fn a_piece_held_elsewhere_is_measured_before_it_is_copied() {
    let mut copies = 0;
    let mut body = Capped::new(4);
    let mut copy = |bytes: &[u8]| {
        copies += 1;
        bytes.to_vec()
    };
    assert_eq!(body.push_with(2, || copy(b"fo")), Ok(()));
    assert_eq!(body.push_with(2, || copy(b"ur")), Ok(()));
    assert_eq!(body.push_with(1, || copy(b"!")), Err(TooLong::new(4)));
    assert_eq!(copies, 2);
    assert_eq!(body.finish(), None);

    let mut body = Capped::new(4);
    assert_eq!(body.push_with(4, || b"four".to_vec()), Ok(()));
    assert_eq!(body.finish().as_deref(), Some(&b"four"[..]));
}

#[test]
fn a_piece_longer_than_it_said_is_refused_all_the_same() {
    let mut body = Capped::new(4);
    assert_eq!(
        body.push_with(1, || b"five!".to_vec()),
        Err(TooLong::new(4))
    );
    assert_eq!(body.finish(), None);

    let mut body = Capped::new(4);
    assert_eq!(body.push_with(1, || b"four".to_vec()), Ok(()));
    assert_eq!(body.finish().as_deref(), Some(&b"four"[..]));
}

#[test]
fn its_debug_shows_the_body_by_its_length_alone() {
    let mut body = Capped::new(16);
    assert_eq!(body.push(b"secret"), Ok(()));
    assert_eq!(format!("{body:?}"), "Capped { most: 16, body: 6 bytes }");
    assert_eq!(body.push(&[0; 11]), Err(TooLong::new(16)));
    assert_eq!(
        format!("{body:?}"),
        "Capped { most: 16, body: longer than 16 bytes }"
    );
    let mut one = Capped::new(4);
    assert_eq!(one.push(b"a"), Ok(()));
    assert_eq!(format!("{one:?}"), "Capped { most: 4, body: 1 byte }");
}

#[test]
fn a_refusal_says_the_body_is_too_long_and_names_how_much_was_read() {
    let refused = TooLong::new(1_048_576);
    assert_eq!(
        refused.to_string(),
        "the body is longer than is read, which is 1048576 bytes"
    );
    assert_eq!(refused.most(), Some(1_048_576));
    let error: &dyn std::error::Error = &refused;
    assert!(error.source().is_none());
    let one = TooLong::new(1);
    assert_eq!(
        one.to_string(),
        "the body is longer than is read, which is 1 byte"
    );
    assert_eq!(one.clause().to_string(), ", which is 1 byte");
    assert_eq!(TooLong::new(0).clause().to_string(), ", which is 0 bytes");
    // A body read within no limit names none.
    let unbound = TooLong::new(usize::MAX);
    assert_eq!(unbound.most(), None);
    assert_eq!(unbound.clause().to_string(), "");
    assert_eq!(unbound.to_string(), "the body is longer than is read");
    assert_eq!(unbound.kind(), "too_long");
}

#[test]
fn a_copy_is_the_same_body() {
    let mut body = Capped::new(4);
    assert_eq!(body.push(b"fo"), Ok(()));
    let copy = body.clone();
    assert_eq!(copy, body);
    assert_eq!(body.push(b"ur"), Ok(()));
    assert_ne!(copy, body);
}

#[test]
fn the_most_of_what_may_be_too_long_is_its_limit_where_one_held() {
    assert_eq!(TooLong::most_of(Some(TooLong::new(4))), Some(4));
    assert_eq!(TooLong::most_of(Some(TooLong::new(0))), Some(0));
    assert_eq!(TooLong::most_of(Some(TooLong::new(usize::MAX))), None);
    assert_eq!(TooLong::most_of(None), None);
}
