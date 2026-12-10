use super::{MOST_PLACES, Places, Written, rounded, write};
use crate::{System, Unit};

const KIB: u64 = 1 << 10;
const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;

fn decimal(bytes: u64) -> String {
    write(bytes, System::Decimal, Places::ONE)
}

fn binary(bytes: u64) -> String {
    write(bytes, System::Binary, Places::ONE)
}

#[test]
fn a_size_is_written_in_the_largest_unit_it_fills() {
    assert_eq!(binary(0), "0 B");
    assert_eq!(binary(512), "512 B");
    assert_eq!(binary(1536), "1.5 KiB");
    assert_eq!(binary(3 * MIB), "3.0 MiB");
    assert_eq!(binary(10 * GIB + 512 * MIB), "10.5 GiB");
    assert_eq!(binary(2 * KIB.pow(4)), "2.0 TiB");
    assert_eq!(decimal(2_100_000_000), "2.1 GB");
    assert_eq!(decimal(999_000_000), "999.0 MB");
    assert_eq!(decimal(999), "999 B");
    assert_eq!(decimal(1000), "1.0 kB");
    assert_eq!(binary(1023), "1023 B");
    assert_eq!(binary(1024), "1.0 KiB");
}

#[test]
fn a_gigabyte_is_a_thousand_megabytes_and_a_gibibyte_1024_mebibytes() {
    assert_eq!(decimal(1_500_000_000), "1.5 GB");
    assert_eq!(binary(1_500_000_000), "1.4 GiB");
}

#[test]
fn a_size_is_rounded_not_cut() {
    assert_eq!(binary(2 * GIB - 1), "2.0 GiB");
    assert_eq!(binary(GIB + 550 * MIB), "1.5 GiB");
    assert_eq!(decimal(1_049_999), "1.0 MB");
    // Exactly between 1.0 and 1.1: the larger.
    assert_eq!(decimal(1_050_000), "1.1 MB");
    assert_eq!(decimal(1_150_000), "1.2 MB");
    assert_eq!(decimal(1_250_000), "1.3 MB");
}

#[test]
fn a_size_that_rounds_up_to_the_next_unit_is_written_in_it() {
    assert_eq!(decimal(999_949), "999.9 kB");
    assert_eq!(decimal(999_950), "1.0 MB");
    assert_eq!(decimal(999_999), "1.0 MB");
    assert_eq!(binary(MIB - 52), "1023.9 KiB");
    assert_eq!(binary(MIB - 51), "1.0 MiB");
    assert_eq!(binary(1000 * KIB), "1000.0 KiB");
}

#[test]
fn the_largest_units_have_none_above_them() {
    assert_eq!(decimal(u64::MAX), "18.4 EB");
    assert_eq!(binary(u64::MAX), "16.0 EiB");
    assert_eq!(binary(1 << 63), "8.0 EiB");
    assert_eq!(decimal(i64::MAX.unsigned_abs()), "9.2 EB");
}

#[test]
fn places_are_as_many_as_asked_for_and_kept_when_zero() {
    let three = Places::new(3).unwrap();
    let none = Places::new(0).unwrap();
    assert_eq!(write(1_500_000_000, System::Decimal, three), "1.500 GB");
    assert_eq!(write(1_050_000_000, System::Decimal, three), "1.050 GB");
    assert_eq!(write(1_234_567, System::Binary, three), "1.177 MiB");
    assert_eq!(write(1_500_000_000, System::Decimal, none), "2 GB");
    assert_eq!(write(1_499_999_999, System::Decimal, none), "1 GB");
    assert_eq!(write(999_500, System::Decimal, none), "1 MB");
    assert_eq!(write(512, System::Decimal, three), "512 B");
    assert_eq!(Places::new(MOST_PLACES + 1), None);
    assert_eq!(Places::default(), Places::ONE);
    assert_eq!(three.get(), 3);
}

#[test]
fn the_parts_are_the_number_and_the_unit() {
    let written = Written::of(1_050_000_000, System::Decimal, Places::new(3).unwrap());
    assert_eq!(
        (
            written.whole(),
            written.fraction(),
            written.places(),
            written.unit()
        ),
        (1, 50, 3, Unit::Gigabyte)
    );
    let bytes = Written::of(512, System::Binary, Places::ONE);
    assert_eq!(
        (
            bytes.whole(),
            bytes.fraction(),
            bytes.places(),
            bytes.unit()
        ),
        (512, 0, 0, Unit::Byte)
    );
}

#[test]
fn rounding_is_exact_in_whole_numbers() {
    assert_eq!(rounded(u64::MAX, 1000, 1), u64::MAX);
    assert_eq!(rounded(5, 1, 10), 1);
    assert_eq!(rounded(4, 1, 10), 0);
    assert_eq!(rounded(15, 1, 10), 2);
    assert_eq!(rounded(u64::MAX, 1000, 1 << 60), 16_000);
}
