use super::*;

#[test]
fn a_whole_number_of_every_width_is_itself() {
    let every = [
        (Whole::from(u8::MAX), "255"),
        (Whole::from(u16::MAX), "65535"),
        (Whole::from(u32::MAX), "4294967295"),
        (Whole::from(u64::MAX), "18446744073709551615"),
        (Whole::from(i8::MIN), "-128"),
        (Whole::from(i16::MIN), "-32768"),
        (Whole::from(i32::MIN), "-2147483648"),
        (Whole::from(i64::MIN), "-9223372036854775808"),
        (Whole::from(7_usize), "7"),
    ];
    for (number, digits) in every {
        assert_eq!(number.to_string(), digits);
        assert_eq!(number.get().to_string(), digits);
    }
}

#[test]
fn english_counts_one_alone_in_the_singular() {
    let counts = [-2_i8, -1, 0, 1, 2, 11].map(Whole::from);
    let ones = [false, true, false, true, false, false];
    assert_eq!(counts.map(Whole::is_one), ones);
    assert_eq!(counts.map(Whole::is_many), ones.map(|one| !one));
}

#[test]
fn a_grouped_number_has_a_comma_between_each_three_digits() {
    let written = [0_i64, 999, 1_000, 65_536, 1_234_567, -100, -1_000].map(|number| {
        let number = Whole::from(number);
        number.grouped()
    });
    assert_eq!(
        written,
        ["0", "999", "1,000", "65,536", "1,234,567", "-100", "-1,000"]
    );
}

#[test]
fn a_decimal_is_digits_and_keeps_its_zeros() {
    for text in ["0", "-0.10", "1.10", "007", "12345678901234567890.5"] {
        let decimal = Decimal::written(text).unwrap();
        assert_eq!(
            (decimal.as_str(), decimal.to_string().as_str()),
            (text, text)
        );
    }
    for text in [
        "", "-", ".5", "1.", "1.2.3", "+1", "--1", "1e3", "1,5", " 1", "\u{661}",
    ] {
        assert_eq!(Decimal::written(text), None, "{text:?}");
    }
}

#[test]
fn an_instant_is_in_the_form_of_rfc_3339() {
    for text in [
        "2026-01-02T15:04:06Z",
        "2026-01-02T15:04:06.123456789Z",
        "2026-01-02T15:04:06+01:00",
        "2026-01-02T15:04:06.5-05:30",
    ] {
        let instant = Instant::written(text).unwrap();
        assert_eq!(
            (instant.as_str(), instant.to_string().as_str()),
            (text, text)
        );
    }
    for text in [
        "",
        "2026-01-02",
        "2026-01-02T15:04:06",
        "2026-01-02 15:04:06Z",
        "2026-01-02t15:04:06Z",
        "2026-1-02T15:04:06Z",
        "2026/01/02T15:04:06Z",
        "2026-01-02T15:04Z",
        "2026-01-02T15:04:06.Z",
        "2026-01-02T15:04:06.aZ",
        "2026-01-02T15:04:06ZZ",
        "2026-01-02T15:04:06+0100",
        "2026-01-02T15:04:06+a1:00",
        "2026-01-02T15:04:06\u{e9}Z",
    ] {
        assert_eq!(Instant::written(text), None, "{text:?}");
    }
}

#[test]
fn a_length_of_time_is_said_in_the_largest_unit_it_is_a_whole_number_of() {
    let said = [
        (Duration::ZERO, "0 seconds"),
        (Duration::from_secs(1), "a second"),
        (Duration::from_secs(2), "2 seconds"),
        (Duration::from_millis(1_500), "1.5 seconds"),
        (Duration::from_nanos(1), "0.000000001 seconds"),
        (Duration::from_secs(59), "59 seconds"),
        (Duration::from_secs(60), "a minute"),
        (Duration::from_secs(90), "90 seconds"),
        (Duration::from_secs(120), "2 minutes"),
        (Duration::from_secs(3_600), "an hour"),
        (Duration::from_mins(90), "90 minutes"),
        (Duration::from_secs(7_200), "2 hours"),
        (Duration::from_secs(86_399), "86399 seconds"),
        (Duration::from_hours(24), "a day"),
        (Duration::from_hours(72), "3 days"),
        (Duration::from_hours(168), "a week"),
        (Duration::from_hours(336), "2 weeks"),
        (Duration::from_hours(360), "15 days"),
        (Duration::new(3_600, 250_000_000), "3600.25 seconds"),
        (Duration::MAX, "18446744073709551615.999999999 seconds"),
    ];
    for (time, words) in said {
        assert_eq!(Lasting::of(time).to_string(), words, "{time:?}");
        assert_eq!(Lasting::of(time).get(), time);
    }
}

