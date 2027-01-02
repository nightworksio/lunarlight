use super::*;

#[test]
fn a_length_is_short_below_128_bytes_and_long_from_there() {
    let value = |length: usize| write(SEQUENCE, &[&vec![7; length]]);
    assert_eq!(*value(0), [0x30, 0]);
    assert_eq!(value(127)[..2], [0x30, 127]);
    assert_eq!(value(128)[..3], [0x30, 0x81, 0x80]);
    assert_eq!(value(255)[..3], [0x30, 0x81, 0xff]);
    assert_eq!(value(256)[..4], [0x30, 0x82, 0x01, 0x00]);
    assert_eq!(value(65_536)[..5], [0x30, 0x83, 0x01, 0x00, 0x00]);
    assert_eq!(value(300).len(), 304);
}

#[test]
fn an_element_is_written_into_a_buffer_of_exactly_its_size() {
    for length in [0, 1, 127, 128, 255, 256, 65_535, 65_536] {
        let parts = [vec![1; length / 2], vec![2; length - length / 2]];
        let written = write_held(OCTET_STRING, &[&parts[0], &parts[1]]);
        assert_eq!(written.capacity(), written.len(), "{length}");
        assert_eq!(write(OCTET_STRING, &[&parts[0], &parts[1]]), *written);
        assert_eq!(header(OCTET_STRING, length).len(), written.len() - length);
        assert_eq!(
            &written[written.len() - length..],
            [&parts[0][..], &parts[1]].concat()
        );
    }
}

#[test]
fn an_integer_is_positive_and_as_short_as_it_can_be() {
    assert_eq!(*integer(&[0x00, 0x80, 0x01]), [0x02, 3, 0x00, 0x80, 0x01]);
    assert_eq!(*integer(&[0x00, 0x00, 0x7f]), [0x02, 1, 0x7f]);
    assert_eq!(*integer(&[0x01, 0x00, 0x01]), [0x02, 3, 0x01, 0x00, 0x01]);
    assert_eq!(*integer(&[0xff]), [0x02, 2, 0x00, 0xff]);
    assert_eq!(*integer(&[]), [0x02, 1, 0x00]);
    assert_eq!(*integer(&[0, 0]), [0x02, 1, 0x00]);
    assert_eq!(*integer_held(&[0x00, 0x80]), [0x02, 2, 0x00, 0x80]);
}

#[test]
fn what_is_written_is_read_back_as_it_was_written() {
    let inner = write(Tag::explicit(3), &[&integer(&[0x01, 0x00])]);
    let tag = Tag::new(Class::Private, false, 31);
    let outer = write(SEQUENCE, &[&inner, &write(tag, &[b"x"])]);
    let mut reader = Reader::new(&outer);
    let sequence = reader.any().unwrap();
    assert_eq!(sequence.tag(), SEQUENCE);
    assert_eq!(reader.rest(), b"");
    let mut fields = Reader::new(sequence.content());
    assert_eq!(fields.any().unwrap().encoded(), inner);
    let last = fields.any().unwrap();
    assert_eq!((last.tag(), last.content()), (tag, &b"x"[..]));
}

