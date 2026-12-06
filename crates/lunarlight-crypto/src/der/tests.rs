use super::*;

#[test]
fn a_length_is_short_below_128_bytes_and_long_from_there() {
    let value = |length: usize| write(SEQUENCE, &[&vec![7; length]]);
    assert_eq!(*value(0), [SEQUENCE, 0]);
    assert_eq!(value(127)[..2], [SEQUENCE, 127]);
    assert_eq!(value(128)[..3], [SEQUENCE, 0x81, 0x80]);
    assert_eq!(value(255)[..3], [SEQUENCE, 0x81, 0xff]);
    assert_eq!(value(256)[..4], [SEQUENCE, 0x82, 0x01, 0x00]);
    assert_eq!(value(65_536)[..5], [SEQUENCE, 0x83, 0x01, 0x00, 0x00]);
    assert_eq!(value(300).len(), 304);
}

#[test]
fn an_element_is_written_into_a_buffer_of_exactly_its_size() {
    for length in [0, 1, 127, 128, 255, 256, 65_535, 65_536] {
        let parts = [vec![1; length / 2], vec![2; length - length / 2]];
        let written = write(OCTET_STRING, &[&parts[0], &parts[1]]);
        assert_eq!(written.capacity(), written.len(), "{length}");
        assert_eq!(header(OCTET_STRING, length).len(), written.len() - length);
        assert_eq!(
            &written[written.len() - length..],
            [&parts[0][..], &parts[1]].concat()
        );
    }
}

#[test]
fn an_integer_is_positive_and_as_short_as_it_can_be() {
    assert_eq!(
        *integer(&[0x00, 0x80, 0x01]),
        [INTEGER, 3, 0x00, 0x80, 0x01]
    );
    assert_eq!(*integer(&[0x00, 0x00, 0x7f]), [INTEGER, 1, 0x7f]);
    assert_eq!(
        *integer(&[0x01, 0x00, 0x01]),
        [INTEGER, 3, 0x01, 0x00, 0x01]
    );
    assert_eq!(*integer(&[0xff]), [INTEGER, 2, 0x00, 0xff]);
    assert_eq!(*integer(&[]), [INTEGER, 1, 0x00]);
    assert_eq!(*integer(&[0, 0]), [INTEGER, 1, 0x00]);
}

#[test]
fn an_element_is_read_with_its_tag_and_its_content() {
    let mut reader = Reader::new(&[0x02, 0x01, 0x05, 0x04, 0x00, 0x30, 0x81, 0x80]);
    assert_eq!(reader.peek(), Some(INTEGER));
    assert_eq!(reader.any(), Some((INTEGER, &[0x05][..])));
    assert_eq!(reader.any(), Some((OCTET_STRING, &[][..])));
    assert!(!reader.is_empty());
    assert_eq!(reader.any(), None, "a length past the end");
    let long: Vec<u8> = [&[0x30, 0x81, 0x80][..], &[9; 0x80]].concat();
    let mut reader = Reader::new(&long);
    assert_eq!(reader.any(), Some((SEQUENCE, &[9; 0x80][..])));
    assert!(reader.is_empty());
    assert_eq!(reader.end(), Some(()));
    assert_eq!(reader.peek(), None);
    assert_eq!(reader.any(), None);
}

#[test]
fn a_length_in_two_three_and_four_bytes_is_read() {
    for (head, length) in [
        (vec![0x04, 0x82, 0x01, 0x00], 0x100),
        (vec![0x04, 0x83, 0x01, 0x00, 0x00], 0x1_0000),
        (vec![0x04, 0x84, 0x01, 0x00, 0x00, 0x00], 0x100_0000),
    ] {
        let der = [head, vec![3; length]].concat();
        let mut reader = Reader::new(&der);
        assert_eq!(reader.element(OCTET_STRING).map(<[u8]>::len), Some(length));
        assert!(reader.is_empty());
    }
}

