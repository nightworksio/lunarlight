use super::*;

#[test]
fn a_number_is_written_as_g15_writes_it() {
    for (value, written) in [
        (0.0, "0"),
        (-0.0, "-0"),
        (1.0, "1"),
        (12.0, "12"),
        (1.5, "1.5"),
        (-2.5, "-2.5"),
        (3.10, "3.1"),
        (0.1, "0.1"),
        (0.1 + 0.2, "0.3"),
        (0.000_123, "0.000123"),
        (0.0001, "0.0001"),
        (0.000_01, "1E-05"),
        (1.5e-7, "1.5E-07"),
        (1e14, "100000000000000"),
        (123_456_789_012_345.0, "123456789012345"),
        (1e15, "1E+15"),
        (1_234_567_890_123_456.0, "1.23456789012346E+15"),
        (1e100, "1E+100"),
        (f64::MAX, "1.79769313486232E+308"),
        (5e-324, "4.94065645841247E-324"),
        (f64::NAN, "NaN"),
        (f64::INFINITY, "Infinity"),
        (f64::NEG_INFINITY, "-Infinity"),
    ] {
        assert_eq!(number(value), written, "{value:e}");
    }
}

#[test]
fn an_integer_is_written_as_the_double_the_runner_reads_it_as() {
    for (value, written) in [
        (0, "0"),
        (42, "42"),
        (-7, "-7"),
        (999_999_999_999_999, "999999999999999"),
        (1_000_000_000_000_000, "1E+15"),
        (i64::MAX, "9.22337203685478E+18"),
        (i64::MIN, "-9.22337203685478E+18"),
    ] {
        assert_eq!(integer(value), written, "{value}");
    }
}

#[test]
fn values_give_each_entry_by_its_name_and_the_expression_they_are() {
    let values = Values::of(
        3,
        vec![
            Entry::of("A".to_owned(), "1".to_owned(), 3),
            Entry::of("B".to_owned(), String::new(), 4),
        ],
        None,
    );
    assert_eq!(values.line(), 3);
    assert_eq!(values.get("A"), Some("1"));
    assert_eq!(values.get("B"), Some(""));
    assert_eq!(values.get("C"), None);
    assert_eq!(values.expression(), None);
    let names: Vec<_> = values
        .entries()
        .iter()
        .map(|entry| (entry.name(), entry.value(), entry.line()))
        .collect();
    assert_eq!(names, [("A", "1", 3), ("B", "", 4)]);

    let expression = Values::of(5, Vec::new(), Some("${{ matrix.env }}".to_owned()));
    assert_eq!(expression.expression(), Some("${{ matrix.env }}"));
    assert_eq!(expression.entries(), []);
    assert_eq!(expression.get("A"), None);
}
