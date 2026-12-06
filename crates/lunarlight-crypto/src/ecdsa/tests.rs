use super::*;
use crate::der::INTEGER;

/// The DER `SEQUENCE` of `parts`.
fn sequence(parts: &[&[u8]]) -> Vec<u8> {
    der::write(SEQUENCE, parts).to_vec()
}

/// The DER `INTEGER` whose content is `content`, as it is.
fn raw(content: &[u8]) -> Vec<u8> {
    der::write(INTEGER, &[content]).to_vec()
}

/// `length` bytes that end in `last`, after `first`.
fn number(length: usize, first: u8, last: u8) -> Vec<u8> {
    let mut number = vec![0x55; length];
    number[0] = first;
    number[length.saturating_sub(1)] = last;
    number
}

#[test]
fn a_signature_is_as_long_as_two_numbers_of_its_curve() {
    assert_eq!(Curve::P256.signature_length(), 64);
    assert_eq!(Curve::P384.signature_length(), 96);
}

#[test]
fn a_signature_goes_to_der_and_back_on_each_curve() {
    for curve in [Curve::P256, Curve::P384] {
        let length = curve.length();
        // `r` has its first bit set, so DER puts a zero before it; `s` does
        // not, so it is written as it is.
        let (r, s) = (number(length, 0x80, 1), number(length, 0x7f, 2));
        let fixed = [r.clone(), s.clone()].concat();
        let der = curve.signature_to_der(&fixed).unwrap();
        let padded = [&[0][..], &r].concat();
        assert_eq!(der, sequence(&[&raw(&padded), &raw(&s)]));
        assert_eq!(der.len(), 2 + 2 + length + 1 + 2 + length);
        assert_eq!(curve.signature_from_der(&der).unwrap(), fixed);
    }
}

#[test]
fn a_short_number_is_written_short_in_der_and_at_full_length_fixed() {
    let mut fixed = vec![0; 64];
    fixed[31] = 0x05;
    fixed[62] = 0x80;
    fixed[63] = 0x01;
    let der = Curve::P256.signature_to_der(&fixed).unwrap();
    assert_eq!(
        der,
        [0x30, 0x08, 0x02, 0x01, 0x05, 0x02, 0x03, 0x00, 0x80, 0x01]
    );
    assert_eq!(Curve::P256.signature_from_der(&der).unwrap(), fixed);
    let mut wide = vec![0; 96];
    wide[47] = 0x05;
    wide[94] = 0x80;
    wide[95] = 0x01;
    assert_eq!(Curve::P384.signature_from_der(&der).unwrap(), wide);
}

#[test]
fn a_zero_is_carried_across_for_the_verifier_to_refuse() {
    let der = [0x30, 0x06, 0x02, 0x01, 0x00, 0x02, 0x01, 0x00];
    assert_eq!(Curve::P256.signature_from_der(&der).unwrap(), [0; 64]);
    assert_eq!(Curve::P256.signature_to_der(&[0; 64]).unwrap(), der);
}

#[test]
fn a_fixed_signature_of_another_length_is_not_written() {
    for length in [0, 63, 65, 96] {
        assert_eq!(Curve::P256.signature_to_der(&vec![1; length]), None);
    }
    for length in [64, 95, 97] {
        assert_eq!(Curve::P384.signature_to_der(&vec![1; length]), None);
    }
}

#[test]
fn a_number_longer_than_the_curve_is_refused() {
    let fits = number(32, 0x7f, 1);
    let long = number(33, 0x01, 1);
    assert_eq!(
        Curve::P256.signature_from_der(&sequence(&[&raw(&long), &raw(&fits)])),
        None
    );
    assert_eq!(
        Curve::P256.signature_from_der(&sequence(&[&raw(&fits), &raw(&long)])),
        None
    );
    let wide = Curve::P384
        .signature_from_der(&sequence(&[&raw(&long), &raw(&fits)]))
        .unwrap();
    assert_eq!(wide[..15], [0; 15]);
    assert_eq!(wide[15..48], long);
    assert_eq!(wide[48..64], [0; 16]);
    assert_eq!(wide[64..], fits);
}

#[test]
fn der_that_is_not_one_signature_in_its_shortest_form_is_refused() {
    let one = raw(&[0x01]);
    let refused = |der: &[u8]| assert_eq!(Curve::P256.signature_from_der(der), None, "{der:02x?}");
    refused(&[]);
    refused(&[0x30]);
    refused(&sequence(&[]));
    refused(&sequence(&[&one]));
    refused(&sequence(&[&one, &one, &one]));
    // Something after the signature.
    refused(&[&sequence(&[&one, &one])[..], &[0x00]].concat());
    // A negative number, an empty one, and one with a zero it does not need.
    refused(&sequence(&[&raw(&[0x80]), &one]));
    refused(&sequence(&[&one, &raw(&[0xff, 0x01])]));
    refused(&sequence(&[&raw(&[]), &one]));
    refused(&sequence(&[&one, &raw(&[0x00, 0x01])]));
    // A length in more bytes than it needs, and one that is not definite.
    refused(&[0x30, 0x81, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01]);
    refused(&[0x30, 0x80, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01, 0x00, 0x00]);
    // Another tag than a sequence of integers.
    refused(&[0x31, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01]);
    refused(&[0x30, 0x06, 0x04, 0x01, 0x01, 0x02, 0x01, 0x01]);
    // A length past the end.
    refused(&[0x30, 0x07, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01]);
    assert_eq!(
        Curve::P256.signature_from_der(&sequence(&[&one, &one])),
        Curve::P256.signature_from_der(&[0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01])
    );
    assert!(
        Curve::P256
            .signature_from_der(&sequence(&[&one, &one]))
            .is_some()
    );
}

#[test]
fn the_longest_signature_is_read_whatever_follows_is_not() {
    for curve in [Curve::P256, Curve::P384] {
        let most = vec![0xff; curve.signature_length()];
        let der = curve.signature_to_der(&most).unwrap();
        assert_eq!(curve.signature_from_der(&der).unwrap(), most);
        let huge = vec![0x30; 1 << 16];
        assert_eq!(curve.signature_from_der(&huge), None);
    }
}
