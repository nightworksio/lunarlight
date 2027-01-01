use super::{Bare, MOST_BYTES, MOST_FRACTION_DIGITS, MOST_TEXT_BYTES, read};
use crate::{Error, Places, System, Unit, write};

fn strict(text: &str) -> Result<u64, Error> {
    read(text, Bare::Refused)
}

#[test]
fn a_size_is_a_number_and_a_unit_by_its_symbol() {
    assert_eq!(strict("1.5 KiB"), Ok(1536));
    assert_eq!(strict("3.0 MiB"), Ok(3 << 20));
    assert_eq!(strict("512"), Ok(512));
    assert_eq!(strict("512 B"), Ok(512));
    assert_eq!(strict("2 TiB"), Ok(2 << 40));
    assert_eq!(strict("1.5 GB"), Ok(1_500_000_000));
    assert_eq!(strict("1.5GB"), Ok(1_500_000_000));
    assert_eq!(strict(" \t10 kB \n"), Ok(10_000));
    assert_eq!(strict("007 kB"), Ok(7_000));
    assert_eq!(strict("1 EiB"), Ok(1 << 60));
    assert_eq!(strict("0 EB"), Ok(0));
}

#[test]
fn a_fraction_is_read_to_the_nearest_byte_a_half_up() {
    assert_eq!(strict("0.1 KiB"), Ok(102));
    assert_eq!(strict("0.5 KiB"), Ok(512));
    assert_eq!(strict("1.0005 kB"), Ok(1001));
    assert_eq!(strict("1.0004 kB"), Ok(1000));
    assert_eq!(strict("0.00048828125 KiB"), Ok(1));
    assert_eq!(strict("0.000488281 KiB"), Ok(0));
    assert_eq!(
        strict("1.000000000000000001 EB"),
        Ok(1_000_000_000_000_000_001)
    );
}

#[test]
fn zeros_at_the_end_of_a_fraction_are_no_places() {
    assert_eq!(strict("1.0 B"), Ok(1));
    assert_eq!(strict("2.000000000000000000000000000000 GiB"), Ok(2 << 30));
    let places = format!("1.{} kB", "1".repeat(MOST_FRACTION_DIGITS));
    assert_eq!(strict(&places), Ok(1111));
    let more = format!("1.{} kB", "1".repeat(MOST_FRACTION_DIGITS + 1));
    assert_eq!(strict(&more), Err(Error::Places));
}

#[test]
fn a_number_is_digits_with_at_most_one_point_between_two() {
    for number in [
        "-1 MB", "+1 MB", "1,5 MB", "1.5.2 MB", ".5 MB", "5. MB", "½ kB", "１ kB", "1_000 B", "GB",
        "1..5 kB", "abc",
    ] {
        assert_eq!(strict(number), Err(Error::Number), "{number:?}");
    }
}

#[test]
fn a_byte_is_not_split() {
    assert_eq!(strict("1.5"), Err(Error::PartialByte));
    assert_eq!(strict("1.5 B"), Err(Error::PartialByte));
}

#[test]
fn a_spelling_that_could_mean_another_size_is_refused() {
    for spelling in [
        "1 KB", "1 kb", "1 Kb", "1 kib", "1 KIB", "1 kiB", "1 Mb", "1 mb", "1 gib", "1 b", "1 K",
        "1 k", "1 m", "1 G", "1 e",
    ] {
        assert_eq!(strict(spelling), Err(Error::Ambiguous), "{spelling:?}");
    }
    for unknown in [
        "1e3 B",
        "1 ZB",
        "1 bytes",
        "1 G B",
        "1 GB GB",
        "1 kB\u{a0}",
        "1 x",
        "10 MBB",
    ] {
        assert!(
            matches!(strict(unknown), Err(Error::Unit { .. })),
            "{unknown:?}"
        );
    }
    // A slip of a symbol is refused with the symbol it meant, and a unit
    // near none with none.
    for (unknown, meant) in [
        ("10 MBB", Some("MB")),
        // `kB` and `KiB` are each one edit from `Ki`, and `Ki` begins `KiB`.
        ("1 Ki", Some("KiB")),
        ("5 Gi", Some("GiB")),
        ("1 G B", Some("GB")),
        ("1 kB\u{a0}", Some("kB")),
        ("1 ZB", Some("B")),
        ("1 bytes", None),
        ("1 GB GB", None),
        ("1e3 B", None),
    ] {
        assert_eq!(strict(unknown), Err(Error::Unit { meant }), "{unknown:?}");
    }
}

