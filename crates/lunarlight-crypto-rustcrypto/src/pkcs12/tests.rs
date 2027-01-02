// The certificate and the keys are of the families the default features
// turn on.
#![cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]

use aes_gcm::aes::cipher::BlockCipherDecrypt as _;
use lunarlight_crypto::der::Reader;
use lunarlight_crypto::x509::{Named, SelfSigned};
use lunarlight_testkit::{FakeRandom, answered};

use super::*;
use crate::testing::{RFC7515_A3, RFC8037, example};

/// The bytes `text` writes in hex.
fn hex(text: &str) -> Vec<u8> {
    lunarlight_testkit::vectors::unhex(text).unwrap()
}

/// A password of characters a format escapes and of one past ASCII.
fn password() -> Secret<String> {
    Secret::new("hunt\"er <2>\n\u{e9}".to_owned())
}

/// The bytes a bundle draws in its tests: 0 to 79, so each salt and IV is
/// told from the others by where it sits.
fn drawn() -> Vec<u8> {
    (0..80).collect()
}

/// An implementation that draws `drawn`, and nothing after.
fn of(drawn: Vec<u8>) -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::of(drawn))
}

/// The key a bundle's MAC is taken with.
fn mac_key(password: &str, salt: &[u8], iterations: u32) -> Zeroizing<Vec<u8>> {
    derived(
        Hash::Sha256,
        Use::Mac,
        password,
        salt,
        iterations,
        KEY_LENGTH,
    )
}

/// The Ed25519 key of RFC 8037, named `server`.
fn key() -> PrivateKey {
    let pem = example(RFC8037).key.private().unwrap().to_pem();
    PrivateKey::from_pem(&Secret::named("server", pem.expose().clone())).unwrap()
}

/// A certificate for `localhost`, made for `key`.
fn certificate(key: &PrivateKey) -> Certificate {
    let asked = SelfSigned::new([Named::dns("localhost").unwrap()]).unwrap();
    answered(asked.sign(&crate::testing::pure(), key))
        .unwrap()
        .unwrap()
}

/// The content of the next element of `reader`, which is to be `tag`.
fn next<'a>(reader: &mut Reader<'a>, tag: Tag) -> &'a [u8] {
    reader.element(tag).unwrap()
}

/// The parts of a bundle a reader takes apart: its encrypted certificates,
/// its shrouded key, the bags' attributes, and its MAC.
struct Parts {
    certificates: Encrypted,
    key: Encrypted,
    key_attributes: Vec<u8>,
    safe: Vec<u8>,
    mac: Vec<u8>,
    mac_salt: Vec<u8>,
    /// The MAC's iterations, none where they are left out as the one
    /// `macData` takes by default.
    mac_iterations: Option<Vec<u8>>,
}

/// A value encrypted under PBES2, and its parameters.
struct Encrypted {
    salt: Vec<u8>,
    iterations: Vec<u8>,
    iv: Vec<u8>,
    body: Vec<u8>,
}

/// The PBES2 `AlgorithmIdentifier` in `reader`'s next element, and the
/// parameters it names, as a reader of this bundle takes them apart.
fn pbes2(reader: &mut Reader<'_>) -> Encrypted {
    let mut algorithm = Reader::new(next(reader, Tag::SEQUENCE));
    assert_eq!(next(&mut algorithm, Tag::OID), PBES2);
    let mut parameters = Reader::new(next(&mut algorithm, Tag::SEQUENCE));
    let mut derivation = Reader::new(next(&mut parameters, Tag::SEQUENCE));
    assert_eq!(next(&mut derivation, Tag::OID), PBKDF2);
    let mut kdf = Reader::new(next(&mut derivation, Tag::SEQUENCE));
    let salt = next(&mut kdf, Tag::OCTET_STRING).to_vec();
    let iterations = next(&mut kdf, Tag::INTEGER).to_vec();
    let mut prf = Reader::new(next(&mut kdf, Tag::SEQUENCE));
    assert_eq!(next(&mut prf, Tag::OID), HMAC_WITH_SHA256);
    assert_eq!(prf.rest(), NULL);
    assert!(kdf.is_empty());
    let mut scheme = Reader::new(next(&mut parameters, Tag::SEQUENCE));
    assert_eq!(next(&mut scheme, Tag::OID), AES256_CBC);
    let iv = next(&mut scheme, Tag::OCTET_STRING).to_vec();
    assert!(algorithm.is_empty() && parameters.is_empty() && scheme.is_empty());
    Encrypted {
        salt,
        iterations,
        iv,
        body: Vec::new(),
    }
}

