use super::*;

#[test]
fn an_error_names_its_byte_and_nothing_of_the_bytes() {
    let error = Error::at(Reason::Unsorted, 7);
    assert_eq!(error.reason(), Reason::Unsorted);
    assert_eq!(error.kind(), "unsorted");
    assert_eq!(error.position(), Some(7));
    assert_eq!(
        error.to_string(),
        "a map's key is written before the key it follows, at byte 7"
    );
}

#[test]
fn bytes_too_long_to_read_name_no_byte() {
    let error = Error::too_long(1);
    assert_eq!(error.kind(), "too_long");
    assert_eq!(error.position(), None);
    assert_eq!(
        error.to_string(),
        "the CBOR is longer than is read, which is 1 byte"
    );
}

#[test]
fn a_limit_that_was_passed_is_said() {
    let said = [
        (
            Reason::TooLong { most: 65_536 },
            "the CBOR is longer than is read, which is 65536 bytes, at byte 7",
        ),
        (
            Reason::Depth { most: 16 },
            "a map or an array is nested deeper than is read, which is 16 levels, at byte 7",
        ),
        (
            Reason::Depth { most: 1 },
            "a map or an array is nested deeper than is read, which is 1 level, at byte 7",
        ),
        (
            Reason::Items { most: 4096 },
            "the CBOR holds more items than are read, which is 4096 items, at byte 7",
        ),
        (
            Reason::Items { most: 1 },
            "the CBOR holds more items than are read, which is 1 item, at byte 7",
        ),
    ];
    for (reason, message) in said {
        assert_eq!(Error::at(reason, 7).to_string(), message);
        // The reason alone says what is wrong and not how much is read.
        assert_eq!(reason.to_string(), reason.says());
        assert!(message.starts_with(reason.says()), "{reason:?}");
    }
    let most = said.map(|(reason, _)| reason.most());
    assert_eq!(most, [65_536, 16, 1, 4096, 1].map(Some));
    assert_eq!(Reason::Trailing.most(), None);
}
