use super::*;

#[test]
fn an_origin_is_numbered_and_named() {
    for (number, origin, name) in [
        (0, KeyOrigin::Generated, "generated"),
        (1, KeyOrigin::Derived, "derived"),
        (2, KeyOrigin::Imported, "imported"),
        (3, KeyOrigin::Unknown, "unknown"),
        (4, KeyOrigin::SecurelyImported, "securely_imported"),
    ] {
        assert_eq!(KeyOrigin::numbered(&[number]), Some(origin));
        assert_eq!(origin.name(), name);
        assert_eq!(KeyOrigin::named(name), Some(origin));
    }
    for none in [&[][..], &[5], &[0xff], &[0, 0]] {
        assert_eq!(KeyOrigin::numbered(none), None, "{none:?}");
    }
}

#[test]
fn a_list_may_name_no_origin_and_may_not_name_one_there_is_none_of() {
    assert_eq!(origin(None), Ok(None));
    assert_eq!(origin(Some(&[2])), Ok(Some(KeyOrigin::Imported)));
    assert_eq!(
        origin(Some(&[5])).map_err(|error| error.reason()),
        Err(Kind::KeyDescription)
    );
}

#[test]
fn a_chain_of_no_certificate_describes_no_key() {
    let refused = KeyDescription::unverified(&[]).unwrap_err();
    assert_eq!(refused.reason(), Kind::KeyDescription);
}
