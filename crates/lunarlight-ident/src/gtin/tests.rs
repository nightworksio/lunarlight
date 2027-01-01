use super::*;

/// The kind of fault reading `text` as a GTIN names.
fn refused(text: &str) -> Kind {
    Gtin::read(text).unwrap_err().reason()
}

#[test]
fn a_gtin_is_read_at_each_length_with_its_check_digit() {
    // GS1's own example of a check digit worked by hand, a UPC-A, an
    // EAN-8, an ISBN, and GS1's prefix 952 for examples at 13 and 14.
    for text in [
        "6291041500213",
        "036000291452",
        "96385074",
        "978-0-471-11709-4",
        "9521234543213",
        "09521234543213",
        "19521234543210",
    ] {
        let gtin = Gtin::read(text).unwrap();
        assert_eq!(gtin.as_str(), text.replace('-', ""));
        assert_eq!(gtin.to_string(), gtin.as_str());
    }
}

#[test]
fn spaces_hyphens_and_dots_are_left_out() {
    let gtin = Gtin::read(" 5 000169-005224.").unwrap();
    assert_eq!(gtin.as_str(), "5000169005224");
    assert_eq!(Gtin::read("5000169005224\u{a0}").unwrap(), gtin);
}

#[test]
fn a_wrong_check_digit_or_length_is_refused() {
    // A real number with its last digit changed.
    assert_eq!(refused("8710398123451"), Kind::Check);
    assert!(Gtin::read("8710398123459").is_ok());
    for every in 0..=9 {
        let text = format!("629104150021{every}");
        assert_eq!(Gtin::read(&text).is_ok(), every == 3, "{text}");
    }
    for text in ["1234567", "123456789", "12345678901", "123456789012345"] {
        assert_eq!(refused(text), Kind::Length, "{text}");
    }
}

#[test]
fn what_is_no_number_is_refused_and_never_read_in_part() {
    for (text, kind) in [
        ("", Kind::Empty),
        (" - ", Kind::Empty),
        ("5000169OO5224", Kind::Character),
        ("+5000169005224", Kind::Character),
        ("５０００１６９００５２２４", Kind::Character),
        ("anonymous", Kind::Character),
    ] {
        assert_eq!(refused(text), kind, "{text}");
    }
    assert_eq!(refused(&"1 ".repeat(40)), Kind::TooLong);
    assert_eq!(Gtin::read("1").unwrap_err().scheme(), Scheme::Gtin);
}

#[test]
fn the_fourteen_digits_say_which_are_the_same_item() {
    let twelve = Gtin::read("036000291452").unwrap();
    let thirteen = Gtin::read("0036000291452").unwrap();
    let fourteen = Gtin::read("00036000291452").unwrap();
    assert_ne!(twelve, thirteen);
    assert_eq!(twelve.fourteen(), "00036000291452");
    assert_eq!(thirteen.fourteen(), twelve.fourteen());
    assert_eq!(fourteen.fourteen(), fourteen.as_str());
    assert_eq!(Gtin::read("96385074").unwrap().fourteen(), "00000096385074");
}

#[test]
fn a_restricted_number_is_told_by_its_prefix_at_its_own_length() {
    let cases = [
        // A GTIN-13 at 20 to 29 and 02 is a region's: what a shop weighs.
        ("2012345678903", Some(Restricted::Region)),
        ("2912345678906", Some(Restricted::Region)),
        ("0212345678909", Some(Restricted::Region)),
        ("0412345678903", Some(Restricted::Company)),
        // A UPC-A is a GTIN-13 after a zero: its 2 and its 4, and its 02
        // and 04 are a GTIN-13's 002 and 004, which are open.
        ("201234567899", Some(Restricted::Region)),
        ("412345678903", Some(Restricted::Company)),
        ("021234567893", None),
        ("041234567891", None),
        // A GTIN-14 by what follows its indicator.
        ("12012345678900", Some(Restricted::Region)),
        // A GTIN-8 by its own prefixes, 0 and 2, at whatever length.
        ("20012342", Some(Restricted::Company)),
        ("01234565", Some(Restricted::Company)),
        ("000020012342", Some(Restricted::Company)),
        ("00000020012342", Some(Restricted::Company)),
        ("96385074", None),
        ("12345670", None),
        ("00000012345670", None),
        // Open: Belgium's 540, the 50 of the United Kingdom, a book.
        ("5401234567898", None),
        ("501234567890", None),
        ("9780471117094", None),
        ("0036000291452", None),
        ("19521234543210", None),
        // A GTIN-13 at 30 to 99 after a zero, a UPC-A from the United
        // States.
        ("036000291452", None),
    ];
    for (text, restricted) in cases {
        let gtin = Gtin::read(text).unwrap();
        assert_eq!(gtin.restricted(), restricted, "{text}");
    }
}

#[test]
fn every_check_digit_is_found_by_its_weights() {
    // The weights alternate from the right: one digit changed anywhere
    // changes the sum, so each such change is refused.
    let good = "6291041500213";
    for at in 0..good.len() {
        let mut bytes = good.as_bytes().to_vec();
        bytes[at] = if bytes[at] == b'9' {
            b'0'
        } else {
            bytes[at] + 1
        };
        let changed = String::from_utf8(bytes).unwrap();
        assert_eq!(refused(&changed), Kind::Check, "{changed}");
    }
}

#[test]
fn a_restriction_has_its_name() {
    assert_eq!(Restricted::Region.name(), "region");
    assert_eq!(Restricted::Company.name(), "company");
}

#[test]
fn what_gs1_keeps_out_of_open_trade_is_read_back_by_its_name() {
    assert_eq!(Restricted::ALL, [Restricted::Region, Restricted::Company]);
    for restricted in Restricted::ALL {
        assert_eq!(Restricted::named(restricted.name()), Some(restricted));
    }
    assert_eq!(Restricted::named("Region"), None);
    assert_eq!(Restricted::nearest("company_"), Some(Restricted::Company));
}
