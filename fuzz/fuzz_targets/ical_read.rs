//! `lunarlight_ical` reads any bytes without stopping the process, and what
//! it reads it writes back as itself.
//!
//! The first byte of the input chooses limits that are the defaults or
//! small; the rest are the bytes.
//!
//! Every calendar read writes without a refusal, folded at 75 octets with
//! no line that a value starts, and reads back as the same calendar. Every
//! event read writes and reads back as the same event. A refusal is on a
//! line the bytes have, or on none, and passes a limit only where the bytes
//! do.
//!
//! Every calendar's events are expanded within a year, with a lookup that
//! knows a zone by every name of even length: the expansion answers at
//! most its bound of occurrences, each in the window, in the order they
//! start, and passes over an event that cannot be read, saying why and on
//! which line. Every rule an event has writes in its
//! one spelling and reads back as the same rule, and the bytes read as a
//! rule are refused or read back as themselves.
//!
//! In the same year, the alarms fire at most their bound of times, each in
//! the window, in order, and the busy times are each in the window, take
//! time, and of one type neither overlap nor touch. Every free/busy answer
//! read writes and reads back as the same answer.

#![no_main]

use jiff::Timestamp;
use jiff::tz::TimeZone;
use libfuzzer_sys::fuzz_target;
use lunarlight_ical::{
    Calendar, Error, Event, FreeBusy, Kind, Limits, MOST_FIRINGS, MOST_LINE_OCTETS,
    MOST_OCCURRENCES, Rule, Window,
};

fuzz_target!(|data: &[u8]| {
    let Some((&choices, bytes)) = data.split_first() else {
        return;
    };
    let limits = if choices & 1 != 0 {
        Limits::new()
            .bytes(512)
            .line_bytes(64)
            .components(6)
            .properties(16)
            .params(8)
            .depth(3)
    } else {
        Limits::new()
    };
    if let Ok(text) = std::str::from_utf8(bytes)
        && let Ok(rule) = Rule::parse(text)
    {
        assert_eq!(
            Rule::parse(&rule.to_string()),
            Ok(rule),
            "a rule reads back as itself"
        );
    }
    match Calendar::read_all(bytes, limits) {
        Ok(calendars) => {
            for calendar in &calendars {
                read(calendar);
            }
        }
        Err(error) => refused(bytes, &limits, &error),
    }
});

/// Every promise a calendar read keeps.
fn read(calendar: &Calendar) {
    let written = calendar.write().expect("a calendar read writes");
    for line in written.split("\r\n") {
        assert!(
            line.len() <= MOST_LINE_OCTETS,
            "a line is folded at 75 octets"
        );
        assert!(!line.contains(['\r', '\n']), "a value never ends its line");
    }
    let again = Calendar::read(written.as_bytes(), Limits::new()).expect("it reads back");
    assert_eq!(
        again.write().as_deref(),
        Ok(written.as_str()),
        "it reads back as itself"
    );
    if let Ok(answers) = calendar.free_busy() {
        for answer in &answers {
            let component = answer.to_component().expect("an answer read writes");
            let back = FreeBusy::read(&component).expect("an answer written reads back");
            assert_eq!(back.periods(), answer.periods(), "its stretches read back");
            assert_eq!(
                back.to_component()
                    .map(|component| written_alone(&component)),
                Ok(written_alone(&component)),
                "an answer reads back as itself"
            );
        }
    }
    let held = calendar.events();
    told(held.unread());
    let events = held.events();
    expanded(calendar);
    for event in events {
        for rule in event.rules() {
            assert_eq!(
                Rule::parse(&rule.to_string()).as_ref(),
                Ok(rule),
                "a rule reads back"
            );
        }
        let component = event.to_component().expect("an event read writes");
        let back = Event::read(&component).expect("an event written reads back");
        assert_eq!(
            back.to_component()
                .map(|component| written_alone(&component)),
            Ok(written_alone(&component)),
            "an event reads back as itself"
        );
    }
}

