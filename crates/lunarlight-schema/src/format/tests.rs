use super::*;

/// Whether `text` is of `format`, which is one of the formats asserted.
fn of(format: &str, text: &str) -> bool {
    holds(format, text, 2_000).expect("a format asserted")
}

#[test]
fn a_format_of_another_name_asserts_nothing() {
    assert_eq!(holds("color", "red", 2_000), None);
    assert_eq!(holds("", "", 2_000), None);
    for format in FORMATS {
        assert!(holds(format, "", 2_000).is_some(), "{format}");
    }
}

#[test]
fn a_date_and_a_time_are_rfc_3339_s() {
    assert!(of("date-time", "2026-12-15T09:30:00.5+01:00"));
    assert!(of("date-time", "1998-12-31T23:59:60Z"));
    assert!(!of("date-time", "1998-12-31T23:59:60+00:01"));
    assert!(!of("date-time", "2026-12-15T09:30:00"));
    assert!(of("date", "2000-02-29") && !of("date", "2100-02-29"));
    assert!(!of("date", "2026-12-15x"));
    assert!(of("time", "00:29:60-23:30") && !of("time", "00:29:60-23:29"));
    assert!(!of("time", "12:00:00.Z") && !of("time", "12:00:00+0100"));
    assert!(of("time", "12:00:00+23:59") && !of("time", "12:00:00+23:60"));
}

#[test]
fn a_duration_takes_its_units_in_order() {
    for taken in [
        "P1Y2M3D", "P1M3D", "PT1H2M3S", "PT2M3S", "P1W", "p1dt2h", "P0D",
    ] {
        assert!(of("duration", taken), "{taken}");
    }
    for refused in [
        "P1Y3D", "PT1H3S", "P1W1D", "P1WT1H", "P", "PT", "P1DT", "P1", "PT1D", "P1H", "PD", "PT1HM",
    ] {
        assert!(!of("duration", refused), "{refused}");
    }
}

#[test]
fn a_pointer_counts_its_levels_without_a_leading_zero() {
    assert!(of("json-pointer", "") && of("json-pointer", "/a~0b~1c"));
    assert!(!of("json-pointer", "a") && !of("json-pointer", "/~2"));
    for taken in ["0", "0#", "10/a", "1+2/a", "1-10#"] {
        assert!(of("relative-json-pointer", taken), "{taken}");
    }
    for refused in ["", "#", "00", "1+0", "1+", "1-01", "1x", "+1"] {
        assert!(!of("relative-json-pointer", refused), "{refused}");
    }
}

#[test]
fn a_regex_is_one_a_pattern_takes_within_its_instructions() {
    assert!(of("regex", "^[a-z]+$"));
    assert!(!of("regex", "(?<=a)b"));
    assert_eq!(holds("regex", "a{1000}", 10), Some(false));
}

#[test]
fn a_quoted_local_part_takes_past_ascii_with_smtputf8_alone() {
    assert!(of("idn-email", "\"\u{e9}\"@example.com"));
    assert!(!of("email", "\"\u{e9}\"@example.com"));
    assert!(!of("idn-email", "\"\u{7f}\"@example.com"));
    assert!(of("email", "\"a b\"@example.com"));
}

#[test]
fn no_local_part_holds_a_character_that_hides_or_reorders_text() {
    for hidden in [
        "gpj\u{202e}exe",
        "a\u{200b}b",
        "\"a\u{feff}\"",
        "a\u{a0}b",
        "\"a\u{85}\"",
    ] {
        assert!(
            !of("idn-email", &format!("{hidden}@example.com")),
            "{hidden}"
        );
    }
    assert!(of("idn-email", "jos\u{e9}.\u{540d}@example.com"));
}

#[test]
fn a_text_is_asked_for_its_format_without_a_schema() {
    assert!(is_date_time("2026-12-15T09:30:00Z"));
    assert!(!is_date_time("2026-12-15"));
    assert!(is_uri("https://example.com/a#b"));
    assert!(!is_uri("/a"));
    assert!(is_uri_reference("/a") && is_uri_reference("https://example.com"));
    assert!(!is_uri_reference("a b"));
}