/// The one bag of the `SafeContents` `contents`, which is to be of the type
/// `named`: its value and its attributes.
fn bag(contents: &[u8], named: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut bags = Reader::new(der::whole(contents, Tag::SEQUENCE).unwrap());
    let mut bag = Reader::new(next(&mut bags, Tag::SEQUENCE));
    assert!(bags.is_empty());
    assert_eq!(next(&mut bag, Tag::OID), named);
    let value = next(&mut bag, Tag::explicit(0)).to_vec();
    let attributes = bag.any().unwrap().encoded().to_vec();
    assert!(bag.is_empty());
    (value, attributes)
}

/// `bundle` taken apart, as RFC 7292 lays it out.
fn parts(bundle: &[u8]) -> Parts {
    let mut pfx = Reader::new(der::whole(bundle, Tag::SEQUENCE).unwrap());
    assert_eq!(next(&mut pfx, Tag::INTEGER), [3]);
    let mut authenticated = Reader::new(next(&mut pfx, Tag::SEQUENCE));
    assert_eq!(next(&mut authenticated, Tag::OID), DATA);
    let mut wrapped = Reader::new(next(&mut authenticated, Tag::explicit(0)));
    let safe = next(&mut wrapped, Tag::OCTET_STRING).to_vec();
    let mut mac_data = Reader::new(next(&mut pfx, Tag::SEQUENCE));
    assert!(pfx.is_empty() && authenticated.is_empty() && wrapped.is_empty());

    let mut digest_info = Reader::new(next(&mut mac_data, Tag::SEQUENCE));
    let mut digest_algorithm = Reader::new(next(&mut digest_info, Tag::SEQUENCE));
    assert_eq!(next(&mut digest_algorithm, Tag::OID), SHA256);
    assert_eq!(digest_algorithm.rest(), NULL);
    let mac = next(&mut digest_info, Tag::OCTET_STRING).to_vec();
    let mac_salt = next(&mut mac_data, Tag::OCTET_STRING).to_vec();
    let mac_iterations = (!mac_data.is_empty()).then(|| next(&mut mac_data, Tag::INTEGER).to_vec());
    assert!(mac_data.is_empty());

    let mut infos = Reader::new(der::whole(&safe, Tag::SEQUENCE).unwrap());
    let mut first = Reader::new(next(&mut infos, Tag::SEQUENCE));
    assert_eq!(next(&mut first, Tag::OID), ENCRYPTED_DATA);
    let mut encrypted_data =
        Reader::new(der::whole(next(&mut first, Tag::explicit(0)), Tag::SEQUENCE).unwrap());
    assert_eq!(next(&mut encrypted_data, Tag::INTEGER), [0]);
    let mut information = Reader::new(next(&mut encrypted_data, Tag::SEQUENCE));
    assert_eq!(next(&mut information, Tag::OID), DATA);
    let mut certificates = pbes2(&mut information);
    certificates.body = next(&mut information, Tag::implicit(0)).to_vec();

    let mut second = Reader::new(next(&mut infos, Tag::SEQUENCE));
    assert!(infos.is_empty());
    assert_eq!(next(&mut second, Tag::OID), DATA);
    let mut held = Reader::new(next(&mut second, Tag::explicit(0)));
    let (shrouded, key_attributes) = bag(next(&mut held, Tag::OCTET_STRING), SHROUDED_KEY_BAG);
    let mut shrouded = Reader::new(der::whole(&shrouded, Tag::SEQUENCE).unwrap());
    let mut key = pbes2(&mut shrouded);
    key.body = next(&mut shrouded, Tag::OCTET_STRING).to_vec();

    Parts {
        certificates,
        key,
        key_attributes,
        safe,
        mac,
        mac_salt,
        mac_iterations,
    }
}

/// What `encrypted` holds, opened under `password`, where the password is
/// the one it was encrypted under and its padding is whole.
fn opened(encrypted: &Encrypted, password: &str) -> Option<Vec<u8>> {
    let iterations = u32::from_be_bytes(
        [
            vec![0; 4_usize.checked_sub(encrypted.iterations.len()).unwrap()],
            encrypted.iterations.clone(),
        ]
        .concat()
        .try_into()
        .unwrap(),
    );
    let mut key = [0; KEY_LENGTH];
    pbkdf2::pbkdf2_hmac::<Sha256>(password.as_bytes(), &encrypted.salt, iterations, &mut key);
    deciphered(&key, encrypted)
}

