use super::*;

/// Holds each word to what it is spelt as.
fn held(words: &[(&str, Option<Spelt>)]) {
    for &(word, expected) in words {
        assert_eq!(spelt(word), expected, "{word:?}");
    }
}

#[test]
fn a_boolean_is_true_or_false_in_small_letters() {
    held(&[
        ("true", Some(Spelt::Bool)),
        ("false", Some(Spelt::Bool)),
        ("True", None),
        ("FALSE", None),
        ("tru", None),
    ]);
}

#[test]
fn an_integer_has_no_leading_zero_and_an_underscore_only_between_digits() {
    held(&[
        ("0", Some(Spelt::Integer)),
        ("+0", Some(Spelt::Integer)),
        ("-0", Some(Spelt::Integer)),
        ("42", Some(Spelt::Integer)),
        ("-17", Some(Spelt::Integer)),
        ("5_349_221", Some(Spelt::Integer)),
        ("123456789012345678901234567890", Some(Spelt::Integer)),
        ("0xDEAD_beef", Some(Spelt::Integer)),
        ("0o755", Some(Spelt::Integer)),
        ("0b1101", Some(Spelt::Integer)),
        ("012", None),
        ("-012", None),
        ("00", None),
        ("1__0", None),
        ("_1", None),
        ("1_", None),
        ("0x", None),
        ("0x_1", None),
        ("-0x1", None),
        ("+0b1", None),
        ("0b2", None),
        ("0o8", None),
        ("0xG", None),
        ("0b12", None),
        ("12a", None),
        ("0X1F", None),
        ("++1", None),
        ("-", None),
        ("", None),
        ("eighty", None),
        ("١٢", None),
    ]);
}

#[test]
fn a_float_has_digits_on_both_sides_of_its_point() {
    held(&[
        ("3.1415", Some(Spelt::Float)),
        ("-0.01", Some(Spelt::Float)),
        ("0.0", Some(Spelt::Float)),
        ("5e+22", Some(Spelt::Float)),
        ("1E06", Some(Spelt::Float)),
        ("-2E-2", Some(Spelt::Float)),
        ("6.626e-34", Some(Spelt::Float)),
        ("224_617.445_991_228", Some(Spelt::Float)),
        ("0e0", Some(Spelt::Float)),
        ("inf", Some(Spelt::Float)),
        ("+inf", Some(Spelt::Float)),
        ("-inf", Some(Spelt::Float)),
        ("nan", Some(Spelt::Float)),
        ("-nan", Some(Spelt::Float)),
        ("Inf", None),
        ("infinity", None),
        ("NaN", None),
        ("+-inf", None),
        (".7", None),
        ("7.", None),
        ("3.e+20", None),
        ("1.2.3", None),
        ("1_.5", None),
        ("1._5", None),
        ("1.5__0", None),
        ("1e", None),
        ("1e+", None),
        ("1e5e5", None),
        ("1e++5", None),
        ("1e5.5", None),
        ("03.14", None),
        ("01e5", None),
    ]);
}

