use super::*;

/// The calendars `text` holds, read within the default limits.
fn read(text: &str) -> Result<Vec<Component>, Error> {
    components(text.as_bytes(), Limits::new())
}

/// The kind and the line of the refusal of `text` within `limits`.
fn refused(text: &str, limits: Limits) -> (&'static str, Option<usize>) {
    let error = components(text.as_bytes(), limits).unwrap_err();
    (error.kind(), error.line())
}

#[test]
fn a_calendar_is_read_into_its_components_and_properties() {
    let calendars = read(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nbegin:vevent\r\nsummary;language=nl:Hallo\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
    )
    .unwrap();
    assert_eq!(calendars.len(), 1);
    let calendar = &calendars[0];
    assert_eq!(calendar.name(), "VCALENDAR");
    assert_eq!(calendar.line(), Some(1));
    assert_eq!(calendar.properties()[0].value(), "2.0");
    let event = &calendar.components()[0];
    assert_eq!((event.name(), event.line()), ("VEVENT", Some(3)));
    let summary = &event.properties()[0];
    assert_eq!(summary.name(), "SUMMARY");
    assert_eq!(summary.find_param("LANGUAGE").map(Param::value), Some("nl"));
    assert_eq!(summary.value(), "Hallo");
    assert_eq!(summary.line(), Some(4));
    assert_eq!(calendar.place(), Some(Place::at(0, 1)));
    assert_eq!(event.place(), Some(Place::at(30, 3)));
    assert_eq!(summary.place(), Some(Place::at(44, 4)));
}

#[test]
fn a_refusal_is_at_the_first_byte_of_its_content_line() {
    let place = |text: &str| {
        components(text.as_bytes(), Limits::new())
            .unwrap_err()
            .place()
    };
    // A byte order mark is counted, and a fold is of the line before it.
    assert_eq!(
        place("\u{FEFF}BEGIN:VCALENDAR\r\nX:1\r\n x\r\nY\r\nEND:VCALENDAR"),
        Some(Place::at(29, 4))
    );
    // A component left open is at its `BEGIN`.
    assert_eq!(
        place("BEGIN:VCALENDAR\nBEGIN:VEVENT\n"),
        Some(Place::at(16, 2))
    );
    assert_eq!(place(""), None);
}

#[test]
fn a_parameter_is_read_quoted_or_not_with_its_values_and_rfc_6868() {
    let calendars = read(
        "BEGIN:VCALENDAR\r\nATTENDEE;CN=\"Doe, Jane\";MEMBER=\"a:b\",c,;X=^'hi^'^n:mailto:x@y\r\nEND:VCALENDAR",
    )
    .unwrap();
    let attendee = &calendars[0].properties()[0];
    let params = attendee.params();
    assert_eq!(params[0].values(), ["Doe, Jane"]);
    assert_eq!(params[1].values(), ["a:b", "c", ""]);
    assert_eq!(params[2].values(), ["\"hi\"\n"]);
    assert_eq!(attendee.value(), "mailto:x@y");
}

#[test]
fn a_value_keeps_every_colon_and_semicolon_after_the_first_colon() {
    let calendars = read("BEGIN:VCALENDAR\r\nX-A:b:c;d=e\r\nX-B:\r\nEND:VCALENDAR").unwrap();
    assert_eq!(calendars[0].properties()[0].value(), "b:c;d=e");
    assert_eq!(calendars[0].properties()[1].value(), "");
}

#[test]
fn a_stream_holds_one_calendar_after_another() {
    let calendars =
        read("BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\nBEGIN:VCALENDAR\r\nX:1\r\nEND:VCALENDAR")
            .unwrap();
    assert_eq!(calendars.len(), 2);
    assert_eq!(calendars[1].line(), Some(3));
}

#[test]
fn a_component_name_may_have_blanks_around_it() {
    let calendars = read("BEGIN: VCALENDAR \r\nEND:VCALENDAR\t").unwrap();
    assert_eq!(calendars[0].name(), "VCALENDAR");
}

