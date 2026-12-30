use super::*;

#[test]
fn a_name_is_held_in_upper_case_and_found_in_any() {
    let property = Property::raw("x-wr-calname", "a").with_param("language", ["nl"]);
    assert_eq!(property.name(), "X-WR-CALNAME");
    assert_eq!(property.params()[0].name(), "LANGUAGE");
    assert_eq!(
        property.find_param("Language").map(Param::value),
        Some("nl")
    );
    assert!(property.find_param("TZID").is_none());
    let component = Component::new("vevent")
        .with_property(property.clone())
        .with_property(Property::raw("X-WR-CALNAME", "b"));
    assert_eq!(component.name(), "VEVENT");
    assert_eq!(component.find("x-wr-calname"), Some(&property));
    assert_eq!(component.find_all("X-wr-CALNAME").count(), 2);
    assert!(component.find("SUMMARY").is_none());
}

#[test]
fn a_text_is_escaped_when_its_property_is_made_and_read_back_whole() {
    let property = Property::text("SUMMARY", "a;b,c\nd");
    assert_eq!(property.value(), "a\\;b\\,c\\nd");
    assert_eq!(property.as_text(), "a;b,c\nd");
    let list = Property::texts("CATEGORIES", ["a,b", "c"]);
    assert_eq!(list.value(), "a\\,b,c");
    assert_eq!(list.as_texts(), ["a,b", "c"]);
    assert_eq!(
        Property::raw("URL", "https://x/?a=1,2").value(),
        "https://x/?a=1,2"
    );
}

#[test]
fn a_parameter_has_its_values_in_order_and_its_first_is_its_value() {
    let property = Property::raw("ATTENDEE", "mailto:x@example.com")
        .with_param("MEMBER", ["a", "b"])
        .with_param("X-EMPTY", []);
    assert_eq!(property.params()[0].values(), ["a", "b"]);
    assert_eq!(property.params()[0].value(), "a");
    assert_eq!(property.params()[1].value(), "");
}

#[test]
fn what_is_made_has_no_place() {
    assert_eq!(Property::raw("A", "b").line(), None);
    assert_eq!(Property::raw("A", "b").place(), None);
    assert_eq!(Component::new("A").line(), None);
    assert_eq!(Component::new("A").place(), None);
    let read = Property::read("A".to_owned(), Vec::new(), "b".to_owned(), Place::at(20, 3));
    assert_eq!(
        (read.line(), read.place()),
        (Some(3), Some(Place::at(20, 3)))
    );
    let begun = Component::begun("A".to_owned(), Place::at(30, 4));
    assert_eq!(
        (begun.line(), begun.place()),
        (Some(4), Some(Place::at(30, 4)))
    );
}

#[test]
fn nothing_a_value_says_is_shown() {
    let property =
        Property::text("DESCRIPTION", "password hunter2").with_param("CN", ["secret name"]);
    let shown = format!("{property:?}");
    assert_eq!(
        shown,
        "Property { name: \"DESCRIPTION\", params: [Param { name: \"CN\", values: 1 }], line: None, .. }"
    );
    let component = Component::new("VEVENT")
        .with_property(property)
        .with_component(Component::new("VALARM"));
    assert_eq!(
        format!("{component:?}"),
        "Component { name: \"VEVENT\", properties: 1, components: 1, line: None }"
    );
    assert_eq!(component.components()[0].name(), "VALARM");
    assert_eq!(component.properties().len(), 1);
}