#[test]
fn a_bare_letter_is_read_as_the_caller_says() {
    let letters = ["K", "M", "G", "T", "P", "E"];
    for (at, letter) in letters.into_iter().enumerate() {
        for written in [letter.to_owned(), letter.to_ascii_lowercase()] {
            let text = format!("1 {written}");
            assert_eq!(
                read(&text, Bare::Decimal),
                Ok(System::Decimal.units()[at + 1].bytes())
            );
            assert_eq!(
                read(&text, Bare::Binary),
                Ok(System::Binary.units()[at + 1].bytes())
            );
            assert_eq!(read(&text, Bare::Refused), Err(Error::Ambiguous));
        }
    }
    assert_eq!(read("10g", Bare::Binary), Ok(10 << 30));
    // A symbol means what it says whatever the caller says of a bare letter.
    assert_eq!(read("1 GB", Bare::Binary), Ok(1_000_000_000));
    assert_eq!(read("1 GiB", Bare::Decimal), Ok(1 << 30));
    assert_eq!(read("1 KB", Bare::Binary), Err(Error::Ambiguous));
    assert_eq!(
        read("1 Ki", Bare::Binary),
        Err(Error::Unit { meant: Some("KiB") })
    );
}

#[test]
fn nothing_past_a_signed_count_of_64_bits_is_read() {
    assert_eq!(strict("9223372036854775807"), Ok(MOST_BYTES));
    assert_eq!(strict("9223372036854775808"), Err(Error::TooLarge));
    assert_eq!(strict("18446744073709551616"), Err(Error::TooLarge));
    assert_eq!(strict("99999999999999999999999 B"), Err(Error::TooLarge));
    assert_eq!(strict("8 EiB"), Err(Error::TooLarge));
    assert_eq!(strict("7.999999999999999999 EiB"), Ok(MOST_BYTES));
    assert_eq!(strict("9.223372036854775807 EB"), Ok(MOST_BYTES));
    assert_eq!(strict("9.2233720368547758075 EB"), Err(Error::Places));
    assert_eq!(strict("9.223372036854775808 EB"), Err(Error::TooLarge));
    assert_eq!(strict("999999999999999999 EiB"), Err(Error::TooLarge));
}

#[test]
fn a_text_with_nothing_or_too_much_is_refused_before_it_is_read() {
    assert_eq!(strict(""), Err(Error::Empty));
    assert_eq!(strict(" \t\n"), Err(Error::Empty));
    let longest = format!("{:>width$}", "1 kB", width = MOST_TEXT_BYTES);
    assert_eq!(strict(&longest), Ok(1000));
    let longer = format!("{:>width$}", "1 kB", width = MOST_TEXT_BYTES + 1);
    assert_eq!(strict(&longer), Err(Error::TooLong));
}

#[test]
fn a_size_written_reads_back_as_near_as_its_places_hold() {
    for bytes in [
        0,
        1,
        999,
        1000,
        1023,
        1024,
        1536,
        1_500_000_000,
        1 << 40,
        MOST_BYTES - (1 << 50),
    ] {
        for system in System::ALL {
            let written = write(bytes, system, Places::new(3).unwrap());
            let back = strict(&written).unwrap();
            let unit = written.rsplit(' ').next().and_then(Unit::named).unwrap();
            // Three places of a unit are within half a thousandth of it.
            assert!(back.abs_diff(bytes) <= unit.bytes() / 2000 + 1, "{written}");
        }
    }
}

#[test]
fn the_most_bytes_written_in_binary_round_past_what_is_read() {
    let written = write(MOST_BYTES, System::Binary, Places::new(3).unwrap());
    assert_eq!(written, "8.000 EiB");
    assert_eq!(strict(&written), Err(Error::TooLarge));
}

#[test]
fn each_bare_is_named() {
    assert_eq!(Bare::ALL.map(Bare::name), ["refused", "decimal", "binary"]);
    assert_eq!(Bare::default(), Bare::Refused);
}

#[test]
fn what_a_bare_letter_means_is_read_back_by_its_name() {
    for bare in Bare::ALL {
        assert_eq!(Bare::named(bare.name()), Some(bare));
    }
    assert_eq!(Bare::named("Refused"), None);
    assert_eq!(Bare::nearest("refusd"), Some(Bare::Refused));
}
