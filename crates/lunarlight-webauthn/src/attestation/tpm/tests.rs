use super::*;
use crate::testing::hex;

/// A point on P-256: section 16.2's passkey.
const P256_X: &str = "afefa16f97ca9b2d23eb86ccb64098d20db90856062eb249c33a9b672f26df61";
const P256_Y: &str = "930a56b87a2fca66334b03458abf879717c12cc68ed73290af2e2664796b9220";

/// A point on P-384: section 16.8's passkey.
const P384_X: &str = "4866bd8b01da789e9eb806e5eab05ae5a638542296ab057a2f1bbce9b58f8a08b9171390b58a37ac7fffc2c5f45857da";
const P384_Y: &str = "2a0b024c7f4b72072a1f96bd30a7261aae9571dd39870eb29e55c0941c6b08e89629a1ea1216aa64ce57c2807bf3901a";

/// `bytes` as a sized buffer.
fn sized(bytes: &[u8]) -> Vec<u8> {
    [
        &u16::try_from(bytes.len()).unwrap().to_be_bytes()[..],
        bytes,
    ]
    .concat()
}

/// The start of a `TPMT_PUBLIC` of `kind`, its name made with SHA-256,
/// with an empty policy and no symmetric algorithm.
fn start(kind: u16) -> Vec<u8> {
    [
        &kind.to_be_bytes()[..],
        &SHA256.to_be_bytes(),
        &[0, 0x06, 0x04, 0x72],
        &sized(&[]),
        &NULL.to_be_bytes(),
    ]
    .concat()
}

/// A modulus of 2048 bits.
fn modulus() -> Vec<u8> {
    vec![0xc5; 256]
}

/// An RSA key's area, with `scheme` written as it is, and `exponent`.
fn rsa(scheme: &[u8], bits: u16, exponent: u32) -> Vec<u8> {
    [
        &start(RSA)[..],
        scheme,
        &bits.to_be_bytes(),
        &exponent.to_be_bytes(),
        &sized(&modulus()),
    ]
    .concat()
}

/// An elliptic curve key's area on `curve`, with `scheme` and `kdf`.
fn ecc(scheme: &[u8], curve: u16, kdf: u16, x: &[u8], y: &[u8]) -> Vec<u8> {
    [
        &start(ECC)[..],
        scheme,
        &curve.to_be_bytes(),
        &kdf.to_be_bytes(),
        &sized(x),
        &sized(y),
    ]
    .concat()
}

#[test]
fn an_rsa_key_s_area_is_its_key() {
    let key = PublicKey::rsa(&modulus(), &DEFAULT_EXPONENT).unwrap();
    let null = NULL.to_be_bytes();
    for scheme in [
        &null[..],
        &[0x00, 0x14, 0x00, 0x0b],
        &[0x00, 0x16, 0x00, 0x0c],
    ] {
        let public = Public::read(&rsa(scheme, 2048, 0)).unwrap();
        assert_eq!(public.key, key);
        assert_eq!((public.name_alg, public.name), (SHA256, Hash::Sha256));
    }
    // An exponent written out is the same key.
    assert_eq!(Public::read(&rsa(&null, 2048, 65537)).unwrap().key, key);
    assert_eq!(
        Public::read(&rsa(&null, 2048, 3)).unwrap().key,
        PublicKey::rsa(&modulus(), &[0, 0, 0, 3]).unwrap()
    );
    // A size that is not the modulus's, a signing scheme of another kind
    // of key or of no hash read here, and a byte after it.
    assert!(Public::read(&rsa(&null, 2047, 0)).is_none());
    assert!(Public::read(&rsa(&null, 1024, 0)).is_none());
    assert!(Public::read(&rsa(&[0x00, 0x18, 0x00, 0x0b], 2048, 0)).is_none());
    assert!(Public::read(&rsa(&[0x00, 0x14, 0x00, 0x12], 2048, 0)).is_none());
    assert!(Public::read(&rsa(&[0x00, 0x14], 2048, 0)).is_none());
    assert!(Public::read(&[rsa(&null, 2048, 0), vec![0]].concat()).is_none());
}

