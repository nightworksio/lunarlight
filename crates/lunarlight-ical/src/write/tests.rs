use super::*;

#[test]
fn a_component_is_written_begun_its_properties_its_components_and_ended() {
    let component = Component::new("VEVENT")
        .with_property(Property::raw("UID", "u"))
        .with_component(Component::new("VALARM").with_property(Property::raw("ACTION", "DISPLAY")))
        .with_component(Component::new("X-ONE"));
    assert_eq!(
        written(&component).unwrap(),
        "BEGIN:VEVENT\r\nUID:u\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nEND:VALARM\r\nBEGIN:X-ONE\r\nEND:X-ONE\r\nEND:VEVENT\r\n"
    );
}

#[test]
fn a_parameter_is_written_quoted_where_it_must_be_and_each_value_apart() {
    let property = Property::raw("ATTENDEE", "mailto:x@example.com")
        .with_param("CN", ["Doe, Jane"])
        .with_param("MEMBER", ["a", "b"])
        .with_param("X-SAID", ["\"hi\"\r\nATTENDEE:mailto:y"]);
    assert_eq!(
        property_line(&property).unwrap(),
        "ATTENDEE;CN=\"Doe, Jane\";MEMBER=a,b;X-SAID=\"^'hi^'^nATTENDEE:mailto:y\":mailto:x@example.com"
    );
}

#[test]
fn a_name_that_is_not_letters_digits_and_a_dash_is_refused() {
    for component in [
        Component::new("V EVENT"),
        Component::new(""),
        Component::new("VEVENT").with_property(Property::raw("X:EVIL", "")),
        Component::new("VEVENT").with_property(Property::raw("X", "").with_param("A=B", ["c"])),
        Component::new("VEVENT").with_component(Component::new("A\r\nB")),
    ] {
        assert_eq!(written(&component).unwrap_err().kind(), "name");
    }
}

#[test]
fn a_value_written_as_it_is_with_a_control_character_is_refused() {
    for value in ["a\r\nX-EVIL:1", "a\rb", "a\nb", "a\u{0}", "a\u{7f}"] {
        let component = Component::new("VEVENT").with_property(Property::raw("URL", value));
        assert_eq!(
            written(&component).unwrap_err().kind(),
            "control",
            "{value:?}"
        );
    }
    let tab = Component::new("VEVENT").with_property(Property::raw("X", "a\tb"));
    assert!(written(&tab).is_ok());
}

#[test]
fn a_component_nested_past_any_stack_is_written() {
    let mut component = Component::new("X-0");
    for _ in 0..2_000 {
        component = Component::new("X-1").with_component(component);
    }
    let text = written(&component).unwrap();
    assert_eq!(text.matches("BEGIN:").count(), 2_001);
}

#[test]
fn every_line_is_folded() {
    let component =
        Component::new("VEVENT").with_property(Property::text("DESCRIPTION", &"é".repeat(100)));
    let text = written(&component).unwrap();
    for line in text.split("\r\n") {
        assert!(line.len() <= 75);
    }
}