#[test]
fn a_line_that_is_no_content_line_is_refused_on_its_line() {
    for line in [
        "X",
        ":value",
        "X;:v",
        "X;P:v",
        "X;P=\"open:v",
        "X;P=a\"b:v",
        "X;P=\"a\"b:v",
        "X Y:v",
        "X:a\u{1}b",
        "X;P=\"a\u{1}\":v",
        "X;P=a\u{7f}:v",
        "BEGIN:V EVENT",
        "BEGIN:",
    ] {
        let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{line}\r\nEND:VCALENDAR");
        assert_eq!(
            refused(&text, Limits::new()),
            ("syntax", Some(3)),
            "{line:?}"
        );
    }
}

#[test]
fn a_tab_is_a_character_of_a_value() {
    let calendars = read("BEGIN:VCALENDAR\r\nX;P=\"a\tb\":c\td\r\nEND:VCALENDAR").unwrap();
    let property = &calendars[0].properties()[0];
    assert_eq!(property.value(), "c\td");
    assert_eq!(property.params()[0].value(), "a\tb");
}

#[test]
fn a_line_is_read_as_utf8_once_its_folds_are_joined() {
    let error = components(
        b"BEGIN:VCALENDAR\r\nX:a\r\n \xFF\r\nEND:VCALENDAR",
        Limits::new(),
    )
    .unwrap_err();
    assert_eq!((error.kind(), error.line()), ("not_text", Some(2)));
}

#[test]
fn components_nest_and_each_end_ends_the_last_begun() {
    assert_eq!(
        refused(
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nEND:VCALENDAR",
            Limits::new()
        ),
        ("mismatched", Some(3))
    );
    assert_eq!(
        refused("END:VCALENDAR", Limits::new()),
        ("mismatched", Some(1))
    );
    assert_eq!(
        refused("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nX:1", Limits::new()),
        ("unclosed", Some(2))
    );
    assert_eq!(refused("X:1", Limits::new()), ("outside", Some(1)));
    assert_eq!(
        refused("BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\nX:1", Limits::new()),
        ("outside", Some(3))
    );
    assert_eq!(
        refused("BEGIN:VCARD\r\nEND:VCARD", Limits::new()),
        ("not_calendar", Some(1))
    );
    assert_eq!(refused("", Limits::new()), ("empty", None));
    assert_eq!(refused("\r\n\r\n", Limits::new()), ("empty", None));
}

#[test]
fn each_limit_is_held_where_it_is_passed() {
    let text = "BEGIN:VCALENDAR\r\nA;P=1,2:xxxxxxxxxxxxxxxx\r\nBEGIN:VEVENT\r\nB:y\r\nEND:VEVENT\r\nEND:VCALENDAR";
    assert!(components(text.as_bytes(), Limits::new().bytes(text.len())).is_ok());
    assert_eq!(
        refused(text, Limits::new().bytes(text.len() - 1)),
        ("too_large", None)
    );
    assert!(
        components(
            text.as_bytes(),
            Limits::new().components(2).properties(2).params(2).depth(2)
        )
        .is_ok()
    );
    assert_eq!(
        refused(text, Limits::new().components(1)),
        ("too_many_components", Some(3))
    );
    assert_eq!(
        refused(text, Limits::new().properties(1)),
        ("too_many_properties", Some(4))
    );
    assert_eq!(
        refused(text, Limits::new().params(1)),
        ("too_many_params", Some(2))
    );
    assert_eq!(refused(text, Limits::new().depth(1)), ("too_deep", Some(3)));
    assert_eq!(
        refused(text, Limits::new().line_bytes(20)),
        ("line_too_long", Some(2))
    );
    let error = components(text.as_bytes(), Limits::new().depth(1)).unwrap_err();
    assert_eq!(error.reason(), Kind::TooDeep { most: 1 });
}