#[test]
fn an_elliptic_curve_key_s_area_is_its_key() {
    let null = NULL.to_be_bytes();
    let (x, y) = (hex(P256_X), hex(P256_Y));
    let key = PublicKey::ec(Curve::P256, &[&[4][..], &x, &y].concat()).unwrap();
    for scheme in [&null[..], &[0x00, 0x18, 0x00, 0x0b]] {
        let area = ecc(scheme, NIST_P256, NULL, &x, &y);
        assert_eq!(Public::read(&area).unwrap().key, key);
    }
    let (x, y) = (hex(P384_X), hex(P384_Y));
    let area = ecc(&null, NIST_P384, NULL, &x, &y);
    assert_eq!(
        Public::read(&area).unwrap().key,
        PublicKey::ec(Curve::P384, &[&[4][..], &x, &y].concat()).unwrap()
    );
    // P-521, a key derivation, an RSA scheme, and a coordinate too long.
    let (x, y) = (hex(P256_X), hex(P256_Y));
    assert!(Public::read(&ecc(&null, 0x0005, NULL, &x, &y)).is_none());
    assert!(Public::read(&ecc(&null, NIST_P256, 0x0020, &x, &y)).is_none());
    assert!(Public::read(&ecc(&[0x00, 0x14, 0x00, 0x0b], NIST_P256, NULL, &x, &y)).is_none());
    let long = [&[0][..], &x].concat();
    assert!(Public::read(&ecc(&null, NIST_P256, NULL, &long, &y)).is_none());
}

#[test]
fn an_area_of_another_kind_or_cut_short_is_not_read() {
    let null = NULL.to_be_bytes();
    let area = rsa(&null, 2048, 0);
    let mut other = area.clone();
    other[1] = 0x25;
    assert!(Public::read(&other).is_none());
    let mut unnamed = area.clone();
    unnamed[3] = 0x12;
    assert!(Public::read(&unnamed).is_none());
    let mut symmetric = area.clone();
    symmetric[11] = 0x06;
    assert!(Public::read(&symmetric).is_none());
    for cut in 0..area.len() {
        assert!(Public::read(&area[..cut]).is_none(), "{cut}");
    }
}

#[test]
fn a_coordinate_is_written_at_its_curve_s_length() {
    assert_eq!(
        coordinate(&[1, 2], Curve::P256).unwrap(),
        [&[0; 30][..], &[1, 2]].concat()
    );
    assert_eq!(coordinate(&[7; 48], Curve::P384).unwrap(), [7; 48]);
    assert!(coordinate(&[7; 33], Curve::P256).is_none());
}

