use super::*;
use crate::testing::BUNDLE;

/// A timestamp of the log `7…` at 5 with the extensions `ab`, whose last
/// bytes are `signed`.
fn written(version: u8, signed: &[u8]) -> Vec<u8> {
    [
        &[version][..],
        &[7; 32],
        &5_u64.to_be_bytes(),
        &[0, 1, 0xab],
        signed,
    ]
    .concat()
}

#[test]
fn a_timestamp_is_of_version_one_over_sha256_with_nothing_after_it() {
    let good = written(0, &[4, 3, 0, 2, 1, 2]);
    let expected = Stamp {
        log: &[7; 32],
        at: 5,
        extensions: &[0xab],
        signature: &[1, 2],
    };
    assert_eq!(Stamp::read(&good), Some(expected));
    assert!(Stamp::read(&written(0, &[4, 1, 0, 0])).is_some());

    for (what, refused) in [
        ("version", written(1, &[4, 3, 0, 2, 1, 2])),
        ("hash", written(0, &[5, 3, 0, 2, 1, 2])),
        ("algorithm", written(0, &[4, 2, 0, 2, 1, 2])),
        ("short", written(0, &[4, 3, 0, 3, 1, 2])),
        ("trailing", written(0, &[4, 3, 0, 1, 1, 2])),
    ] {
        assert_eq!(Stamp::read(&refused), None, "{what}");
    }
}

#[test]
fn what_a_log_signed_is_laid_out_as_its_rfc_says() {
    let bytes = written(0, &[4, 3, 0, 0]);
    let stamp = Stamp::read(&bytes).unwrap();
    let issuer = Digest::from_bytes([9; 32]);
    let signed = stamp.signed(&issuer, &[1; 258]).unwrap();
    let expected = [
        &[0, 0][..],
        &5_u64.to_be_bytes(),
        &[0, 1],
        &[9; 32],
        &[0, 1, 2],
        &[1; 258],
        &[0, 1, 0xab],
    ]
    .concat();
    assert_eq!(signed, expected);
    assert_eq!(stamp.signed(&issuer, &vec![0; 1 << 24]), None);
    assert!(stamp.signed(&issuer, &vec![0; (1 << 24) - 1]).is_some());
}

#[test]
fn a_time_is_in_milliseconds() {
    let bytes = written(0, &[4, 3, 0, 0]);
    let mut stamp = Stamp::read(&bytes).unwrap();
    let expected = "1970-01-01T00:00:00.005Z".parse().unwrap();
    assert_eq!(stamp.moment(), Some(expected));
    stamp.at = u64::MAX;
    assert_eq!(stamp.moment(), None);
}

#[test]
fn the_part_that_was_signed_loses_that_extension_alone() {
    let bundle = crate::Bundle::from_json(BUNDLE.as_bytes()).unwrap();
    let certificate = &bundle.certificate;
    assert_eq!(stamps(certificate).unwrap().len(), 1);
    let left = unfinished(certificate).unwrap();
    // One extension less, its bytes gone and every length around it right.
    let extension = certificate.extension(LIST).unwrap();
    let held = der::write(
        Tag::SEQUENCE,
        &[
            &der::write(Tag::OID, &[&LIST_OID]),
            &der::write(Tag::OCTET_STRING, &[extension.value()]),
        ],
    );
    let whole = der::whole(certificate.der(), Tag::SEQUENCE).unwrap();
    let signed = Reader::new(whole).any().unwrap().encoded();
    let at = signed
        .windows(held.len())
        .position(|window| window == held)
        .unwrap();
    let after = at.checked_add(held.len()).unwrap();
    assert!(left.ends_with(&signed[after..]));
    assert!(
        !left
            .windows(LIST_OID.len())
            .any(|window| window == LIST_OID)
    );
    let content = der::whole(&left, Tag::SEQUENCE).unwrap();
    let before = der::whole(signed, Tag::SEQUENCE).unwrap();
    assert!(content.starts_with(&before[..64]));
}
