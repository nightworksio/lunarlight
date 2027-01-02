use super::*;

const OLD: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const NEW: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn pin(text: &str) -> Pin {
    Pin::parse(text).unwrap()
}

/// The `count` pins whose digests are each one byte repeated.
fn many(count: u8) -> String {
    (1..=count).fold(String::new(), |listed, byte| {
        listed + &Pin::new([byte; 32]).to_string() + "\n"
    })
}

#[test]
fn a_list_is_read_in_its_order_past_comments_blank_lines_and_spaces() {
    let listed = format!("# in use\n\n  {NEW}\t\r\n\t# next\n{OLD}");
    assert_eq!(Pin::list(&listed).unwrap(), [pin(NEW), pin(OLD)]);
    assert_eq!(Pin::list(OLD).unwrap(), [pin(OLD)]);
}

#[test]
fn a_list_as_long_as_is_read_is_read() {
    assert_eq!(Pin::list(&many(16)).unwrap().len(), Pin::MOST_LISTED);
    let padded = format!(
        "{OLD}\n{}",
        "#".repeat(Pin::MOST_LIST_BYTES - OLD.len() - 1)
    );
    assert_eq!(padded.len(), Pin::MOST_LIST_BYTES);
    assert_eq!(Pin::list(&padded).unwrap(), [pin(OLD)]);
}

#[test]
fn each_fault_is_refused_at_its_line() {
    let refused = |text: &str| Pin::list(text).unwrap_err();
    let line = refused(&format!("{OLD}\n  {}\n", &NEW[1..]));
    assert_eq!(
        (line.reason(), line.line(), line.at()),
        (PinListFault::NotAPin, 2, 67)
    );
    let upper = refused(&NEW.to_uppercase());
    assert_eq!((upper.kind(), upper.at()), ("not_a_pin", 0));
    let twice = refused(&format!("{OLD}\r\n# again\r\n{OLD}\r\n"));
    assert_eq!(
        (twice.reason(), twice.line(), twice.at()),
        (PinListFault::Duplicate, 3, 75)
    );
    let too_many = refused(&many(17));
    assert_eq!(
        (too_many.reason(), too_many.line(), too_many.at()),
        (PinListFault::TooMany { limit: 16 }, 17, 16 * 65)
    );
    for empty in ["", "\n", "# none yet\n \t\n"] {
        let none = refused(empty);
        assert_eq!(
            (none.reason(), none.at()),
            (PinListFault::Empty, empty.len()),
            "{empty:?}"
        );
    }
    let long = refused(&format!(
        "{OLD}\n{}",
        "#".repeat(Pin::MOST_LIST_BYTES - OLD.len())
    ));
    assert_eq!(
        (long.reason(), long.at()),
        (
            PinListFault::TooLarge {
                limit: Pin::MOST_LIST_BYTES
            },
            Pin::MOST_LIST_BYTES
        )
    );
}

#[test]
fn a_refusal_holds_nothing_of_the_list() {
    let pasted = "-----BEGIN PRIVATE KEY-----";
    let refused = Pin::list(pasted).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "line 1: the line is not 64 lower-case hexadecimal digits"
    );
    assert!(!format!("{refused:?}").contains("PRIVATE"));
}

#[test]
fn each_fault_has_its_name_and_sentence() {
    let faults = [
        (
            PinListFault::TooLarge { limit: 9 },
            "too_large",
            "the list of pins is longer than 9 bytes",
        ),
        (
            PinListFault::NotAPin,
            "not_a_pin",
            "the line is not 64 lower-case hexadecimal digits",
        ),
        (
            PinListFault::Duplicate,
            "duplicate",
            "the pin is listed on an earlier line already",
        ),
        (
            PinListFault::TooMany { limit: 2 },
            "too_many",
            "the list holds more than 2 pins",
        ),
        (PinListFault::Empty, "empty", "the list holds no pin"),
    ];
    for (fault, name, said) in faults {
        assert_eq!(fault.name(), name);
        assert_eq!(Reason::name(fault), name);
        assert_eq!(fault.to_string(), said);
        assert_eq!(
            lunarlight_said::Says::said(&fault).id(),
            format!("egress.pins.{name}")
        );
    }
}
