use super::*;

#[test]
fn a_date_and_a_time_are_rfc_3339_s() {
    assert!(is_date_time("2026-12-15T09:30:00.5+01:00"));
    assert!(is_date_time("2026-12-15t09:30:00z"));
    assert!(is_date_time("1998-12-31T23:59:60Z"));
    assert!(!is_date_time("1998-12-31T23:59:60+00:01"));
    assert!(!is_date_time("2026-12-15T09:30:00"));
    assert!(!is_date_time("2026-12-15 09:30:00Z"));
    assert!(!is_date_time("2026-12-15"));
    assert!(!is_date_time("2026-12-15T09:30:00Zx"));
    assert!(is_date("2000-02-29") && !is_date("2100-02-29"));
    assert!(is_date("2026-01-31") && !is_date("2026-04-31"));
    assert!(is_date("2026-12-01"));
    assert!(!is_date("2026-12-00") && !is_date("2026-13-01"));
    assert!(!is_date("2026-12-15x") && !is_date("2026/12/15"));
    assert!(!is_date("2026-1-15") && !is_date("२०२६-12-15"));
    assert!(is_time("00:29:60-23:30") && !is_time("00:29:60-23:29"));
    assert!(is_time("23:59:60Z") && !is_time("23:58:60Z"));
    assert!(!is_time("12:00:00.Z") && !is_time("12:00:00+0100"));
    assert!(is_time("12:00:00+23:59") && !is_time("12:00:00+23:60"));
    assert!(!is_time("12:00:00+24:00") && !is_time("12:00:00x"));
    assert!(!is_time("24:00:00Z") && !is_time("12:60:00Z") && !is_time("12:00:61Z"));
    assert!(is_time("12:00:00.123456789Z") && is_time("23:59:59Z"));
    assert!(!is_time("12-00:00Z") && !is_time("12:00-00Z"));
}
