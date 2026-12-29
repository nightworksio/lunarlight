use lunarlight_said::Says as _;

use super::*;

fn taken() -> Record {
    Record::taken("the import", 30_000, Some("web-1/3f"))
}

#[test]
fn a_record_is_read_as_it_was_written() {
    let records = [
        taken(),
        taken().renewed().renewed(),
        taken().released(),
        Record::taken("x", 1, None),
    ];
    for record in records {
        assert_eq!(Record::read(record.to_string().as_bytes()), Ok(record));
    }
}

#[test]
fn a_holder_is_the_same_however_often_it_was_heard() {
    let record = taken();
    assert!(record.is_of(&record.renewed()));
    assert!(record.renewed().is_of(&record));
    assert!(!record.is_of(&record.released()));
    assert!(!record.is_of(&Record::taken("another", 30_000, Some("web-1/3f"))));
    assert!(!record.is_of(&Record::taken("the import", 30_000, Some("web-1/4a"))));
    assert_eq!((record.beat(), record.renewed().beat()), (0, 1));
    assert_eq!(record.lifetime(), Duration::from_secs(30));
}

#[test]
fn a_name_is_one_line_within_its_bound() {
    assert!(is_holder(&"x".repeat(MOST_HOLDER_BYTES)));
    assert!(!is_holder(&"x".repeat(MOST_HOLDER_BYTES + 1)));
    assert!(is_presence(&"x".repeat(MOST_PRESENCE_BYTES)));
    assert!(!is_presence(&"x".repeat(MOST_PRESENCE_BYTES + 1)));
    for name in ["", "two\nlines", "a\rreturn", "an\u{1b}escape"] {
        assert!(!is_holder(name), "{name:?}");
        assert!(!is_presence(name), "{name:?}");
    }
    assert!(is_holder(NOBODY));
    assert!(!is_presence(NOBODY));
}

#[test]
fn the_longest_record_is_within_the_bound() {
    let longest = Record {
        free: false,
        beat: u64::MAX,
        lifetime_ms: u64::MAX,
        presence: Some("p".repeat(MOST_PRESENCE_BYTES)),
        holder: "h".repeat(MOST_HOLDER_BYTES),
    };
    let written = longest.to_string();
    assert!(written.len() <= MOST_RECORD_BYTES, "{}", written.len());
    assert_eq!(Record::read(written.as_bytes()), Ok(longest.clone()));
    assert_eq!(longest.renewed(), longest);

    let mut padded = written.into_bytes();
    padded.resize(MOST_RECORD_BYTES, b'x');
    let end = Err(Error::Malformed { value: "end" });
    assert_eq!(Record::read(&padded), end);
    padded.push(b'x');
    assert_eq!(Record::read(&padded), Err(Error::TooLong));
}

#[test]
fn each_refusal_says_what_was_wrong() {
    for (error, kind, said) in [
        (
            Error::TooLong,
            "too_long",
            "a claim holds at most 1024 bytes",
        ),
        (Error::NotAClaim, "not_a_claim", "the file is not a claim"),
        (
            Error::Malformed { value: "beat" },
            "malformed",
            "the claim's `beat` is not as a claim has it",
        ),
    ] {
        assert_eq!((error.kind(), error.to_string().as_str()), (kind, said));
        assert_eq!(error.said().id(), format!("claim.record.{kind}"));
    }
}
