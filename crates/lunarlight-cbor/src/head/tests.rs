use super::*;

fn head(bytes: &[u8]) -> Result<Head, Error> {
    Head::read(bytes, 0)
}

fn refused(bytes: &[u8]) -> Option<(&'static str, Option<usize>)> {
    let read = Head::read(bytes, 0).and_then(|head| head.check(0).map(|()| head));
    read.err().map(|error| (error.kind(), error.position()))
}

#[test]
fn a_head_carries_its_number_in_the_bytes_its_information_says() {
    let read =
        |bytes: &[u8]| head(bytes).map(|head| (head.major, head.info, head.argument, head.end));
    assert_eq!(read(&[0x17]), Ok((0, 23, 23, 1)));
    assert_eq!(read(&[0x38, 0x18]), Ok((1, 24, 24, 2)));
    assert_eq!(read(&[0x59, 0x01, 0x00]), Ok((2, 25, 256, 3)));
    assert_eq!(
        read(&[0x7a, 0x00, 0x01, 0x00, 0x00]),
        Ok((3, 26, 0x1_0000, 5))
    );
    assert_eq!(
        read(&[0x1b, 1, 0, 0, 0, 0, 0, 0, 0]),
        Ok((0, 27, 1 << 56, 9))
    );
}

#[test]
fn a_head_read_further_in_ends_further_in() {
    assert_eq!(
        Head::read(&[0, 0, 0x18, 0x20], 2).map(|head| head.end),
        Ok(4)
    );
}

#[test]
fn a_head_the_bytes_end_inside_is_truncated_where_it_begins() {
    assert_eq!(refused(&[]), Some(("truncated", Some(0))));
    assert_eq!(refused(&[0x18]), Some(("truncated", Some(0))));
    assert_eq!(refused(&[0x19, 1]), Some(("truncated", Some(0))));
    assert_eq!(refused(&[0x1a, 1, 2, 3]), Some(("truncated", Some(0))));
    assert_eq!(
        refused(&[0x1b, 1, 2, 3, 4, 5, 6, 7]),
        Some(("truncated", Some(0)))
    );
    assert_eq!(
        Head::read(&[0, 0x18], 1).map_err(|error| error.position()),
        Err(Some(1))
    );
}

#[test]
fn reserved_and_indefinite_information_is_refused_for_every_major_type() {
    for major in 0..8_u8 {
        let first = major << 5;
        for info in 28..=30 {
            assert_eq!(refused(&[first | info]), Some(("reserved", Some(0))));
        }
        assert_eq!(refused(&[first | 31]), Some(("indefinite", Some(0))));
    }
}

#[test]
fn a_number_in_more_bytes_than_it_needs_is_a_second_spelling() {
    assert_eq!(refused(&[0x18, 23]), Some(("not_minimal", Some(0))));
    assert_eq!(refused(&[0x18, 24]), None);
    assert_eq!(refused(&[0x19, 0, 0xff]), Some(("not_minimal", Some(0))));
    assert_eq!(refused(&[0x19, 1, 0]), None);
    assert_eq!(
        refused(&[0x1a, 0, 0, 0xff, 0xff]),
        Some(("not_minimal", Some(0)))
    );
    assert_eq!(refused(&[0x1a, 0, 1, 0, 0]), None);
    assert_eq!(
        refused(&[0x1b, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff]),
        Some(("not_minimal", Some(0)))
    );
    assert_eq!(refused(&[0x1b, 0, 0, 0, 1, 0, 0, 0, 0]), None);
    assert_eq!(refused(&[0x58, 0x01, 0]), Some(("not_minimal", Some(0))));
}

#[test]
fn of_major_type_seven_only_false_true_and_null_are_read() {
    for read in [0xf4, 0xf5, 0xf6] {
        assert_eq!(refused(&[read]), None);
    }
    for simple in [0xe0, 0xf3, 0xf7] {
        assert_eq!(refused(&[simple]), Some(("simple", Some(0))));
    }
    assert_eq!(refused(&[0xf8, 0x20]), Some(("simple", Some(0))));
    assert_eq!(refused(&[0xf8, 0x10]), Some(("simple", Some(0))));
    assert_eq!(refused(&[0xf9, 0x3c, 0x00]), Some(("float", Some(0))));
    assert_eq!(refused(&[0xfa, 0, 0, 0, 0]), Some(("float", Some(0))));
    assert_eq!(
        refused(&[0xfb, 0, 0, 0, 0, 0, 0, 0, 0]),
        Some(("float", Some(0)))
    );
}

#[test]
fn a_tag_is_refused_once_its_head_is_minimal() {
    assert_eq!(refused(&[0xc1]), Some(("tag", Some(0))));
    assert_eq!(refused(&[0xd8, 0x20]), Some(("tag", Some(0))));
    assert_eq!(refused(&[0xd8, 0x01]), Some(("not_minimal", Some(0))));
}
