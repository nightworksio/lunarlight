use jiff::civil::{date, datetime};

use super::*;

/// The time `value` writes, with `params`.
fn when(params: &[(&str, &str)], value: &str) -> Option<When> {
    let property = params.iter().fold(
        Property::raw("DTSTART", value),
        |property, (name, value)| property.with_param(name, [*value]),
    );
    When::read(&property)
}

#[test]
fn each_of_the_four_forms_is_read() {
    assert_eq!(
        when(&[("VALUE", "DATE")], "20261224"),
        Some(When::Date(date(2026, 12, 24)))
    );
    assert_eq!(
        when(&[], "20261224T090000"),
        Some(When::Floating(datetime(2026, 12, 24, 9, 0, 0, 0)))
    );
    assert_eq!(
        when(&[], "20261224T080000Z"),
        Some(When::Utc("2026-12-24T08:00:00Z".parse().unwrap()))
    );
    assert_eq!(
        when(&[("TZID", "Europe/Amsterdam")], "20261224T090000"),
        Some(When::Zoned {
            wall: datetime(2026, 12, 24, 9, 0, 0, 0),
            zone: "Europe/Amsterdam".to_owned()
        })
    );
}

#[test]
fn what_writers_do_beside_rfc_5545_is_read_as_they_mean() {
    assert_eq!(when(&[], "20261224"), Some(When::Date(date(2026, 12, 24))));
    assert_eq!(
        when(&[("TZID", "Europe/Amsterdam")], "20261224T080000Z"),
        Some(When::Utc("2026-12-24T08:00:00Z".parse().unwrap()))
    );
    assert_eq!(
        when(&[("value", "date-time")], "20261224t090000z"),
        Some(When::Utc("2026-12-24T09:00:00Z".parse().unwrap()))
    );
    assert_eq!(
        when(&[("TZID", "X")], "20261224"),
        Some(When::Date(date(2026, 12, 24)))
    );
}

#[test]
fn a_value_that_is_none_of_the_forms_is_refused() {
    for (params, value) in [
        (&[("VALUE", "DATE")][..], "20261224T090000"),
        (&[("VALUE", "PERIOD")][..], "20261224T090000Z/PT1H"),
        (&[][..], "20260230"),
        (&[][..], "20261224T240000"),
        (&[][..], "20261224T235960"),
        (&[][..], "2026-12-24"),
        (&[][..], "20261224 090000"),
        (&[][..], "+0261224T090000"),
        (&[][..], "20261224T0900"),
        (&[][..], ""),
        (&[("TZID", "")][..], "20261224T090000"),
    ] {
        assert_eq!(when(params, value), None, "{value:?}");
    }
}

#[test]
fn a_zone_name_is_read_up_to_its_most_bytes() {
    // Four bytes a character, so the bound is counted in bytes.
    let most = "\u{1F30D}".repeat(MOST_ZONE_NAME_BYTES / 4);
    assert_eq!(most.len(), MOST_ZONE_NAME_BYTES);
    assert_eq!(
        when(&[("TZID", most.as_str())], "20261224T090000"),
        Some(When::Zoned {
            wall: datetime(2026, 12, 24, 9, 0, 0, 0),
            zone: most.clone()
        })
    );
    let past = format!("{most}x");
    assert_eq!(when(&[("TZID", past.as_str())], "20261224T090000"), None);
    // A time in UTC passes its `TZID` over, however long.
    assert_eq!(
        when(&[("TZID", past.as_str())], "20261224T080000Z"),
        Some(When::Utc("2026-12-24T08:00:00Z".parse().unwrap()))
    );
    assert_eq!(MOST_ZONE_NAME_BYTES, 256);
}

#[test]
fn each_form_is_written_as_rfc_5545_writes_it() {
    let written = |when: When| {
        let property = when.property("DTSTART").unwrap();
        let params: Vec<String> = property
            .params()
            .iter()
            .map(|param| format!("{}={}", param.name(), param.value()))
            .collect();
        (params, property.value().to_owned())
    };
    assert_eq!(
        written(When::Date(date(2026, 12, 24))),
        (vec!["VALUE=DATE".to_owned()], "20261224".to_owned())
    );
    assert_eq!(
        written(When::Floating(datetime(2026, 1, 2, 3, 4, 5, 999))),
        (vec![], "20260102T030405".to_owned())
    );
    assert_eq!(
        written(When::Utc("2026-12-24T08:00:00.9Z".parse().unwrap())),
        (vec![], "20261224T080000Z".to_owned())
    );
    assert_eq!(
        written(When::Utc("1969-12-31T23:59:59.5Z".parse().unwrap())),
        (vec![], "19691231T235959Z".to_owned())
    );
    assert_eq!(
        written(When::Zoned {
            wall: datetime(2026, 12, 24, 9, 0, 0, 0),
            zone: "Europe/Amsterdam".to_owned()
        }),
        (
            vec!["TZID=Europe/Amsterdam".to_owned()],
            "20261224T090000".to_owned()
        )
    );
}

#[test]
fn a_time_outside_four_digits_of_years_is_not_written() {
    assert!(When::Date(date(-1, 1, 1)).property("DTSTART").is_none());
    assert!(When::Date(date(0, 1, 1)).property("DTSTART").is_some());
    assert!(When::Utc(Timestamp::MAX).property("DTSTART").is_some());
    assert!(When::Utc(Timestamp::MIN).property("DTSTART").is_none());
    assert_eq!(
        written_utc(Timestamp::MAX).as_deref(),
        Some("99991230T220000Z")
    );
}

#[test]
fn a_length_is_read_in_each_form_rfc_5545_writes() {
    let read = |text: &str| Duration::parse(text).map(|duration| duration.to_string());
    for (text, written) in [
        ("P1W", "P1W"),
        ("P7D", "P1W"),
        ("P15DT5H0M20S", "P15DT5H20S"),
        ("PT90M", "PT1H30M"),
        ("PT36H", "PT36H"),
        ("-PT15M", "-PT15M"),
        ("+P1D", "P1D"),
        ("p1dt1h", "P1DT1H"),
        ("PT0S", "PT0S"),
        ("P0D", "PT0S"),
        ("-P0W", "PT0S"),
        ("PT1H5S", "PT1H5S"),
        ("PT5S", "PT5S"),
    ] {
        assert_eq!(read(text).as_deref(), Some(written), "{text}");
    }
    for text in [
        "",
        "P",
        "PT",
        "P1DT",
        "1D",
        "P1W2D",
        "PT1D",
        "PT1M1H",
        "PT1H1H",
        "P-1D",
        "P1.5D",
        "P4294967296D",
        "PT4294967296S",
        "P613566757W",
        "PT1193047H",
        "--P1D",
        "P1DX",
        "PTH",
        "PT1W",
        "P1Y",
        "P1D1D",
        "P1DT1.5H",
        "PT1H2X",
        "PT4294967295S1S",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn a_length_has_its_parts() {
    let duration = Duration::parse("-P2DT3S").unwrap();
    assert!(duration.negative());
    assert_eq!((duration.days(), duration.seconds()), (2, 3));
    assert!(!Duration::new(true, 0, 0).negative());
    assert_eq!(Duration::default().to_string(), "PT0S");
    assert_eq!(Duration::new(false, 0, 86_400).to_string(), "PT24H");
}
