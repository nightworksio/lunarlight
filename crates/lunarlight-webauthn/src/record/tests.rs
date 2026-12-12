use serde_json::json;

use super::*;
use crate::testing::{NONE, SELF, hex, party};

/// The JSON of a record of `SELF` with `member` set to `value`, or left out
/// where `value` is `None`.
fn changed(member: &str, value: Option<Value>) -> Vec<u8> {
    let record = SELF.record(&party(""));
    let mut members: Value = serde_json::from_str(&record.to_json()).unwrap();
    let object = members.as_object_mut().unwrap();
    match value {
        Some(value) => object.insert(member.to_owned(), value),
        None => object.remove(member),
    };
    members.to_string().into_bytes()
}

#[test]
fn a_record_is_written_as_json_in_the_order_of_its_names_and_read_back() {
    let record = NONE.record(&party(r#""user_verification":"preferred""#));
    let json = record.to_json();
    assert_eq!(
        json,
        format!(
            r#"{{"aaguid":"8446ccb9-ab1d-b374-750b-2367ff6f3a1f","algorithm":-7,"attestation":"none","backup_eligible":true,"backup_state":true,"discoverable":null,"format":"none","id":"-R85HbTJsv3g6nAYnLo_tj9Xm6YSKzOtlP8-wzAIS-Q","key":"{}","sign_count":0,"transports":[],"user":"dXNlcg","uv_initialized":false}}"#,
            crate::encoding::encoded(record.key())
        )
    );
    assert_eq!(
        CredentialRecord::from_json(json.as_bytes()),
        Ok(record.clone())
    );
    assert_eq!(record.public_key().unwrap().length(), record.key().len());
    let mut found = record;
    found.transports = vec!["hybrid".to_owned(), "internal".to_owned()];
    found.discoverable = Some(true);
    found.backup_eligible = false;
    found.backup_state = false;
    let read = CredentialRecord::from_json(found.to_json().as_bytes()).unwrap();
    assert_eq!(read, found);
    assert_eq!(read.transports(), ["hybrid", "internal"]);
    assert_eq!(read.discoverable(), Some(true));
    assert!(!read.backup_eligible() && !read.backup_state());
}

#[test]
fn a_member_a_record_does_not_write_is_passed_over_and_one_it_needs_is_not() {
    let record = SELF.record(&party(""));
    assert_eq!(
        CredentialRecord::from_json(&changed("note", Some(json!(1)))),
        Ok(record.clone())
    );
    assert_eq!(
        CredentialRecord::from_json(&changed("discoverable", None)),
        Ok(record)
    );
    let wrong = [
        ("id", None),
        ("id", Some(json!(""))),
        ("id", Some(json!("A".repeat(1366)))),
        ("id", Some(json!("+/"))),
        ("user", Some(json!(""))),
        ("user", Some(json!("A".repeat(87)))),
        ("key", Some(json!("oA"))),
        ("key", Some(json!(1))),
        ("algorithm", Some(json!(-8))),
        ("algorithm", Some(json!(-36))),
        ("algorithm", Some(json!("ES256"))),
        ("sign_count", Some(json!(-1))),
        ("sign_count", Some(json!(4_294_967_296_u64))),
        ("uv_initialized", Some(json!(1))),
        ("backup_eligible", None),
        ("backup_state", Some(json!("true"))),
        ("transports", Some(json!("usb"))),
        ("transports", Some(json!(["usb", "usb"]))),
        ("transports", Some(json!(["USB"]))),
        ("transports", Some(json!([1]))),
        (
            "transports",
            Some(json!(["a", "b", "c", "d", "e", "f", "g", "h", "i"])),
        ),
        ("aaguid", Some(json!("00000000000000000000000000000000"))),
        ("format", Some(json!("android-safetynet"))),
        ("attestation", Some(json!("basic"))),
        ("discoverable", Some(json!("yes"))),
    ];
    for (member, value) in wrong {
        let json = changed(member, value.clone());
        assert_eq!(
            CredentialRecord::from_json(&json).unwrap_err().kind(),
            "record",
            "{member} {value:?}"
        );
    }
    // The key with a byte after it is no longer the key alone.
    let longer = [record_key(), vec![0]].concat();
    let json = changed("key", Some(json!(crate::encoding::encoded(&longer))));
    assert_eq!(
        CredentialRecord::from_json(&json).unwrap_err().kind(),
        "record"
    );
    for json in [&b"[]"[..], b"{", &vec![b' '; MOST_RECORD_BYTES + 1]] {
        assert_eq!(
            CredentialRecord::from_json(json).unwrap_err().kind(),
            "record"
        );
    }
    // A record of the most bytes is read, and one a byte longer is not.
    let record = SELF.record(&party(""));
    let json = record.to_json();
    let longest = format!("{json}{}", " ".repeat(MOST_RECORD_BYTES - json.len()));
    assert_eq!(CredentialRecord::from_json(longest.as_bytes()), Ok(record));
    assert_eq!(
        CredentialRecord::from_json(format!("{longest} ").as_bytes())
            .unwrap_err()
            .kind(),
        "record"
    );
}

/// The key of `SELF`'s record.
fn record_key() -> Vec<u8> {
    SELF.record(&party("")).key().to_vec()
}

#[test]
fn a_transport_is_named_in_lower_case_within_bounds() {
    for name in [
        "usb",
        "smart-card",
        "a",
        &"a".repeat(MOST_TRANSPORT_CHARS),
        "x9",
    ] {
        assert!(is_transport(name), "{name}");
    }
    for name in [
        "",
        "USB",
        "smart_card",
        &"a".repeat(MOST_TRANSPORT_CHARS + 1),
    ] {
        assert!(!is_transport(name), "{name}");
    }
}

#[test]
fn what_an_attestation_vouched_for_is_named() {
    for (attestation, name) in [
        (Attestation::None, "none"),
        (Attestation::SelfSigned, "self"),
    ] {
        assert_eq!(attestation.name(), name);
        assert_eq!(Attestation::named(name), Some(attestation));
    }
    assert_eq!(Attestation::named("basic"), None);
    assert_eq!(hex("00"), [0]);
}
