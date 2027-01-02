use lunarlight_crypto::x509::{Certificate, Reading};

use super::*;
use crate::testing::{ROOT, hex, root};

/// The serial number of section 16.1's root, as Google writes one.
const ROOT_SERIAL: &str = "ed7f905d8bd0b414d1784913170a90b6";

/// The same serial number in decimal.
const ROOT_DECIMAL: &str = "315689384780531747999792590852910125238";

fn listing(entries: &str) -> Vec<u8> {
    format!(r#"{{"entries":{{{entries}}}}}"#).into_bytes()
}

fn list(entries: &str) -> StatusList {
    StatusList::read(&listing(entries)).unwrap()
}

/// Section 16.1's root with its serial number's leading zero taken away,
/// so that it reads as negative, which a lenient reading takes.
fn negative() -> Certificate {
    let written = ROOT
        .replacen("30820207308201ad", "30820206308201ac", 1)
        .replacen("021100ed7f", "0210ed7f", 1);
    Certificate::read_as(&hex(&written), Reading::Lenient).unwrap()
}

#[test]
fn a_certificate_the_list_names_is_revoked_however_its_serial_is_written() {
    for written in [
        ROOT_SERIAL,
        "ED7F905D8BD0B414D1784913170A90B6",
        "00ed7f905d8bd0b414d1784913170a90b6",
    ] {
        let list = list(&format!(
            r#""{written}":{{"status":"REVOKED","reason":"KEY_COMPROMISE"}}"#
        ));
        assert!(list.revokes(&root()), "{written}");
        assert!(!list.revokes(&negative()), "{written}");
    }
    let suspended = list(&format!(r#""{ROOT_SERIAL}":{{"status":"SUSPENDED"}}"#));
    assert!(suspended.revokes(&root()));
}

#[test]
fn a_certificate_the_list_does_not_name_is_not() {
    let list = list(r#""1":{},"ed7f905d8bd0b414d1784913170a90b7":{}"#);
    assert!(!list.revokes(&root()));
    assert_eq!(list.len(), 2);
    assert!(!list.is_empty());
    assert!(StatusList::default().is_empty());
    assert!(!StatusList::default().revokes(&root()));
}

#[test]
fn a_negative_serial_number_is_named_with_its_sign() {
    let list = list(r#""-12806fa2742f4beb2e87b6ece8f56f4a":{}"#);
    assert!(list.revokes(&negative()));
    assert!(!list.revokes(&root()));
}

#[test]
fn an_entry_of_digits_alone_is_read_in_decimal_too() {
    for written in [ROOT_DECIMAL.to_owned(), format!("000{ROOT_DECIMAL}")] {
        let list = list(&format!(r#""{written}":{{"status":"REVOKED"}}"#));
        assert!(list.revokes(&root()), "{written}");
        assert!(!list.revokes(&negative()), "{written}");
        assert_eq!(list.len(), 1);
    }
    let signed = list(r#""-24592982140406715463582016578858086218":{}"#);
    assert!(signed.revokes(&negative()));
    assert!(!signed.revokes(&root()));
    // One less, and the same digits with a letter among them, are others.
    let others = list(&format!(
        r#""315689384780531747999792590852910125237":{{}},"{ROOT_DECIMAL}a":{{}}"#
    ));
    assert!(!others.revokes(&root()));
}

#[test]
fn a_number_is_written_in_decimal_however_many_bytes_it_has() {
    for (magnitude, written) in [
        (&[][..], "0"),
        (&[0], "0"),
        (&[9], "9"),
        (&[10], "10"),
        (&[0xff], "255"),
        (&[1, 0], "256"),
        (&[0x10, 0x2e], "4142"),
        (&[0xff; 8], "18446744073709551615"),
        (
            &[0xff; 20],
            "1461501637330902918203684832716283019655932542975",
        ),
    ] {
        assert_eq!(decimal(magnitude), written);
    }
}

#[test]
fn what_the_list_holds_beside_its_entries_is_passed_over() {
    let json = format!(
        r#"{{"entries":{{"{ROOT_SERIAL}":{{"status":"REVOKED","comment":"leaked","expires":"2030-01-01"}}}},"updated":"2026-12-01"}}"#
    );
    assert!(StatusList::read(json.as_bytes()).unwrap().revokes(&root()));
}

#[test]
fn a_list_of_the_most_bytes_is_read_and_one_a_byte_longer_is_not() {
    let json = listing(&format!(r#""{ROOT_SERIAL}":{{}}"#));
    let mut longest = json.clone();
    longest.resize(MOST_CONFIGURATION_BYTES, b' ');
    assert!(StatusList::read(&longest).unwrap().revokes(&root()));
    longest.push(b' ');
    assert_eq!(
        StatusList::read(&longest).map_err(|error| error.reason()),
        Err(Kind::StatusList)
    );
}

#[test]
fn a_list_that_is_not_one_is_refused() {
    for json in [
        b"not json".to_vec(),
        b"[]".to_vec(),
        b"{}".to_vec(),
        br#"{"entries":[]}"#.to_vec(),
        listing(r#""ed7f":"REVOKED""#),
        listing(r#""":{}"#),
        listing(r#""-":{}"#),
        listing(r#""0x1f":{}"#),
        listing(r#""ed 7f":{}"#),
    ] {
        assert_eq!(
            StatusList::read(&json).map_err(|error| error.reason()),
            Err(Kind::StatusList),
            "{}",
            String::from_utf8_lossy(&json)
        );
    }
}

#[test]
fn a_serial_of_zeros_is_zero() {
    assert_eq!(written("000").as_deref(), Some("0"));
    assert_eq!(written("-00a").as_deref(), Some("-a"));
}

#[test]
fn a_list_shows_how_many_it_names_and_not_which() {
    let shown = format!("{:?}", list(&format!(r#""{ROOT_SERIAL}":{{}}"#)));
    assert_eq!(shown, "StatusList { serials: 1 }");
}