/// What `encrypted` holds under the AES-256 key `key`, where its padding is
/// whole.
fn deciphered(key: &[u8; KEY_LENGTH], encrypted: &Encrypted) -> Option<Vec<u8>> {
    let cipher = Aes256::new_from_slice(key).unwrap();
    let mut chain = encrypted.iv.clone();
    let mut plain = Vec::new();
    for block in encrypted.body.as_chunks::<BLOCK>().0 {
        let mut held = Block::from(*block);
        cipher.decrypt_block(&mut held);
        plain.extend(held.iter().zip(&chain).map(|(byte, link)| byte ^ link));
        chain = block.to_vec();
    }
    let padding = *plain.last()?;
    let kept = plain.len().checked_sub(usize::from(padding))?;
    let whole = (1..=16).contains(&padding) && plain[kept..].iter().all(|&byte| byte == padding);
    whole.then(|| plain[..kept].to_vec())
}

#[test]
fn the_mac_key_is_derived_as_openssl_derives_it() {
    // What `openssl kdf -keylen 32 -kdfopt digest:SHA256 -kdfopt
    // hexpass:<password> -kdfopt hexsalt:<salt> -kdfopt iter:<n> -kdfopt
    // id:3 PKCS12KDF` answers, the password as a `BMPString` ending in two
    // zero bytes.
    for (password, salt, iterations, key) in [
        (
            "",
            "000102030405060708090a0b0c0d0e0f",
            1,
            "a82c5d9f500a7d94e836a2f35b04a320e5c53645c2aec0a27a2ee81819766e6a",
        ),
        (
            "",
            "000102030405060708090a0b0c0d0e0f",
            2048,
            "ebfa27576d2ba59b6b65690f065240e92e9978c8b8d18ed7b5dafa281741a54e",
        ),
        (
            "Caf\u{e9}",
            "f0e1d2c3b4a5968778695a4b3c2d1e0f",
            10_000,
            "ea5b57312b7128987a8e18069bb709cc640ad7fdb75b2bb5e19591892235871a",
        ),
        // A character past the first plane, written as two units.
        (
            "\u{1f600}",
            "00",
            3,
            "5ff2bfc1ca7fbb9262b20d4e957cd142e0cba952760b81505c066667ff3f58ae",
        ),
    ] {
        let derived = mac_key(password, &hex(salt), iterations);
        assert_eq!(derived.as_slice(), hex(key), "{password:?} {iterations}");
    }
}

#[test]
fn a_salt_or_a_password_longer_than_a_block_is_filled_to_whole_blocks() {
    let long = vec![7; 65];
    let filled = derive::filled(&long, SHA256_BLOCK);
    assert_eq!(filled.len(), 128);
    assert!(filled.iter().all(|&byte| byte == 7));
    let short = derive::filled(&[1, 2, 3], SHA256_BLOCK);
    assert_eq!(*short, [1, 2, 3].repeat(22)[..64]);
    assert_eq!(*derive::filled(&[], SHA256_BLOCK), Vec::<u8>::new());
}

#[test]
fn cbc_encrypts_as_nist_and_pads_as_pkcs7() {
    // SP 800-38A, F.2.5, its first block, and the whole block of padding
    // OpenSSL's `enc -aes-256-cbc` writes after it.
    let key: [u8; KEY_LENGTH] =
        hex("603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4")
            .try_into()
            .unwrap();
    let iv: [u8; BLOCK] = hex("000102030405060708090a0b0c0d0e0f").try_into().unwrap();
    let encrypted = cbc(&key, iv, &hex("6bc1bee22e409f96e93d7e117393172a"));
    assert_eq!(
        encrypted,
        hex("f58c4c04d6e5f1ba779eabfb5f7bfbd6485a5c81519cf378fa36d42b8547edc0")
    );
    assert_eq!(cbc(&key, iv, b"").len(), BLOCK);
    for length in [1, 15, 16, 17, 31, 32] {
        let plain = vec![0xa5; length];
        let encrypted = Encrypted {
            salt: Vec::new(),
            iterations: vec![1],
            iv: iv.to_vec(),
            body: cbc(&key, iv, &plain),
        };
        assert_eq!(
            encrypted.body.len(),
            (length / BLOCK + 1) * BLOCK,
            "{length}"
        );
        assert_eq!(deciphered(&key, &encrypted), Some(plain), "{length}");
    }
}