#[test]
fn a_date_is_of_the_calendar_and_a_time_of_the_day() {
    held(&[
        ("1979-05-27T07:32:00Z", Some(Spelt::OffsetDateTime)),
        ("1979-05-27T00:32:00-07:00", Some(Spelt::OffsetDateTime)),
        (
            "1979-05-27T00:32:00.999999-07:00",
            Some(Spelt::OffsetDateTime),
        ),
        ("1979-05-27 07:32:00Z", Some(Spelt::OffsetDateTime)),
        ("1979-05-27t07:32:00z", Some(Spelt::OffsetDateTime)),
        ("1979-05-27T07:32:00+23:59", Some(Spelt::OffsetDateTime)),
        ("1979-05-27T07:32Z", Some(Spelt::OffsetDateTime)),
        ("1990-12-31T23:59:60Z", Some(Spelt::OffsetDateTime)),
        ("1979-05-27T07:32:00", Some(Spelt::LocalDateTime)),
        ("1979-05-27T00:32:00.999999", Some(Spelt::LocalDateTime)),
        ("1979-05-27 07:32:00", Some(Spelt::LocalDateTime)),
        ("1979-05-27T07:32", Some(Spelt::LocalDateTime)),
        ("1979-05-27", Some(Spelt::LocalDate)),
        ("0000-01-01", Some(Spelt::LocalDate)),
        ("9999-12-31", Some(Spelt::LocalDate)),
        ("2024-02-29", Some(Spelt::LocalDate)),
        ("2000-02-29", Some(Spelt::LocalDate)),
        ("07:32:00", Some(Spelt::LocalTime)),
        ("00:32:00.999999", Some(Spelt::LocalTime)),
        ("07:32", Some(Spelt::LocalTime)),
        ("23:59:59", Some(Spelt::LocalTime)),
        ("00:00:00", Some(Spelt::LocalTime)),
        ("1979-02-29", None),
        ("1900-02-29", None),
        ("1979-04-31", None),
        ("1979-13-01", None),
        ("1979-00-10", None),
        ("1979-05-00", None),
        ("1979-05-32", None),
        ("1979-5-027", None),
        ("1979-05-7", None),
        ("79-05-27", None),
        ("1979-+5-27", None),
        ("1979/05/27", None),
        ("1979/05-27", None),
        ("1979-05/27", None),
        ("1979-05-27x", None),
        ("1979-05-27T", None),
        ("1979-05-27Tnoon", None),
        ("1979-05-27  07:32:00", None),
        ("1979-05-27_07:32:00", None),
        ("abcdefghij", None),
        ("24:00:00", None),
        ("24:00", None),
        ("07:60:00", None),
        ("07:32:61", None),
        ("7:32:00", None),
        ("07:3:00", None),
        ("07:32:000", None),
        ("07:32:00.", None),
        ("07:32.5", None),
        ("07:32:00.5x", None),
        ("07", None),
        ("07-32", None),
        ("07:32-00", None),
        ("07:3", None),
        ("07:32:0", None),
        ("1979-05-2", None),
        ("1979-05-27T07:32:00+8:000", None),
        ("1979-05-27T07:32:00x08:00", None),
        ("ab:cd", None),
        ("07:32:00:00", None),
        ("07:32:00Z", None),
        ("07:32:00+01:00", None),
        ("1979-05-27T07:32:00-0700", None),
        ("1979-05-27T07:32:00-07", None),
        ("1979-05-27T07:32:00+24:00", None),
        ("1979-05-27T07:32:00+08:60", None),
        ("1979-05-27T07:32:00 08:00", None),
        ("1979-05-27T07:32:00ZZ", None),
        ("1979-05-27TZ", None),
        ("0７:32:00", None),
    ]);
}

#[test]
fn every_kind_has_its_name() {
    let named = [
        (Spelt::Bool, "bool"),
        (Spelt::Integer, "integer"),
        (Spelt::Float, "float"),
        (Spelt::OffsetDateTime, "offset_date_time"),
        (Spelt::LocalDateTime, "local_date_time"),
        (Spelt::LocalDate, "local_date"),
        (Spelt::LocalTime, "local_time"),
    ];
    for (kind, name) in named {
        assert_eq!(kind.name(), name);
    }
}

#[test]
fn what_bare_reads_is_spelt_as_what_it_reads() {
    use crate::{Value, bare};

    for word in [
        "true", "false", "0", "-17", "0x1F", "1_000", "012", "1.5", "eighty",
    ] {
        let read = bare(word).map(|value| match value {
            Value::Bool(_) => Spelt::Bool,
            _ => Spelt::Integer,
        });
        // A float is spelt and not read; any other word is both or neither.
        assert_eq!(
            read,
            spelt(word).filter(|&kind| kind != Spelt::Float),
            "{word}"
        );
    }
}
