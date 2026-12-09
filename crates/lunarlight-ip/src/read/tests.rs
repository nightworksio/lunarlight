use super::*;

#[test]
fn an_address_is_read_and_written_in_its_canonical_form() {
    for (written, canonical) in [
        ("192.0.2.1", "192.0.2.1"),
        ("0.0.0.0", "0.0.0.0"),
        ("255.255.255.255", "255.255.255.255"),
        ("2001:DB8::1", "2001:db8::1"),
        ("2001:0db8:0000:0000:0000:0000:0000:0001", "2001:db8::1"),
        ("2001:db8:0:0:1:0:0:1", "2001:db8::1:0:0:1"),
        ("2001:db8:0:1:1:1:1:1", "2001:db8:0:1:1:1:1:1"),
        ("::", "::"),
        ("::1", "::1"),
        ("1::", "1::"),
        ("1:2:3:4:5:6:7::", "1:2:3:4:5:6:7:0"),
        ("::ffff:192.0.2.1", "::ffff:192.0.2.1"),
        ("::FFFF:c000:0201", "::ffff:192.0.2.1"),
        ("::192.0.2.1", "::c000:201"),
        ("64:ff9b::192.0.2.1", "64:ff9b::c000:201"),
        ("1:2:3:4:5:6:1.2.3.4", "1:2:3:4:5:6:102:304"),
        (
            "0000:0000:0000:0000:0000:ffff:255.255.255.255",
            "::ffff:255.255.255.255",
        ),
    ] {
        assert_eq!(
            read(written).map(|address| address.to_string()),
            Ok(canonical.to_owned()),
            "{written:?}"
        );
    }
}

#[test]
fn every_other_spelling_is_refused() {
    for refused in [
        "010.0.0.1",
        "1.2.3",
        "1.2.3.4.5",
        "256.0.0.1",
        "0x7f.0.0.1",
        "127.1",
        "2130706433",
        " 1.2.3.4",
        "1.2.3.4 ",
        "１.2.3.4",
        "[::1]",
        ":::",
        "1:::2",
        "1::2::3",
        ":1::",
        "1::2:",
        "00000::",
        "1:2:3:4:5:6:7:8:9",
        "1:2:3:4:5:6:7:8::",
        "1:2:3:4:5:6:7:1.2.3.4",
        "1.2.3.4::",
        "::ffff:01.2.3.4",
        "::1.2.3",
        "g::",
        "1.2.3.4%eth0",
        "a%eth0",
    ] {
        assert_eq!(read(refused), Err(Error::Address), "{refused:?}");
    }
}

#[test]
fn a_zone_is_refused_by_its_own_kind() {
    for zoned in ["fe80::1%eth0", "fe80::1%1", "fe80::1%", "::%%"] {
        assert_eq!(read(zoned), Err(Error::Zone), "{zoned:?}");
    }
}

#[test]
fn an_empty_or_a_long_text_is_refused_before_it_is_read() {
    assert_eq!(read(""), Err(Error::Empty));
    let longest = "0000:0000:0000:0000:0000:ffff:255.255.255.255";
    assert_eq!(longest.len(), MOST_ADDRESS_BYTES);
    assert!(read(longest).is_ok());
    assert_eq!(read(&format!("{longest} ")), Err(Error::TooLong));
    assert_eq!(read(&"1".repeat(1 << 20)), Err(Error::TooLong));
    assert_eq!(read(&"é".repeat(23)), Err(Error::TooLong));
    assert_eq!(read(&"é".repeat(22)), Err(Error::Address));
}