#[test]
fn a_bundle_holds_the_certificate_and_the_key_under_its_password() {
    let key = key();
    let certificate = certificate(&key);
    let password = password();
    let bundle = of(drawn())
        .bundled(
            &certificate,
            &key,
            &Bundling::new(&password).named("Caf\u{e9} server"),
        )
        .unwrap();
    assert_eq!(bundle.name(), Some("server"));
    let taken = parts(bundle.expose());

    // Its salts and IVs are drawn in their order, and every key is derived
    // with as many iterations.
    let sixteen = |at: u8| (at..at + 16).collect::<Vec<u8>>();
    assert_eq!(taken.certificates.salt, sixteen(0));
    assert_eq!(taken.certificates.iv, sixteen(16));
    assert_eq!(taken.key.salt, sixteen(32));
    assert_eq!(taken.key.iv, sixteen(48));
    assert_eq!(taken.mac_salt, sixteen(64));
    for iterations in [&taken.certificates.iterations, &taken.key.iterations] {
        assert_eq!(iterations, &[0x27, 0x10]);
    }
    assert_eq!(taken.mac_iterations, Some(vec![0x27, 0x10]));

    // The MAC holds the whole to its password, and the key and the
    // certificate open under it alone.
    let mut hmac = Hmac::<Sha256>::new_from_slice(
        mac_key(password.expose(), &taken.mac_salt, 10_000).as_slice(),
    )
    .unwrap();
    hmac.update(&taken.safe);
    assert_eq!(hmac.finalize().into_bytes().as_slice(), taken.mac);
    assert_eq!(
        opened(&taken.key, password.expose()).unwrap(),
        *key.pkcs8_der().expose()
    );
    assert_ne!(
        opened(&taken.key, ""),
        Some(key.pkcs8_der().expose().clone())
    );
    let certificates = opened(&taken.certificates, password.expose()).unwrap();
    let (value, attributes) = bag(&certificates, CERT_BAG);
    let mut value = Reader::new(der::whole(&value, Tag::SEQUENCE).unwrap());
    assert_eq!(next(&mut value, Tag::OID), X509_CERTIFICATE);
    let mut held = Reader::new(next(&mut value, Tag::explicit(0)));
    assert_eq!(next(&mut held, Tag::OCTET_STRING), certificate.der());

    // Both bags carry the certificate's hash and the name, in a set sorted
    // as DER sorts one: the name's identifier ends in 20, the hash's in 21.
    assert_eq!(attributes, taken.key_attributes);
    let mut set = Reader::new(der::whole(&attributes, Tag::SET).unwrap());
    let mut name = Reader::new(next(&mut set, Tag::SEQUENCE));
    assert_eq!(next(&mut name, Tag::OID), FRIENDLY_NAME);
    let written = der::whole(next(&mut name, Tag::SET), BMP_STRING).unwrap();
    assert_eq!(written, hex("00430061006600e90020007300650072007600650072"));
    let mut hash = Reader::new(next(&mut set, Tag::SEQUENCE));
    assert_eq!(next(&mut hash, Tag::OID), LOCAL_KEY_ID);
    let identifier = der::whole(next(&mut hash, Tag::SET), Tag::OCTET_STRING).unwrap();
    assert_eq!(identifier, Sha256::digest(certificate.der()).as_slice());
    assert!(set.is_empty());
}

#[test]
fn a_bundle_without_a_name_or_a_password_carries_the_hash_alone() {
    let key = key();
    let certificate = certificate(&key);
    let password = Secret::new(String::new());
    let bundling = Bundling::new(&password).iterated(1).below_floor();
    let bundle = of(drawn()).bundled(&certificate, &key, &bundling).unwrap();
    let taken = parts(bundle.expose());
    // A MAC of one iteration leaves them out, as DER leaves out a value
    // its field takes by default, while PBKDF2's count has none.
    assert_eq!(taken.mac_iterations, None);
    assert_eq!(taken.key.iterations, [1]);
    assert_eq!(opened(&taken.key, "").unwrap(), *key.pkcs8_der().expose());
    let identifier = der::write(Tag::OCTET_STRING, &[&Sha256::digest(certificate.der())]);
    let only = der::write(
        Tag::SEQUENCE,
        &[&oid(LOCAL_KEY_ID), &der::write(Tag::SET, &[&identifier])],
    );
    assert_eq!(taken.key_attributes, der::write(Tag::SET, &[&only]));
    let certificates = opened(&taken.certificates, "").unwrap();
    assert_eq!(bag(&certificates, CERT_BAG).1, taken.key_attributes);

    // The same bytes drawn make the same bundle, and others another.
    let again = of(drawn()).bundled(&certificate, &key, &bundling).unwrap();
    assert_eq!(again.expose(), bundle.expose());
    let other = of(vec![1; 80])
        .bundled(&certificate, &key, &bundling)
        .unwrap();
    assert_ne!(other.expose(), bundle.expose());
    let most = Bundling::new(&password).iterated(MOST_PKCS12_ITERATIONS);
    let written = of(drawn()).bundled(&certificate, &key, &most).unwrap();
    assert_eq!(
        parts(written.expose()).mac_iterations,
        Some(vec![0x01, 0x86, 0xa0])
    );
}