#[test]
fn an_element_is_read_with_its_tag_and_its_content() {
    let mut reader = Reader::new(&[0x02, 0x01, 0x05, 0x04, 0x00, 0x30, 0x81, 0x80]);
    assert_eq!(reader.peek(), Some(INTEGER));
    let integer = reader.any().unwrap();
    assert_eq!(
        (integer.tag(), integer.content(), integer.encoded()),
        (INTEGER, &[0x05][..], &[0x02, 0x01, 0x05][..])
    );
    let octets = reader.any().unwrap();
    assert_eq!((octets.tag(), octets.content()), (OCTET_STRING, &[][..]));
    assert!(!reader.is_empty());
    assert_eq!(reader.any(), None, "a length past the end");
    let long: Vec<u8> = [&[0x30, 0x81, 0x80][..], &[9; 0x80]].concat();
    let mut reader = Reader::new(&long);
    let sequence = reader.any().unwrap();
    assert_eq!(
        (sequence.tag(), sequence.content()),
        (SEQUENCE, &[9; 0x80][..])
    );
    assert_eq!(sequence.encoded(), &long[..]);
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
        &[0x1f, 0x1e, 0x00],
        &[0x3f, 0x80, 0x1f, 0x00],
        &[0xbf, 0x81, 0x80, 0x80, 0x80, 0x00, 0x00],
        &[0x1f, 0x81],
        &[0x1f],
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
    // A length in more bytes than are read, whose bytes past a `usize`
    // would leave a length that fits.
    let mut long = vec![0x04, 0x89, 0x01, 0, 0, 0, 0, 0, 0, 0, 0x80];
    long.extend([0; 0x80]);
    assert_eq!(Reader::new(&long).any(), None);
    // The indefinite length's byte is no length of 0x80, even where as many
    // bytes follow it.
    let indefinite: Vec<u8> = [&[0x04, 0x80][..], &[0; 0x80]].concat();
    assert_eq!(Reader::new(&indefinite).any(), None);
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
        let der = [&[0x02, u8::try_from(content.len()).unwrap()][..], content].concat();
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
    assert_eq!(version(&[0x02, 1, 0]), Some(0));
    assert_eq!(version(&[0x02, 1, 1]), Some(1));
    assert_eq!(version(&[0x02, 1, 0x7f]), Some(0x7f));
    assert_eq!(version(&[0x02, 1, 0x80]), None);
    assert_eq!(version(&[0x02, 2, 0, 1]), None);
    assert_eq!(version(&[0x02, 0]), None);
    assert_eq!(version(&[0x04, 1, 0]), None);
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

#[test]
fn a_tag_number_past_30_is_read_from_the_bytes_after_the_first() {
    let read = |der: &[u8]| Reader::new(der).any().map(|element| element.tag());
    assert_eq!(
        read(&[0x1f, 0x1f, 0x00]),
        Some(Tag::new(Class::Universal, false, 31))
    );
    assert_eq!(read(&[0xbf, 0x85, 0x3d, 0x00]), Some(Tag::explicit(701)));
    assert_eq!(read(&[0x9f, 0x7f, 0x00]), Some(Tag::implicit(127)));
    assert_eq!(
        read(&[0x5f, 0x81, 0x00, 0x00]),
        Some(Tag::new(Class::Application, false, 128))
    );
    assert_eq!(
        read(&[0xff, 0xff, 0xff, 0xff, 0x7f, 0x00]),
        Some(Tag::new(Class::Private, true, MOST_TAG_NUMBER))
    );
    assert_eq!(
        read(&[0xff, 0x81, 0x80, 0x80, 0x80, 0x00, 0x00]),
        None,
        "past the most"
    );
    assert_eq!(
        Reader::new(&[0xbf, 0x85, 0x3d, 0x00]).peek(),
        Some(Tag::explicit(701))
    );
    assert_eq!(Reader::new(&[0xbf, 0x85]).peek(), None);
}

#[test]
fn a_tag_is_written_as_it_is_read() {
    for tag in [
        Tag::SEQUENCE,
        Tag::explicit(0),
        Tag::implicit(30),
        Tag::new(Class::Universal, false, 31),
        Tag::explicit(701),
        Tag::new(Class::Application, false, 128),
        Tag::new(Class::Private, true, MOST_TAG_NUMBER),
    ] {
        let written = write(tag, &[&[1, 2]]);
        let mut reader = Reader::new(&written);
        assert_eq!(reader.element(tag), Some(&[1, 2][..]), "{tag:?}");
        assert!(reader.is_empty());
    }
    assert_eq!(*write(Tag::explicit(701), &[]), [0xbf, 0x85, 0x3d, 0x00]);
}

#[test]
fn a_tag_says_its_class_its_form_and_its_number() {
    let tag = Tag::explicit(3);
    assert_eq!(
        (tag.class(), tag.constructed(), tag.number()),
        (Class::Context, true, 3)
    );
    assert_eq!(
        [
            Class::Universal,
            Class::Application,
            Class::Context,
            Class::Private
        ]
        .map(Class::name),
        ["universal", "application", "context", "private"]
    );
    assert_eq!(Tag::SEQUENCE, Tag::new(Class::Universal, true, 16));
    assert_eq!(Tag::universal(17, true), Tag::SET);
    assert!(!Tag::INTEGER.constructed());
}

#[test]
fn a_tag_is_made_from_its_one_byte_as_it_is_read() {
    assert_eq!(Tag::from_byte(0x30), Some(Tag::SEQUENCE));
    assert_eq!(Tag::from_byte(0xa0), Some(Tag::explicit(0)));
    assert_eq!(Tag::from_byte(0x81), Some(Tag::implicit(1)));
    assert_eq!(
        Tag::from_byte(0x5e),
        Some(Tag::new(Class::Application, false, 30))
    );
    assert_eq!(
        Tag::from_byte(0xfe),
        Some(Tag::new(Class::Private, true, 30))
    );
    // A byte whose five low bits are all set opens a longer tag, which a
    // number of 0 after it does not make.
    for byte in 0..=u8::MAX {
        let made = Tag::from_byte(byte);
        assert_eq!(made, Reader::new(&[byte, 0x00]).peek(), "{byte:#04x}");
        assert_eq!(made.is_none(), byte & 0x1f == 0x1f, "{byte:#04x}");
        if let Some(tag) = made {
            assert_eq!(tag.identifier(), [byte]);
        }
    }
}

#[test]
fn what_is_not_read_is_left_as_it_was() {
    let mut reader = Reader::new(&[0x02, 0x01, 0x80, 0x05, 0x00]);
    assert_eq!(reader.unsigned(), None);
    assert_eq!(reader.version(), None);
    assert_eq!(reader.rest(), [0x02, 0x01, 0x80, 0x05, 0x00]);
    assert_eq!(reader.peek(), Some(INTEGER));
}

#[test]
fn an_integer_s_content_is_read_alone() {
    assert_eq!(unsigned(&[0x00, 0x80]), Some(&[0x80][..]));
    assert_eq!(unsigned(&[0x80]), None);
}

#[test]
fn an_element_and_a_reader_print_their_lengths_and_never_their_bytes() {
    let der = [0x04, 0x03, 0xAB, 0xCD, 0xEF, 0x02, 0x01, 0x07];
    let mut reader = Reader::new(&der);
    assert_eq!(format!("{reader:?}"), "Reader { rest: 8 bytes }");
    let octets = reader.any().unwrap();
    let shown = format!("{octets:?}");
    assert!(
        shown.ends_with("content: 3 bytes, encoded: 5 bytes }"),
        "{shown}"
    );
    assert!(!shown.contains("171") && !shown.contains("AB"), "{shown}");
    assert_eq!(format!("{reader:?}"), "Reader { rest: 3 bytes }");
    let one = Reader::new(&der[..1]);
    assert_eq!(format!("{one:?}"), "Reader { rest: 1 byte }");
}