/// Every promise an expansion, its alarms and its busy times keep.
fn expanded(calendar: &Calendar) {
    let from: Timestamp = "2026-01-01T00:00:00Z".parse().expect("an instant");
    let until: Timestamp = "2027-01-01T00:00:00Z".parse().expect("an instant");
    let window = Window::new(from, until);
    let lookup = |name: &str| (name.len() % 2 == 0).then_some(TimeZone::UTC);
    {
        let alarms = calendar.alarms(&window, lookup);
        told(alarms.unread());
        let fired = alarms.fired();
        assert!(fired.len() <= MOST_FIRINGS, "the alarms are bounded");
        assert!(
            fired.windows(2).all(|pair| pair[0].at() <= pair[1].at()),
            "alarms come in the order they fire"
        );
        for firing in fired {
            assert!(
                from <= firing.at() && firing.at() < until,
                "an alarm fires in the window"
            );
            assert!(
                firing.event().alarms().get(firing.index()) == Some(firing.alarm()),
                "a firing is of one of its event's alarms"
            );
        }
    }
    {
        let busy = calendar.busy(&window, lookup);
        told(busy.unread());
        assert_eq!(
            busy.periods().is_ok(),
            busy.unread().is_empty() && !busy.cut_short(),
            "a taken time is never called free in silence"
        );
        let periods = busy.at_least();
        for period in periods {
            assert!(
                from <= period.from() && period.until() <= until,
                "busy in the window"
            );
            assert!(period.from() < period.until(), "a busy time takes time");
        }
        for (at, period) in periods.iter().enumerate() {
            assert!(
                periods[at + 1..]
                    .iter()
                    .all(|later| later.from() >= period.from()
                        && (later.kind() != period.kind() || later.from() > period.until())),
                "busy times come in order, of one type apart"
            );
        }
    }
    let expansion = calendar.occurrences(&window, lookup);
    told(expansion.unread());
    let found = expansion.occurrences();
    assert!(found.len() <= MOST_OCCURRENCES, "an expansion is bounded");
    assert!(
        found
            .windows(2)
            .all(|pair| pair[0].starts() <= pair[1].starts()),
        "occurrences come in the order they start"
    );
    for occurrence in found {
        assert!(
            occurrence.starts() < until,
            "an occurrence starts before the end"
        );
        assert!(
            occurrence.ends() >= occurrence.starts(),
            "it takes no less than nothing"
        );
        assert!(
            occurrence.ends() > from || occurrence.starts() >= from,
            "an occurrence is in the window"
        );
    }
}

/// Every promise made of why an event is passed over.
fn told(unread: &[Error]) {
    for error in unread {
        assert!(
            matches!(
                error.reason(),
                Kind::Value | Kind::Zone | Kind::EndAndDuration
            ),
            "an event is passed over for a time or a zone"
        );
        assert!(error.line().is_some(), "and its line is told");
    }
}

/// `component` written in a calendar of its own.
fn written_alone(component: &lunarlight_ical::Component) -> String {
    Calendar::new("p")
        .with_component(component.clone())
        .write()
        .expect("a component read writes")
}

/// Every promise a refusal keeps.
fn refused(bytes: &[u8], limits: &Limits, error: &Error) {
    let lines = bytes
        .iter()
        .enumerate()
        .filter(|(at, byte)| {
            **byte == b'\n' || (**byte == b'\r' && bytes.get(at + 1) != Some(&b'\n'))
        })
        .count()
        + 1;
    if let Some(line) = error.line() {
        assert!(
            (1..=lines).contains(&line),
            "the refusal is on a line the bytes have"
        );
    }
    match error.reason() {
        Kind::TooLarge { most } => assert!(bytes.len() > most && most == limits.most_bytes()),
        Kind::LineTooLong { most } => assert_eq!(most, limits.most_line_bytes()),
        Kind::TooManyComponents { most } => assert_eq!(most, limits.most_components()),
        Kind::TooManyProperties { most } => assert_eq!(most, limits.most_properties()),
        Kind::TooManyParams { most } => assert_eq!(most, limits.most_params()),
        Kind::TooDeep { most } => assert_eq!(most, limits.most_depth()),
        Kind::Empty => assert!(error.line().is_none()),
        _ => assert!(
            error.line().is_some(),
            "a refusal of what a line says names it"
        ),
    }
}
