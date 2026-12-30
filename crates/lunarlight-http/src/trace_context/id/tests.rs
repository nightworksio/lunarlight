use lunarlight_testkit::FakeRandom;

use super::*;

#[test]
fn an_id_is_read_from_its_digits_in_lower_case_and_written_back() {
    let trace = TraceId::from_hex("4bf92f3577b34da6a3ce929d0e0e4736").unwrap();
    assert_eq!(trace.to_string(), "4bf92f3577b34da6a3ce929d0e0e4736");
    assert_eq!(
        format!("{trace:?}"),
        "TraceId(4bf92f3577b34da6a3ce929d0e0e4736)"
    );
    assert_eq!(TraceId::from_bytes(trace.to_bytes()), Some(trace));
    let span = SpanId::from_hex("00f067aa0ba902b7").unwrap();
    assert_eq!(span.to_string(), "00f067aa0ba902b7");
    assert_eq!(format!("{span:?}"), "SpanId(00f067aa0ba902b7)");
    assert_eq!(SpanId::from_bytes(span.to_bytes()), Some(span));
}

#[test]
fn an_id_of_other_digits_of_another_length_or_all_zero_is_none() {
    assert_eq!(TraceId::from_hex("4BF92F3577B34DA6A3CE929D0E0E4736"), None);
    assert_eq!(TraceId::from_hex("4bf92f3577b34da6a3ce929d0e0e473"), None);
    assert_eq!(TraceId::from_hex("4bf92f3577b34da6a3ce929d0e0e47366"), None);
    assert_eq!(TraceId::from_hex("4bf92f3577b34da6a3ce929d0e0e47zz"), None);
    // A whole byte short and a whole byte long, which are whole pairs.
    assert_eq!(TraceId::from_hex("4bf92f3577b34da6a3ce929d0e0e47"), None);
    assert_eq!(
        TraceId::from_hex("4bf92f3577b34da6a3ce929d0e0e473600"),
        None
    );
    assert_eq!(SpanId::from_hex("00f067aa0ba902"), None);
    assert_eq!(SpanId::from_hex("00f067aa0ba902b700"), None);
    assert_eq!(SpanId::from_hex("00F067AA0BA902B7"), None);
    assert_eq!(TraceId::from_hex(""), None);
    assert_eq!(TraceId::from_hex(&"0".repeat(32)), None);
    assert_eq!(SpanId::from_hex(&"0".repeat(16)), None);
    assert_eq!(SpanId::from_hex("00f067aa0ba902b"), None);
    assert_eq!(TraceId::from_bytes([0; 16]), None);
    assert_eq!(SpanId::from_bytes([0; 8]), None);
}

#[test]
fn an_id_is_drawn_from_the_host_and_one_of_zeros_is_one_that_is_not() {
    let random = FakeRandom::of([[7; 16].as_slice(), &[0; 8], &[0; 16]].concat());
    assert_eq!(TraceId::drawn(&random).unwrap().to_bytes(), [7; 16]);
    assert_eq!(
        SpanId::drawn(&random).unwrap().to_bytes(),
        [0, 0, 0, 0, 0, 0, 0, 1]
    );
    let mut last = [0; 16];
    last[15] = 1;
    assert_eq!(TraceId::drawn(&random).unwrap().to_bytes(), last);
    assert!(SpanId::drawn(&random).is_err());
}
