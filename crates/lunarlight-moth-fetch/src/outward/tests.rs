use lunarlight_testkit::vectors;
use serde_json::Value;

use super::*;

/// The shared vectors of which addresses are public, IPv4, IPv6 and each form
/// one carries the other in.
const PUBLIC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/ip/public");

/// The public address the kit refuses beside what IANA's registries say.
const CLOUD: &str = "168.63.129.16";

#[test]
fn an_address_is_judged_as_every_implementation_judges_it() {
    let cases = vectors::read(PUBLIC).unwrap();
    assert!(cases.len() > 100, "{} cases are read", cases.len());
    for (case, text) in cases {
        let vector: Value = serde_json::from_str(&text).unwrap();
        let address = vector["input"]["address"].as_str().unwrap();
        let expected = vector["expect"]["ok"].as_bool().unwrap() && address != CLOUD;
        assert_eq!(public(address), expected, "{case}: {address}");
    }
}

#[test]
fn what_one_cloud_answers_its_machines_at_is_not_out_on_the_internet() {
    for address in [CLOUD, "::ffff:168.63.129.16", "64:ff9b::a83f:8110"] {
        assert!(!public(address), "{address}");
    }
    assert!(public("168.63.129.17"));
}

#[test]
fn what_is_no_address_is_not_one_to_reach() {
    let none = [
        "",
        "localhost",
        "93.184.215.14:80",
        "[2606:4700::1111]",
        "2606:4700::1111%eth0",
    ];
    for none in none {
        assert!(!public(none), "{none}");
    }
    assert!(public("2606:4700::1111"));
}