#[test]
fn every_second_spelling_of_an_element_is_refused() {
    for der in [
        &[0x1f, 0x01, 0x00][..],
        &[0x3f, 0x81, 0x01, 0x00],
        &[0x04, 0x80, 0x00, 0x00],
        &[0x04, 0x81, 0x7f],
        &[0x04, 0x82, 0x00, 0x80],
        &[0x04, 0x85, 0x01, 0x00, 0x00, 0x00, 0x00],
        &[0x04, 0x82, 0x01],
        &[0x04, 0x01],
        &[0x04],
        &[],
    ] {
        assert_eq!(Reader::new(der).any(), None, "{der:02x?}");
    }
}

#[test]
fn an_element_of_another_tag_is_left_where_it_is() {
    let mut reader = Reader::new(&[0x02, 0x01, 0x05]);
    assert_eq!(reader.element(SEQUENCE), None);
    assert_eq!(reader.optional(SEQUENCE), None);
    assert_eq!(reader.end(), None);
    assert_eq!(reader.optional(INTEGER), Some(&[0x05][..]));
    assert_eq!(reader.end(), Some(()));
    assert_eq!(reader.optional(INTEGER), None);
}

#[test]
fn an_optional_element_that_cannot_be_read_is_left_for_the_end_to_refuse() {
    let mut reader = Reader::new(&[0x05, 0x02, 0x00]);
    assert_eq!(reader.optional(NULL), None);
    assert_eq!(reader.peek(), Some(NULL));
    assert_eq!(reader.end(), None);
}

#[test]
fn an_unsigned_integer_is_read_without_the_zero_that_keeps_it_positive() {
    let read = |content: &[u8]| {
        let der = [
            &[INTEGER, u8::try_from(content.len()).unwrap()][..],
            content,
        ]
        .concat();
        Reader::new(&der).unsigned().map(<[u8]>::to_vec)
    };
    assert_eq!(read(&[0x7f]), Some(vec![0x7f]));
    assert_eq!(read(&[0x01, 0x00]), Some(vec![0x01, 0x00]));
    assert_eq!(read(&[0x00, 0x80]), Some(vec![0x80]));
    assert_eq!(read(&[0x00]), Some(vec![]));
    assert_eq!(read(&[0x80]), None, "negative");
    assert_eq!(read(&[0xff, 0x00]), None, "negative");
    assert_eq!(read(&[0x00, 0x7f]), None, "a zero it does not need");
    assert_eq!(read(&[0x00, 0x00]), None, "a zero it does not need");
    assert_eq!(read(&[]), None);
    assert_eq!(
        Reader::new(&[0x04, 0x01, 0x01]).unsigned(),
        None,
        "not an integer"
    );
}

#[test]
fn a_version_is_one_small_integer() {
    let version = |der: &[u8]| Reader::new(der).version();
    assert_eq!(version(&[INTEGER, 1, 0]), Some(0));
    assert_eq!(version(&[INTEGER, 1, 1]), Some(1));
    assert_eq!(version(&[INTEGER, 1, 0x7f]), Some(0x7f));
    assert_eq!(version(&[INTEGER, 1, 0x80]), None);
    assert_eq!(version(&[INTEGER, 2, 0, 1]), None);
    assert_eq!(version(&[INTEGER, 0]), None);
    assert_eq!(version(&[OCTET_STRING, 1, 0]), None);
}

#[test]
fn a_whole_element_has_nothing_after_it() {
    assert_eq!(whole(&[0x30, 0x01, 0x07], SEQUENCE), Some(&[0x07][..]));
    assert_eq!(whole(&[0x30, 0x01, 0x07, 0x00], SEQUENCE), None);
    assert_eq!(whole(&[0x30, 0x01, 0x07], OCTET_STRING), None);
    assert_eq!(whole(&[], SEQUENCE), None);
}

#[test]
fn a_key_s_bit_string_has_no_unused_bits() {
    assert_eq!(bits(&[0, 1, 2]), Some(&[1, 2][..]));
    assert_eq!(bits(&[0]), Some(&[][..]));
    assert_eq!(bits(&[1, 1, 2]), None);
    assert_eq!(bits(&[]), None);
}