#[test]
fn each_hash_is_the_one_its_algorithm_or_number_names() {
    for (algorithm, hash) in [
        (Algorithm::RsaPkcs1Sha1, Some(Hash::Sha1)),
        (Algorithm::RsaPkcs1Sha256, Some(Hash::Sha256)),
        (Algorithm::RsaPssSha256, Some(Hash::Sha256)),
        (Algorithm::EcdsaP256Sha256, Some(Hash::Sha256)),
        (Algorithm::RsaPkcs1Sha384, Some(Hash::Sha384)),
        (Algorithm::RsaPssSha384, Some(Hash::Sha384)),
        (Algorithm::EcdsaP384Sha384, Some(Hash::Sha384)),
        (Algorithm::RsaPkcs1Sha512, Some(Hash::Sha512)),
        (Algorithm::RsaPssSha512, Some(Hash::Sha512)),
        (Algorithm::Ed25519, None),
        (Algorithm::EcdsaP256Sha384, None),
        (Algorithm::MlDsa44, None),
    ] {
        assert_eq!(Hash::of(algorithm), hash, "{algorithm}");
    }
    for (number, hash, length) in [
        (SHA1, Hash::Sha1, 20),
        (SHA256, Hash::Sha256, 32),
        (SHA384, Hash::Sha384, 48),
        (SHA512, Hash::Sha512, 64),
    ] {
        assert_eq!(Hash::numbered(number), Some(hash));
        assert_eq!(hash.digest(b"abc").len(), length);
    }
    assert_eq!(Hash::numbered(0x0012), None);
    // The hashes of "abc" FIPS 180 gives.
    assert_eq!(
        Hash::Sha1.digest(b"abc"),
        hex("a9993e364706816aba3e25717850c26c9cd0d89d")
    );
    assert_eq!(
        Hash::Sha256.digest(b"abc"),
        hex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(Hash::Sha384.digest(b"abc")[..8], hex("cb00753f45a35e8b"));
    assert_eq!(Hash::Sha512.digest(b"abc")[..8], hex("ddaf35a193617aba"));
}

/// A `TPMS_ATTEST` with this magic, type, extra data and name.
fn attest(magic: u32, kind: u16, extra: &[u8], name: &[u8]) -> Vec<u8> {
    [
        &magic.to_be_bytes()[..],
        &kind.to_be_bytes(),
        &sized(b"signer"),
        &sized(extra),
        &[0; CLOCK_BYTES],
        &[0; 8],
        &sized(name),
        &sized(b"qualified"),
    ]
    .concat()
}

#[test]
fn what_the_tpm_signed_names_the_extra_data_and_the_key() {
    let info = attest(GENERATED, CERTIFY, b"extra", b"name");
    let read = Attest::read(&info).unwrap();
    assert_eq!((read.extra_data, read.name), (&b"extra"[..], &b"name"[..]));
    assert!(Attest::read(&attest(GENERATED + 1, CERTIFY, b"", b"")).is_none());
    assert!(Attest::read(&attest(GENERATED, 0x8014, b"", b"")).is_none());
    assert!(Attest::read(&[info.clone(), vec![0]].concat()).is_none());
    for cut in 0..info.len() {
        assert!(Attest::read(&info[..cut]).is_none(), "{cut}");
    }
}

/// A `directoryName` of `sets`, each a set of attributes, each an
/// attribute's object identifier's bytes.
fn directory(sets: &[&[&[u8]]]) -> Vec<u8> {
    let wrap = |tag: u8, content: &[u8]| {
        [&[tag, u8::try_from(content.len()).unwrap()][..], content].concat()
    };
    let sets: Vec<u8> = sets
        .iter()
        .flat_map(|set| {
            let pairs: Vec<u8> = set
                .iter()
                .flat_map(|oid| wrap(0x30, &[wrap(0x06, oid), wrap(0x0c, b"x")].concat()))
                .collect();
            wrap(0x31, &pairs)
        })
        .collect();
    wrap(0xa4, &wrap(0x30, &sets))
}

/// The subject's other names `names` are.
fn other_names(names: &[Vec<u8>]) -> Vec<u8> {
    let content = names.concat();
    [&[0x30, u8::try_from(content.len()).unwrap()][..], &content].concat()
}

#[test]
fn a_tpm_is_named_by_its_maker_model_and_version_however_its_name_is_set() {
    let [maker, model, version] = TPM_ATTRIBUTES;
    let together = directory(&[&[maker, model, version]]);
    let apart = directory(&[&[version], &[model], &[maker]]);
    let dns = vec![0x82, 0x03, b'a', b'.', b'b'];
    assert!(names_the_tpm(&other_names(std::slice::from_ref(&together))));
    assert!(names_the_tpm(&other_names(&[apart])));
    assert!(names_the_tpm(&other_names(&[
        dns.clone(),
        together.clone()
    ])));
    assert!(!names_the_tpm(&other_names(&[directory(&[&[
        maker, version
    ]])])));
    assert!(!names_the_tpm(&other_names(&[dns])));
    // Not a list of names, a name that is not one, and a byte after it.
    assert!(!names_the_tpm(&together));
    assert!(!names_the_tpm(&other_names(&[vec![
        0xa4, 0x02, 0x05, 0x00
    ]])));
    assert!(!names_the_tpm(&other_names(&[vec![0xa4, 0x00]])));
    assert!(!names_the_tpm(&other_names(&[together, vec![0x05]])));
}

#[test]
fn a_name_s_attributes_are_each_a_type_and_a_value() {
    let name =
        |content: &[u8]| [&[0x30, u8::try_from(content.len()).unwrap()][..], content].concat();
    assert_eq!(
        attributes(&name(&hex("310830060601020c0178"))).unwrap(),
        [&[2][..]]
    );
    // A set that is not one, a pair with no value, and one with more.
    assert!(attributes(&name(&hex("3000"))).is_none());
    assert!(attributes(&name(&hex("3105300306012a"))).is_none());
    assert!(attributes(&name(&hex("310b30090601020c01780500"))).is_none());
    assert!(attributes(&name(&hex("3103310100"))).is_none());
}

#[test]
fn a_reader_refuses_to_read_past_the_end() {
    let mut reader = Reader { rest: &[1] };
    assert_eq!(reader.u16(), None);
    let mut reader = Reader { rest: &[1, 2, 3] };
    assert_eq!(reader.u32(), None);
    assert_eq!(reader.u16(), Some(0x0102));
    assert_eq!(reader.end(), None);
    let mut reader = Reader {
        rest: &[0, 3, 1, 2],
    };
    assert_eq!(reader.sized(), None);
}
