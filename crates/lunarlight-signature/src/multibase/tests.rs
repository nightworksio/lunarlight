use super::*;

/// The multibase draft's own examples of base58btc.
#[test]
fn bytes_are_written_as_bitcoin_s_base58_after_a_z() {
    for (bytes, text) in [
        (&b""[..], "z"),
        (&[0][..], "z1"),
        (&[0, 0, 1][..], "z112"),
        (&[0xff][..], "z5Q"),
        (&[1, 0][..], "z5R"),
        (b"Hello World!", "z2NEpo7TZRRrLZSi2U"),
        (
            b"The quick brown fox jumps over the lazy dog.",
            "zUSm3fpXnKG5EUBx2ndxBDMPVciP5hGey2Jh4NDv6gmeo1LkMeiKrLJUUBk6Z",
        ),
    ] {
        assert_eq!(encode(bytes), text);
        assert_eq!(decode(text, bytes.len()).as_deref(), Some(bytes));
    }
}

#[test]
fn text_without_the_prefix_or_outside_the_alphabet_writes_nothing() {
    for text in ["", "2NEpo7TZRRrLZSi2U", "f00", "z0", "zIl", "zO", "z\u{e9}"] {
        assert_eq!(decode(text, 8), None, "{text}");
    }
}

#[test]
fn text_longer_than_its_most_bytes_need_is_refused_before_it_is_decoded() {
    let most = Codec::ED25519.decoded_length();
    let widest = encode(&vec![0xff; most]);
    assert_eq!(widest.len() - 1, longest(most));
    assert_eq!(decode(&widest, most), Some(vec![0xff; most]));
    assert_eq!(decode(&widest, most - 1), None);
    let zeros = format!("z{}", "1".repeat(longest(most)));
    assert_eq!(decode(&zeros, most), None);
    assert_eq!(decode(&zeros, longest(most)), Some(vec![0; longest(most)]));
    let longer = format!("z{}", "1".repeat(longest(most) + 1));
    assert_eq!(decode(&longer, longest(most)), None);
    let flood = format!("z{}", "2".repeat(1_000_000));
    assert_eq!(decode(&flood, most), None);
    assert_eq!(longest(0), 1);
    assert_eq!(longest(1000), 1367);
    assert_eq!(longest(usize::MAX), usize::MAX / THOUSAND + 1);
}

#[test]
fn an_ed25519_key_is_a_multikey_of_its_prefix_and_its_32_bytes() {
    assert_eq!(Codec::ED25519.decoded_length(), 34);
    let key = [0x11; 32];
    let written = Codec::ED25519.write(&key).expect("it is 32 bytes");
    assert!(written.starts_with("z6Mk"), "{written}");
    assert_eq!(
        decode(&written, 34).as_deref().map(|bytes| &bytes[..2]),
        Some(&[0xed, 0x01][..])
    );
    assert_eq!(Codec::ED25519.read(&written), Some(key.to_vec()));
}

#[test]
fn a_multikey_of_another_codec_or_length_is_not_read_as_one() {
    let key = [0x11; 32];
    assert_eq!(Codec::ED25519.write(&key[1..]), None);
    assert_eq!(Codec::ED25519.write(&[0x11; 33]), None);
    assert_eq!(
        Codec::ED25519.read(&encode(&[&[0xe7, 0x01][..], &key].concat())),
        None
    );
    assert_eq!(
        Codec::ED25519.read(&encode(&[&[0xed, 0x01][..], &key[1..]].concat())),
        None
    );
    assert_eq!(Codec::ED25519.read("nope"), None);
    let p256 = Codec::new(&[0x80, 0x24], 33);
    let compressed = [2; 33];
    let written = p256.write(&compressed).expect("it is 33 bytes");
    assert!(written.starts_with("zDn"), "{written}");
    assert_eq!(p256.read(&written), Some(compressed.to_vec()));
    assert_eq!(Codec::ED25519.read(&written), None);
}

/// A generator that is the same on every run, so a case that fails fails
/// again.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn decoding_reads_back_what_encoding_wrote() {
    let mut draw = Draw(0x1234_5678_9abc_def1);
    for _ in 0..500 {
        let length = usize::try_from(draw.next() % 64).unwrap();
        let zeros = usize::try_from(draw.next() % 4).unwrap();
        let mut bytes = vec![0; zeros.min(length)];
        bytes.extend((bytes.len()..length).map(|_| u8::try_from(draw.next() % 256).unwrap()));
        assert_eq!(
            decode(&encode(&bytes), bytes.len()),
            Some(bytes.clone()),
            "{bytes:?}"
        );
    }
}
