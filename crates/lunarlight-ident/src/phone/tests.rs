use super::*;

/// The Netherlands: calling code 31, trunk prefix 0, exit prefix 00.
fn dutch() -> Dialling {
    Dialling::new(31).unwrap()
}

/// What reading `text` in the Netherlands answers.
fn in_dutch(text: &str) -> Result<String, Kind> {
    Phone::read_in(text, &dutch())
        .map(|phone| phone.to_string())
        .map_err(|error| error.reason())
}

#[test]
fn every_dutch_spelling_of_one_number_is_one_number() {
    for text in [
        "06 1234 5678",
        "06-12345678",
        "0612345678",
        "+31 6 12345678",
        "+31 (0)6-12345678",
        "+31(0)612345678",
        "0031 6 12345678",
        "0031 (0)6 12345678",
        "(06) 12 34 56 78",
        "06/12345678",
        "06.12.34.56.78",
        "\u{a0}+31\u{a0}6\u{a0}12345678\u{a0}",
    ] {
        assert_eq!(in_dutch(text).as_deref(), Ok("+31612345678"), "{text}");
    }
    assert_eq!(in_dutch("0032 470 12 34 56").as_deref(), Ok("+32470123456"));
    assert_eq!(in_dutch("010-1234567").as_deref(), Ok("+31101234567"));
    assert_eq!(
        in_dutch("+31 (0)10 123 45 67").as_deref(),
        Ok("+31101234567")
    );
    // A trunk digit in brackets within the country is the zero it is.
    assert_eq!(in_dutch("(0)10 123 45 67").as_deref(), Ok("+31101234567"));
}

#[test]
fn an_international_number_needs_no_plan() {
    // Ofcom keeps 020 7946 0000 to 0999 for drama, and North America
    // 555-0100 to 0199 for fiction.
    for (text, read) in [
        ("+44 20 7946 0958", "+442079460958"),
        ("+44 (0)20 7946 0958", "+442079460958"),
        ("+1 (212) 555-0123", "+12125550123"),
        ("+1 212.555.0123", "+12125550123"),
        ("+683 4002", "+6834002"),
        ("+999 9999 9999 9999", "+999999999999999"),
    ] {
        let phone = Phone::read(text).unwrap();
        assert_eq!(phone.as_str(), read, "{text}");
        assert_eq!(phone.to_string(), read);
        assert_eq!(phone.digits(), &read[1..]);
    }
}

#[test]
fn what_cannot_be_read_without_a_numbering_plan_is_refused_or_kept_as_written() {
    for (text, kind) in [
        ("", Kind::Empty),
        ("+", Kind::Empty),
        ("( ) -", Kind::Empty),
        ("anonymous", Kind::Character),
        ("+31 6 12345678 ext. 12", Kind::Character),
        ("+31 6 1234567８", Kind::Character),
        ("+31 6 +12345678", Kind::Form),
        ("++31 6 12345678", Kind::Form),
        ("31+", Kind::Form),
        ("+031 6 12345678", Kind::Form),
        ("+123456", Kind::Length),
        ("+1234567890123456", Kind::Length),
        // Without a plan, only a number in international form is read.
        ("06 12345678", Kind::National),
        ("0031 6 12345678", Kind::National),
    ] {
        assert_eq!(Phone::read(text).unwrap_err().reason(), kind, "{text}");
    }
    assert_eq!(
        Phone::read(&"1".repeat(65)).unwrap_err().reason(),
        Kind::TooLong
    );
    // A trunk digit in brackets is left out wherever it stands.
    assert_eq!(
        Phone::read("+(0)31 6 12345678").unwrap().as_str(),
        "+31612345678"
    );
    // A zero after the calling code is kept: Italy's numbers keep theirs.
    assert_eq!(
        Phone::read("+39 06 1234 5678").unwrap().as_str(),
        "+390612345678"
    );
    assert_eq!(
        Phone::read("+31 06 12345678").unwrap().as_str(),
        "+310612345678"
    );
}

#[test]
fn a_national_number_starts_with_the_trunk_prefix() {
    assert_eq!(in_dutch("612345678"), Err(Kind::National));
    assert_eq!(in_dutch("31612345678"), Err(Kind::National));
    assert_eq!(in_dutch("0"), Err(Kind::Length));
    // A country that dials no trunk prefix takes the number as it is.
    let italian = Dialling::new(39).unwrap().trunk("").unwrap();
    let phone = Phone::read_in("06 1234 5678", &italian).unwrap();
    assert_eq!(phone.as_str(), "+390612345678");
    // North America, read without its optional 1.
    let american = Dialling::new(1)
        .unwrap()
        .trunk("")
        .unwrap()
        .exit("011")
        .unwrap();
    for text in ["(212) 555-0123", "011 1 212 555 0123", "+1 212 555 0123"] {
        assert_eq!(
            Phone::read_in(text, &american).unwrap().as_str(),
            "+12125550123",
            "{text}"
        );
    }
    // A trunk digit in brackets is no part of an exit prefix.
    assert_eq!(
        in_dutch("(0)031 6 12345678").as_deref(),
        Ok("+31031612345678")
    );
}

#[test]
fn a_number_is_dialled_as_its_country_or_another_dials_it() {
    let mobile = Phone::read("+31 6 12345678").unwrap();
    assert_eq!(mobile.dialled_from(&dutch()), "0612345678");
    let belgian = Dialling::new(32).unwrap();
    assert_eq!(mobile.dialled_from(&belgian), "0031612345678");
    let american = Dialling::new(1)
        .unwrap()
        .trunk("")
        .unwrap()
        .exit("011")
        .unwrap();
    assert_eq!(mobile.dialled_from(&american), "01131612345678");
    let new_york = Phone::read("+1 212 555 0123").unwrap();
    assert_eq!(new_york.dialled_from(&american), "2125550123");
}

#[test]
fn a_plan_takes_a_calling_code_and_prefixes_of_digits() {
    let plan = dutch();
    assert_eq!(
        (plan.code(), plan.trunk_prefix(), plan.exit_prefix()),
        (31, "0", "00")
    );
    assert!(Dialling::new(0).is_none());
    assert!(Dialling::new(1).is_some());
    assert!(Dialling::new(999).is_some());
    assert!(Dialling::new(1000).is_none());
    assert_eq!(dutch().trunk("8").unwrap().trunk_prefix(), "8");
    assert_eq!(dutch().trunk("").unwrap().trunk_prefix(), "");
    assert!(dutch().trunk("0000").is_some());
    assert!(dutch().trunk("00000").is_none());
    assert!(dutch().trunk("0a").is_none());
    assert_eq!(dutch().exit("0011").unwrap().exit_prefix(), "0011");
    assert!(dutch().exit("").is_none());
    assert!(dutch().exit("00000").is_none());
    assert!(dutch().exit("+").is_none());
}
