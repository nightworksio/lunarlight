use super::*;

/// The kind of fault reading `text` as an IBAN names.
fn refused(text: &str) -> Kind {
    Iban::read(text).unwrap_err().reason()
}

#[test]
fn the_examples_of_the_registry_are_read() {
    // SWIFT's IBAN Registry gives one for each country; these run from the
    // shortest, Norway's 15, to the longest, Russia's 33.
    for text in [
        "NL91ABNA0417164300",
        "DE89370400440532013000",
        "GB29NWBK60161331926819",
        "BE68539007547034",
        "FR1420041010050500013M02606",
        "GR1601101250000000012300695",
        "NO9386011117947",
        "MT84MALT011000012345MTLCAST001S",
        "LC55HEMM000100010012001200023015",
        "RU0304452522540817810538091310419",
    ] {
        let iban = Iban::read(text).unwrap();
        assert_eq!(iban.as_str(), text);
        assert_eq!(iban.to_string(), text);
    }
}

#[test]
fn it_is_written_electronically_and_printed_in_fours() {
    let iban = Iban::read("nl91 abna 0417 1643 00").unwrap();
    assert_eq!(iban.as_str(), "NL91ABNA0417164300");
    assert_eq!(iban.printed(), "NL91 ABNA 0417 1643 00");
    assert_eq!(iban.country(), "NL");
    assert_eq!(iban.bban(), "ABNA0417164300");
    assert_eq!(Iban::read("NL91-ABNA-0417-1643-00").unwrap(), iban);
    assert_eq!(
        Iban::read("BE68539007547034").unwrap().printed(),
        "BE68 5390 0754 7034"
    );
}

#[test]
fn a_wrong_character_country_length_or_check_is_refused() {
    for (text, kind) in [
        ("", Kind::Empty),
        ("NL91 ABNA 0417 1643 0/", Kind::Character),
        ("NL91ÄBNA0417164300", Kind::Character),
        ("NL9", Kind::Length),
        ("1291ABNA0417164300", Kind::Form),
        ("XX91ABNA0417164300", Kind::Country),
        // The United States has no IBAN, and Greece is GR here, as ISO
        // 3166 writes it, not EL.
        ("US91ABNA0417164300", Kind::Country),
        ("EL1601101250000000012300695", Kind::Country),
        ("NL91ABNA041716430", Kind::Length),
        ("NL91ABNA04171643000", Kind::Length),
        ("NLA1ABNA0417164300", Kind::Form),
        ("NL91ABNA0417164301", Kind::Check),
        ("NL19ABNA0417164300", Kind::Check),
        ("NL91BANA0417164300", Kind::Check),
    ] {
        assert_eq!(refused(text), kind, "{text}");
    }
    assert_eq!(refused(&"NL".repeat(33)), Kind::TooLong);
}

#[test]
fn check_digits_never_given_out_are_refused_where_the_sum_holds() {
    // Each pair passes MOD 97-10: 97 and 00, 98 and 01, 02 and 99 leave
    // the same remainder. The standard's digits run from 02 to 98.
    for (given, never) in [
        ("NL97ABNA0000000075", "NL00ABNA0000000075"),
        ("NL98ABNA0000000057", "NL01ABNA0000000057"),
        ("NL02ABNA0000000039", "NL99ABNA0000000039"),
    ] {
        assert!(Iban::read(given).is_ok(), "{given}");
        assert_eq!(refused(never), Kind::Check, "{never}");
    }
}

#[test]
fn every_country_of_the_registry_has_one_length() {
    let mut codes: Vec<&str> = IBAN_LENGTHS.iter().map(|(code, _)| *code).collect();
    let sorted = codes.clone();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes, sorted, "in order, each once");
    for (code, length) in IBAN_LENGTHS {
        assert!((15..=34).contains(&length), "{code}");
        assert_eq!(length_in(code.as_bytes()), Some(length));
    }
    assert_eq!(length_in(b"GR"), Some(27));
    assert_eq!(length_in(b"EL"), None);
}
