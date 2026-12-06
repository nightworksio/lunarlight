use super::*;

fn read(text: &str) -> Result<String, NotANumber> {
    text.parse().map(|number: Number| number.to_string())
}

#[test]
fn a_number_is_written_as_mf2_writes_it() {
    for (text, number) in [
        ("0", "0"),
        ("-0", "-0"),
        ("10", "10"),
        ("-1.50", "-1.50"),
        ("0.42e+1", "4.2"),
        ("1E-2", "0.01"),
        ("12e1", "120"),
        ("0e9", "0"),
    ] {
        assert_eq!(read(text).as_deref(), Ok(number), "{text}");
    }
    for text in [
        "", "-", "01", ".1", "1.", "+1", "--1", "1e", "1e+", "1.e3", "1e1.0", "0x1", "1 ", "a",
        "1.2.3", "1e1e1", "1e--1",
    ] {
        assert_eq!(read(text), Err(NotANumber), "{text}");
    }
}

#[test]
fn a_number_has_so_many_digits() {
    assert_eq!(read("1e399").unwrap().len(), 400);
    assert_eq!(read("1e-400").unwrap().len(), 402);
    assert_eq!(read("1e400"), Err(NotANumber));
    assert_eq!(NotANumber.kind(), "not_a_number");
    assert_eq!(read("1e-401"), Err(NotANumber));
    assert_eq!(read("1e99999999999"), Err(NotANumber));
}

#[test]
fn a_number_is_made_of_a_float_or_an_integer() {
    assert_eq!(Number::from(-12).to_string(), "-12");
    assert_eq!(Number::try_from(0.1).unwrap().to_string(), "0.1");
    assert_eq!(Number::try_from(f64::MAX).unwrap().to_string().len(), 309);
    assert!(Number::try_from(f64::MIN_POSITIVE).is_ok());
    for number in [f64::NAN, f64::INFINITY] {
        assert_eq!(Number::try_from(number), Err(NotANumber));
    }
    assert_eq!(
        NotANumber.to_string(),
        "not a number, or one with too many digits"
    );
}
