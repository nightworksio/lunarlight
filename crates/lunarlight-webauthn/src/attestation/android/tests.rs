use super::*;
use crate::testing::hex;

/// An `AuthorizationList`'s fields: purposes {SIGN}, and a generated
/// origin.
const SIGNS: &str = "a1053103020102bf853e03020100";

/// The content of a `KeyDescription` with these levels, the challenge
/// `challenge`, and these lists' contents.
fn described(levels: [u8; 2], challenge: &[u8], software: &str, hardware: &str) -> Vec<u8> {
    let list = |fields: &str| {
        let fields = hex(fields);
        [&[0x30, u8::try_from(fields.len()).unwrap()][..], &fields].concat()
    };
    let content = [
        &hex("0202012c")[..],
        &[0x0a, 0x01, levels[0]],
        &hex("0202012c"),
        &[0x0a, 0x01, levels[1]],
        &[0x04, u8::try_from(challenge.len()).unwrap()],
        challenge,
        &[0x04, 0x00],
        &list(software),
        &list(hardware),
    ]
    .concat();
    [&[0x30, u8::try_from(content.len()).unwrap()][..], &content].concat()
}

#[test]
fn a_key_description_says_where_the_key_is_kept_and_what_it_may_do() {
    let value = described([1, 2], b"challenge", "", SIGNS);
    let description = Description::read(&value).unwrap();
    assert_eq!((description.attested, description.kept), (1, 2));
    assert_eq!(description.challenge, b"challenge");
    assert!(description.made_to_sign());
    assert!(description.in_hardware());
    assert_eq!(description.hardware.origin, Some(GENERATED));
    assert!(description.software.purpose.is_none());
    // Fields a later version adds are passed over.
    let later = [&value[..], &[0x02, 0x01, 0x01]].concat();
    let mut later = later;
    later[1] = later[1].checked_add(3).unwrap();
    assert!(Description::read(&later).is_some());
}

#[test]
fn a_key_is_in_hardware_where_both_levels_and_the_hardware_s_list_say_so() {
    let read = |levels, software, hardware| {
        let value = described(levels, b"", software, hardware);
        let description = Description::read(&value).unwrap();
        (description.made_to_sign(), description.in_hardware())
    };
    assert_eq!(read([1, 1], "", SIGNS), (true, true));
    assert_eq!(read([0, 1], "", SIGNS), (true, false));
    assert_eq!(read([1, 0], "", SIGNS), (true, false));
    assert_eq!(read([1, 1], SIGNS, ""), (true, false));
    assert_eq!(
        read([1, 1], "a1053103020102", "bf853e03020100"),
        (true, false)
    );
    assert_eq!(
        read([1, 1], "bf853e03020100", "a1053103020102"),
        (true, false)
    );
    // Each list that names the origin or the purpose names the same.
    assert_eq!(read([1, 1], SIGNS, "bf853e03020102"), (false, false));
    assert_eq!(read([1, 1], "a1053103020103", SIGNS), (false, true));
    assert_eq!(read([1, 1], "", "a1053103020102"), (false, false));
    assert_eq!(read([1, 1], "", "bf853e03020100"), (false, false));
    assert_eq!(
        read([1, 1], "", "a1083106020102020103bf853e03020100"),
        (false, false)
    );
}

#[test]
fn a_chain_of_no_certificate_describes_no_key() {
    assert!(super::described(&[]).is_none());
}

#[test]
fn a_key_description_not_written_as_one_is_not_read() {
    let good = described([1, 1], b"", "", SIGNS);
    for cut in 0..good.len() {
        assert!(Description::read(&good[..cut]).is_none(), "{cut}");
    }
    assert!(Description::read(&described([3, 1], b"", "", SIGNS)).is_none());
    assert!(Description::read(&described([1, 1], b"", "05", SIGNS)).is_none());
    assert!(Description::read(&[good.clone(), vec![0]].concat()).is_none());
}

