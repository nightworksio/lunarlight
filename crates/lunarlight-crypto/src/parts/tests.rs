use super::*;

fn digest(framing: Framing, tag: &str, parts: &[&str]) -> Digest {
    parts
        .iter()
        .fold(Parts::new(framing, tag), Parts::part)
        .digest()
}

#[test]
fn a_netstring_is_its_length_in_decimal_its_bytes_and_a_comma() {
    // printf '31:lunarlight-doctor/fingerprint/1,6:doctor,1:a,0:,4:fine,1:0,' | shasum -a 256
    assert_eq!(
        digest(
            Framing::Netstring,
            "lunarlight-doctor/fingerprint/1",
            &["doctor", "a", "", "fine", "0"]
        )
        .hex(),
        "a719384987db054d7d47384ad0be46af75965c1437f72fc114a07481f5d2c3ed"
    );
}

#[test]
fn a_fixed_length_is_eight_bytes_in_the_order_its_framing_names() {
    let written = |framing: Framing, length: [u8; 8]| {
        let mut bytes = Vec::new();
        for part in [&b"tag"[..], b"\xffbytes"] {
            let mut length = length;
            length[if framing == Framing::BigEndian { 7 } else { 0 }] =
                u8::try_from(part.len()).unwrap();
            bytes.extend(length);
            bytes.extend(part);
        }
        Digest(Sha256::digest(bytes).into())
    };
    for framing in [Framing::LittleEndian, Framing::BigEndian] {
        assert_eq!(
            Parts::new(framing, "tag").part(b"\xffbytes").digest(),
            written(framing, [0; 8])
        );
    }
    let mut netstring = Parts::new(Framing::Netstring, "tag");
    netstring.push([0xff]).push("é");
    assert_eq!(
        netstring.digest(),
        Digest(Sha256::digest(b"3:tag,1:\xff,2:\xc3\xa9,").into())
    );
}

#[test]
fn no_two_lists_of_parts_are_the_same_bytes() {
    for framing in Framing::ALL {
        let lists: [(&str, &[&str]); 8] = [
            ("t", &["ab", "c"]),
            ("t", &["a", "bc"]),
            ("t", &["abc"]),
            ("t", &["a:", ""]),
            ("t", &["a", ":"]),
            ("t", &[]),
            ("t", &[""]),
            ("ta", &["bc"]),
        ];
        let digests: std::collections::HashSet<_> = lists
            .iter()
            .map(|(tag, parts)| digest(framing, tag, parts))
            .collect();
        assert_eq!(digests.len(), lists.len(), "{framing:?}");
    }
    let once = |framing| digest(framing, "t", &["a", "b"]);
    assert_ne!(once(Framing::Netstring), once(Framing::LittleEndian));
    assert_ne!(once(Framing::LittleEndian), once(Framing::BigEndian));
}

#[test]
fn a_digest_is_written_whole_or_half() {
    let digest = Digest::from_bytes(core::array::from_fn(|at| u8::try_from(at).unwrap()));
    let whole = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    assert_eq!(digest.hex(), whole);
    assert_eq!(digest.half_hex(), &whole[..32]);
    assert_eq!(digest.to_string(), whole);
    assert_eq!(format!("{digest:>66}"), format!("  {whole}"));
    assert_eq!(digest.as_bytes()[31], 31);
}

#[test]
fn a_framing_is_known_by_its_name() {
    for framing in Framing::ALL {
        assert_eq!(Framing::named(framing.name()), Some(framing));
    }
    assert_eq!(
        Framing::ALL.map(Framing::name),
        ["netstring", "little_endian", "big_endian"]
    );
    assert_eq!(Framing::named("Netstring"), None);
}

#[test]
fn the_parts_are_not_printed() {
    let parts = Parts::new(Framing::BigEndian, "tag").part("someone@example.com");
    let shown = format!("{parts:?}");
    assert_eq!(shown, "Parts { framing: BigEndian, .. }");
    assert_eq!(parts.clone().digest(), parts.digest());
}

#[test]
fn an_untagged_digest_is_its_parts_alone() {
    let mut written = Vec::new();
    for part in [&b"ab"[..], b"c"] {
        written.extend(u64::try_from(part.len()).unwrap().to_le_bytes());
        written.extend(part);
    }
    let untagged = Parts::untagged(Framing::LittleEndian)
        .part("ab")
        .part("c")
        .digest();
    assert_eq!(untagged, Digest(Sha256::digest(written).into()));
    assert_ne!(
        untagged,
        Parts::new(Framing::LittleEndian, "")
            .part("ab")
            .part("c")
            .digest()
    );
    assert_eq!(
        Parts::untagged(Framing::Netstring).part("tag").digest(),
        Parts::new(Framing::Netstring, "tag").digest()
    );
}

#[test]
fn a_digest_of_bytes_is_their_sha_256() {
    // FIPS 180-2's example of one block.
    assert_eq!(
        Digest::of("abc").hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        Digest::of([]).hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn bytes_that_come_in_pieces_have_the_digest_of_them_all() {
    let mut digesting = Digesting::new();
    assert_eq!(digesting.clone().digest(), Digest::of(""));
    for piece in ["hunter2", "", " and more"] {
        digesting.take(piece);
    }
    assert_eq!(format!("{digesting:?}"), "Digesting { .. }");
    assert_eq!(digesting.digest(), Digest::of("hunter2 and more"));
}
