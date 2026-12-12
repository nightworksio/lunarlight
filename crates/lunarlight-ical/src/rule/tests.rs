use jiff::civil::{Weekday, date};

use super::{ByDay, Frequency, Rule};
use crate::When;

#[test]
fn a_rule_is_read_into_its_parts() {
    let rule = Rule::parse(
        "freq=yearly;interval=2;count=3;bysecond=0,30;byminute=15;byhour=9;byday=-1fr,mo;\
         bymonthday=-1;byyearday=200;bymonth=1;bysetpos=1;wkst=su",
    )
    .unwrap();
    assert_eq!(rule.frequency(), Frequency::Yearly);
    assert_eq!(rule.interval(), 2);
    assert_eq!(rule.count(), Some(3));
    assert_eq!(rule.until(), None);
    assert_eq!(rule.seconds(), [0, 30]);
    assert_eq!(rule.minutes(), [15]);
    assert_eq!(rule.hours(), [9]);
    assert_eq!(
        rule.days(),
        [
            ByDay::every(Weekday::Monday),
            ByDay::nth(-1, Weekday::Friday).unwrap()
        ]
    );
    assert_eq!(rule.month_days(), [-1]);
    assert_eq!(rule.year_days(), [200]);
    assert_eq!(rule.weeks(), [] as [i8; 0]);
    assert_eq!(
        Rule::parse("FREQ=YEARLY;BYWEEKNO=-1,20").unwrap().weeks(),
        [-1, 20]
    );
    assert_eq!(rule.months(), [1]);
    assert_eq!(rule.positions(), [1]);
    assert_eq!(rule.week_start(), Weekday::Sunday);
    assert_eq!(
        rule.to_string(),
        "FREQ=YEARLY;INTERVAL=2;COUNT=3;BYSECOND=0,30;BYMINUTE=15;BYHOUR=9;BYDAY=MO,-1FR;\
         BYMONTHDAY=-1;BYYEARDAY=200;BYMONTH=1;BYSETPOS=1;WKST=SU"
    );
}

#[test]
fn an_until_keeps_its_form() {
    for (text, until) in [
        ("FREQ=DAILY;UNTIL=20261224", When::Date(date(2026, 12, 24))),
        (
            "FREQ=DAILY;UNTIL=20261224T090000",
            When::Floating(date(2026, 12, 24).at(9, 0, 0, 0)),
        ),
        (
            "FREQ=DAILY;UNTIL=20261224T090000Z",
            When::Utc("2026-12-24T09:00:00Z".parse().unwrap()),
        ),
    ] {
        let rule = Rule::parse(text).unwrap();
        assert_eq!(rule.until(), Some(&until));
        assert_eq!(rule.to_string(), text);
    }
}

#[test]
fn a_weekday_with_an_ordinal_is_one_of_53_either_way() {
    assert_eq!(ByDay::nth(0, Weekday::Monday), None);
    assert_eq!(ByDay::nth(54, Weekday::Monday), None);
    assert_eq!(ByDay::nth(-54, Weekday::Monday), None);
    let most = ByDay::nth(53, Weekday::Monday).unwrap();
    assert_eq!(most.to_string(), "53MO");
    let last = ByDay::nth(-53, Weekday::Sunday).unwrap();
    assert_eq!(
        (last.ordinal(), last.weekday()),
        (Some(-53), Weekday::Sunday)
    );
    assert_eq!(last.to_string(), "-53SU");
    assert_eq!(ByDay::every(Weekday::Tuesday).ordinal(), None);
    assert!(ByDay::every(Weekday::Monday) < ByDay::nth(1, Weekday::Monday).unwrap());
    assert!(ByDay::nth(5, Weekday::Monday).unwrap() < ByDay::every(Weekday::Tuesday));
}

#[test]
fn each_frequency_has_its_word_and_only_three_are_within_a_day() {
    let words: Vec<&str> = Frequency::ALL.iter().map(|each| each.word()).collect();
    assert_eq!(
        words,
        [
            "SECONDLY", "MINUTELY", "HOURLY", "DAILY", "WEEKLY", "MONTHLY", "YEARLY"
        ]
    );
    let within: Vec<bool> = Frequency::ALL
        .iter()
        .map(|each| each.within_a_day())
        .collect();
    assert_eq!(within, [true, true, true, false, false, false, false]);
}

#[test]
fn a_rule_that_is_not_one_is_refused() {
    for text in [
        "",
        "FREQ",
        "INTERVAL=2",
        "FREQ=DAILY;FREQ=DAILY",
        "FREQ=DAILY;X-NAME=1",
        "FREQ=DAILY;COUNT=1;UNTIL=20261224",
        "FREQ=DAILY;INTERVAL=0",
        "FREQ=DAILY;COUNT=0",
        "FREQ=DAILY;UNTIL=x",
        "FREQ=DAILY;BYSECOND=61",
        "FREQ=DAILY;BYMINUTE=60",
        "FREQ=DAILY;BYHOUR=24",
        "FREQ=DAILY;BYDAY=XX",
        "FREQ=DAILY;BYDAY=M",
        "FREQ=MONTHLY;BYDAY=0MO",
        "FREQ=MONTHLY;BYDAY=+MO",
        "FREQ=MONTHLY;BYMONTHDAY=-",
        "FREQ=MONTHLY;BYMONTHDAY=32",
        "FREQ=YEARLY;BYYEARDAY=367",
        "FREQ=YEARLY;BYWEEKNO=54",
        "FREQ=YEARLY;BYMONTH=0",
        "FREQ=YEARLY;BYSETPOS=1",
        "FREQ=YEARLY;BYDAY=MO;BYSETPOS=367",
        "FREQ=WEEKLY;WKST=XX",
        "FREQ=MONTHLY;BYWEEKNO=1",
        "FREQ=DAILY;BYYEARDAY=1",
        "FREQ=WEEKLY;BYYEARDAY=1",
        "FREQ=MONTHLY;BYYEARDAY=1",
        "FREQ=WEEKLY;BYMONTHDAY=1",
        "FREQ=DAILY;BYDAY=1MO",
        "FREQ=YEARLY;BYWEEKNO=1;BYDAY=1MO",
    ] {
        let error = Rule::parse(text).unwrap_err();
        assert_eq!(error.kind(), "value", "{text}");
        assert_eq!(error.line(), None);
    }
}

#[test]
fn what_rfc_5545_allows_together_is_read() {
    for text in [
        "FREQ=SECONDLY;BYYEARDAY=1;BYMONTHDAY=1;BYDAY=MO",
        "FREQ=HOURLY;BYYEARDAY=-1",
        "FREQ=YEARLY;BYDAY=20MO",
        "FREQ=MONTHLY;BYDAY=-1FR;BYMONTHDAY=13",
        "FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO",
        "FREQ=DAILY;BYSECOND=60;BYSETPOS=1",
        "FREQ=WEEKLY;BYMONTH=2;BYSETPOS=-1",
        "FREQ=DAILY;BYMINUTE=1;BYSETPOS=1",
        "FREQ=DAILY;BYHOUR=1;BYSETPOS=1",
        "FREQ=MONTHLY;BYMONTHDAY=1;BYSETPOS=1",
        "FREQ=YEARLY;BYYEARDAY=1;BYSETPOS=1",
        "FREQ=YEARLY;BYWEEKNO=1;BYSETPOS=1",
    ] {
        assert!(Rule::parse(text).is_ok(), "{text}");
    }
}
