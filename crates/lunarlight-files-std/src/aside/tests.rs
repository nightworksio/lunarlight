use super::{Misplaced, joined, person, stand_in};

#[test]
fn a_name_that_is_no_text_is_read_as_one_that_is_as_long() {
    for (segment, text) in [
        (&b"caf\xe9"[..], "caf_"),
        (b"\xff\xfe.txt", "__.txt"),
        (b"a\xe2\x82", "a__"),
        ("caf\u{e9}".as_bytes(), "caf\u{e9}"),
        (b"", ""),
    ] {
        assert_eq!(stand_in(segment), text);
        assert_eq!(stand_in(segment).len(), segment.len());
    }
}

#[test]
fn an_owner_is_a_number_the_platform_has_and_not_the_one_that_is_nobody() {
    assert_eq!(person(0), Some(0));
    assert_eq!(person(4_294_967_294), Some(4_294_967_294));
    assert_eq!(person(4_294_967_295), None);
    assert_eq!(person(1 << 32), None);
}

#[test]
fn a_path_goes_on_after_a_slash_and_a_refusal_is_told_from_the_inside_out() {
    assert_eq!(joined(b"", b"a"), b"a");
    assert_eq!(joined(b"a/b", b"c"), b"a/b/c");
    let misplaced = Misplaced::taken().under("c").under("b");
    assert_eq!(misplaced.at, ["c", "b"]);
    assert_eq!(misplaced.why, None);
}
