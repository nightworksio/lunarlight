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

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_ical::{Calendar, Error, Event, Kind, Limits, MOST_LINE_OCTETS};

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
        assert!(line.len() <= MOST_LINE_OCTETS, "a line is folded at 75 octets");
        assert!(!line.contains(['\r', '\n']), "a value never ends its line");
    }
    let again = Calendar::read(written.as_bytes(), Limits::new()).expect("it reads back");
    assert_eq!(again.write().as_deref(), Ok(written.as_str()), "it reads back as itself");
    let Ok(events) = calendar.events() else {
        return;
    };
    for event in &events {
        let component = event.to_component().expect("an event read writes");
        let back = Event::read(&component).expect("an event written reads back");
        assert_eq!(
            back.to_component().map(|component| written_alone(&component)),
            Ok(written_alone(&component)),
            "an event reads back as itself"
        );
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
        assert!((1..=lines).contains(&line), "the refusal is on a line the bytes have");
    }
    match error.reason() {
        Kind::TooLarge { most } => assert!(bytes.len() > most && most == limits.most_bytes()),
        Kind::LineTooLong { most } => assert_eq!(most, limits.most_line_bytes()),
        Kind::TooManyComponents { most } => assert_eq!(most, limits.most_components()),
        Kind::TooManyProperties { most } => assert_eq!(most, limits.most_properties()),
        Kind::TooManyParams { most } => assert_eq!(most, limits.most_params()),
        Kind::TooDeep { most } => assert_eq!(most, limits.most_depth()),
        Kind::Empty => assert!(error.line().is_none()),
        _ => assert!(error.line().is_some(), "a refusal of what a line says names it"),
    }
}