#[test]
fn what_a_bundle_cannot_hold_is_refused_in_its_order() {
    let key = key();
    let certificate = certificate(&key);
    let password = Secret::new("p".to_owned());
    let bundled =
        |bundling: Bundling<'_>, drawn: Vec<u8>| of(drawn).bundled(&certificate, &key, &bundling);
    for iterations in [0, MOST_PKCS12_ITERATIONS + 1, u32::MAX] {
        let bundling = Bundling::new(&password).iterated(iterations).named("");
        assert_eq!(bundled(bundling, drawn()), Err(BundleError::Iterations));
    }
    // Fewer iterations than the floor, refused where the bundling does not
    // ask for them by name and before the name is, and none still refused
    // where it does.
    for iterations in [1, FLOOR_PKCS12_ITERATIONS - 1] {
        let bundling = Bundling::new(&password).iterated(iterations).named("");
        assert_eq!(bundled(bundling, drawn()), Err(BundleError::BelowFloor));
        let below = Bundling::new(&password).iterated(iterations).below_floor();
        assert!(bundled(below, drawn()).is_ok());
    }
    let none = Bundling::new(&password).iterated(0).below_floor();
    assert_eq!(bundled(none, drawn()), Err(BundleError::Iterations));
    let floor = Bundling::new(&password).iterated(FLOOR_PKCS12_ITERATIONS);
    assert!(bundled(floor, drawn()).is_ok());
    for name in ["", "\u{1f600}", "a\u{10000}"] {
        let bundling = Bundling::new(&password).named(name);
        assert_eq!(bundled(bundling, drawn()), Err(BundleError::Name));
    }
    assert!(bundled(Bundling::new(&password).named("\u{ffff}"), drawn()).is_ok());

    // A key that is not the certificate's, and one whose public half is not
    // worked out here, refused before a byte is drawn.
    let other = example(RFC7515_A3).key.private().unwrap().clone();
    let unpaired = of(drawn()).bundled(&certificate, &other, &Bundling::new(&password));
    assert_eq!(unpaired, Err(BundleError::Unpaired));
    let pkcs1 = [
        0x30, 0x1c, 0x02, 0x01, 0x00, 0x02, 0x02, 0x00, 0xc5, 0x02, 0x01, 0x03, 0x02, 0x01, 0x05,
        0x02, 0x01, 0x07, 0x02, 0x01, 0x0b, 0x02, 0x01, 0x0d, 0x02, 0x01, 0x11, 0x02, 0x01, 0x13,
    ];
    let toy = PrivateKey::from_pkcs1(&Secret::named("TOY", pkcs1.to_vec())).unwrap();
    let refused = of(drawn()).bundled(&certificate, &toy, &Bundling::new(&password));
    let name = Some("TOY".to_owned());
    assert_eq!(
        refused,
        Err(BundleError::Crypto(CryptoError::Refused { name }))
    );

    // No random bytes to draw.
    let short = bundled(Bundling::new(&password), vec![0; 79]);
    assert_eq!(
        short,
        Err(BundleError::Crypto(CryptoError::Unsealable {
            name: Some("server".to_owned())
        }))
    );
}

#[test]
fn a_refusal_is_named_and_says_why() {
    let refusals = [
        (BundleError::Iterations, "iterations"),
        (BundleError::BelowFloor, "below_floor"),
        (BundleError::Name, "name"),
        (BundleError::Unpaired, "unpaired"),
        (
            BundleError::Crypto(CryptoError::Unsealable { name: None }),
            "unsealable",
        ),
    ];
    for (refusal, kind) in refusals {
        assert_eq!(refusal.kind(), kind);
        assert_ne!(refusal.to_string(), "");
        if refusal == BundleError::BelowFloor {
            assert!(refusal.to_string().contains("10000"), "{refusal}");
        }
        assert_eq!(
            std::error::Error::source(&refusal).is_some(),
            matches!(refusal, BundleError::Crypto(_))
        );
    }
    assert!(BundleError::Iterations.to_string().contains("100000"));
}

#[test]
fn nothing_of_the_password_is_shown() {
    let password = password();
    let bundling = Bundling::new(&password).named("server");
    let shown = format!("{bundling:?}");
    assert!(!shown.contains("hunt"), "{shown}");
    assert!(
        shown.contains("server") && shown.contains("10000"),
        "{shown}"
    );
}