#[test]
fn a_length_of_time_tells_the_unit_a_language_says_it_in() {
    let whole = |seconds| Lasting::of(Duration::from_secs(seconds)).whole();
    assert_eq!(whole(0), None);
    assert_eq!(whole(1), Some((1, TimeUnit::Second)));
    assert_eq!(whole(180), Some((3, TimeUnit::Minute)));
    assert_eq!(whole(10_800), Some((3, TimeUnit::Hour)));
    assert_eq!(whole(172_800), Some((2, TimeUnit::Day)));
    assert_eq!(whole(1_814_400), Some((3, TimeUnit::Week)));
    assert_eq!(Lasting::of(Duration::from_millis(1_001)).whole(), None);
    assert_eq!(Lasting::of(Duration::from_millis(1_250)).seconds(), "1.25");
    let units: Vec<(&str, u64)> = TimeUnit::ALL
        .iter()
        .map(|unit| (unit.name(), unit.seconds()))
        .collect();
    assert_eq!(
        units,
        [
            ("week", 604_800),
            ("day", 86_400),
            ("hour", 3_600),
            ("minute", 60),
            ("second", 1)
        ]
    );
}

#[test]
fn a_size_is_said_in_bytes() {
    let said = [0, 1, 2, 1_024].map(|bytes| ByteSize::of(bytes).to_string());
    assert_eq!(said, ["0 bytes", "1 byte", "2 bytes", "1024 bytes"]);
    assert_eq!(ByteSize::of(9).get(), 9);
}

#[test]
fn a_list_is_said_as_english_lists_it() {
    let texts = ["a", "b", "c", "d"];
    let said = [0, 1, 2, 3, 4].map(|count| List::of(&texts[..count]).to_string());
    assert_eq!(said, ["", "a", "a and b", "a, b, and c", "a, b, c, and d"]);
    assert_eq!(List::of(&texts).texts().collect::<Vec<_>>(), texts);
}

#[test]
fn each_value_becomes_the_argument_of_its_kind() {
    let texts = ["a".to_owned()];
    let list = List::of(&texts);
    let decimal = Decimal::written("1.5").unwrap();
    let instant = Instant::written("2026-01-02T15:04:06Z").unwrap();
    let lasting = Lasting::of(Duration::from_secs(3));
    let every: [(Argument<'_>, Argument<'_>); 12] = [
        ("a".into(), Argument::Text("a".into())),
        (Phrase::of("a").into(), Argument::Phrase(Phrase("a".into()))),
        (
            Phrase::of("a".to_owned()).into(),
            Argument::Phrase(Phrase("a".into())),
        ),
        ("a".to_owned().into(), Argument::Text("a".into())),
        (Whole::from(1_u8).into(), Argument::Whole(Whole(1))),
        (decimal.clone().into(), Argument::Decimal(decimal)),
        (instant.clone().into(), Argument::Instant(instant)),
        (lasting.into(), Argument::Lasting(lasting)),
        (ByteSize::of(2).into(), Argument::Bytes(ByteSize(2))),
        (list.clone().into(), Argument::List(list)),
        (Name::of("n").into(), Argument::Name(Name("n"))),
        (Said::new("i").into(), Argument::Said(Said::new("i"))),
    ];
    for (made, held) in every {
        assert_eq!(made, held);
        assert_eq!(made.into_owned(), held, "holding its texts changes nothing");
    }
    assert_eq!(Argument::Withheld.into_owned(), Argument::Withheld);
    assert_eq!(
        (Name::of("n").as_str(), Name::of("n").to_string().as_str()),
        ("n", "n")
    );
}

#[test]
fn a_debug_shows_each_kind_and_no_text() {
    let texts = ["token=hunter2"];
    let decimal = Decimal::written("1.50").unwrap();
    let instant = Instant::written("2026-01-02T15:04:06Z").unwrap();
    let shown = [
        (Argument::from("token=hunter2"), "Text([withheld])"),
        (Phrase::of("token=hunter2").into(), "Phrase([withheld])"),
        (List::of(&texts).into(), "List([withheld])"),
        (Whole::from(3_u8).into(), "Whole(3)"),
        (decimal.into(), "Decimal(\"1.50\")"),
        (instant.into(), "Instant(\"2026-01-02T15:04:06Z\")"),
        (Lasting::of(Duration::from_secs(2)).into(), "Lasting(2s)"),
        (ByteSize::of(5).into(), "ByteSize(5)"),
        (Name::of("plain").into(), "Name(\"plain\")"),
        (
            Said::new("acme.a").public("text", "token=hunter2").into(),
            "Said { id: \"acme.a\", arguments: [text: Text([withheld])] }",
        ),
        (Argument::Withheld, "[withheld]"),
    ];
    for (argument, expected) in shown {
        assert_eq!(format!("{argument:?}"), expected);
    }
}

#[test]
fn a_phrase_is_its_words_as_they_are() {
    let phrase = Phrase::of("wait for an operator");
    assert_eq!(phrase.as_str(), "wait for an operator");
    assert_eq!(phrase.to_string(), "wait for an operator");
    assert_eq!(Phrase::of(String::new()).to_string(), "");
}
