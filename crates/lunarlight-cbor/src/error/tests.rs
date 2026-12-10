use super::*;

#[test]
fn each_reason_has_a_kind_and_words_of_its_own() {
    let kinds: Vec<&str> = Reason::ALL.iter().map(|reason| reason.kind()).collect();
    assert_eq!(
        kinds,
        [
            "too_long",
            "truncated",
            "reserved",
            "indefinite",
            "not_minimal",
            "tag",
            "float",
            "simple",
            "utf8",
            "depth",
            "items",
            "unsorted",
            "duplicate_key",
            "trailing",
        ]
    );
    let mut says: Vec<&str> = Reason::ALL.iter().map(|reason| reason.says()).collect();
    says.sort_unstable();
    says.dedup();
    assert_eq!(says.len(), Reason::ALL.len());
}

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
    let error = Error::too_long();
    assert_eq!(error.kind(), "too_long");
    assert_eq!(error.position(), None);
    assert_eq!(error.to_string(), "the CBOR is longer than is read");
}