/// A root of trust's field: the key verified boot checks with, whether the
/// bootloader is `locked` and the verified boot `state`, each in hex.
fn root_of_trust(locked: &str, state: &str) -> String {
    format!("bf85400c300a040200000101{locked}0a01{state}")
}

#[test]
fn a_phone_booted_verified_where_its_hardware_says_it_is_locked_and_verified() {
    let booted = |software: &str, hardware: &str| {
        let value = described([1, 1], b"", software, hardware);
        Description::read(&value).map(|description| description.booted_verified())
    };
    let locked = root_of_trust("ff", "00");
    assert_eq!(booted("", &format!("{SIGNS}{locked}")), Some(true));
    // True is any byte but zero.
    assert_eq!(booted("", &root_of_trust("01", "00")), Some(true));
    assert_eq!(booted("", &root_of_trust("00", "00")), Some(false));
    for state in ["01", "02", "03"] {
        assert_eq!(
            booted("", &root_of_trust("ff", state)),
            Some(false),
            "{state}"
        );
    }
    // The operating system's word is not taken, and no word is no boot
    // verified.
    assert_eq!(booted(&locked, SIGNS), Some(false));
    assert_eq!(booted("", SIGNS), Some(false));
    // The hash of the boot a later version adds is passed over.
    assert_eq!(
        booted("", "bf85400e300c040200000101ff0a01000400"),
        Some(true)
    );
    // Written twice, or otherwise than it is read, it refuses the list:
    // a flag or a state of two bytes, no state, a set, a flag that is a
    // number, and a field after the sequence.
    assert_eq!(booted("", &format!("{locked}{locked}")), None);
    for refused in [
        "bf85400d300b040200000102ffff0a0100",
        "bf85400d300b040200000101ff0a020000",
        "bf8540093007040200000101ff",
        "bf85400c310a040200000101ff0a0100",
        "bf85400c300a040200000201ff0a0100",
        "bf85400e300a040200000101ff0a01000500",
    ] {
        assert_eq!(booted("", refused), None, "{refused}");
    }
}

#[test]
fn a_security_level_is_one_of_three() {
    assert_eq!(level(&[0]), Some(0));
    assert_eq!(level(&[2]), Some(2));
    assert_eq!(level(&[3]), None);
    assert_eq!(level(&[0, 1]), None);
    assert_eq!(level(&[]), None);
}

#[test]
fn a_list_of_authorizations_holds_each_field_read_here_once() {
    let read = |fields: &str| Authorizations::read(&hex(fields)).map(|list| list.all_applications);
    assert_eq!(read(""), Some(false));
    assert_eq!(read(SIGNS), Some(false));
    // Every app, and a field not read here, which is passed over.
    assert_eq!(read("bf84580205000302ff"), None);
    assert_eq!(read("bf8458020500"), Some(true));
    assert_eq!(read("a203020101bf8458020500"), Some(true));
    // A field twice, a field of another class or not constructed, and
    // each read here written otherwise.
    assert_eq!(read("a1053103020102a1053103020102"), None);
    assert_eq!(read("bf8458020500bf8458020500"), None);
    assert_eq!(read("bf853e03020100bf853e03020100"), None);
    assert_eq!(read("3000"), None);
    assert_eq!(read("8100"), None);
    assert_eq!(read("bf8458020101"), None);
    assert_eq!(read("bf853e020500"), None);
    assert_eq!(read("a1023000"), None);
    assert_eq!(read("a1"), None);
}

#[test]
fn the_purposes_are_a_set_of_integers() {
    assert_eq!(integers(&hex("3106020102020103")).unwrap(), [[2], [3]]);
    assert_eq!(integers(&hex("3100")).unwrap(), Vec::<&[u8]>::new());
    assert!(integers(&hex("3003020102")).is_none());
    assert!(integers(&hex("31020500")).is_none());
    assert!(integers(&hex("310302010200")).is_none());
    assert!(signs(&[&[2]]));
    assert!(!signs(&[&[2], &[3]]));
    assert!(!signs(&[]));
}
