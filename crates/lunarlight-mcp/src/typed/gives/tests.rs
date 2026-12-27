use std::collections::BTreeMap;

use super::*;
use crate::typed::testing::{City, Forecast};

fn given(gives: impl Gives) -> ToolResult {
    gives.given().unwrap()
}

#[test]
fn a_tool_gives_nothing_a_text_or_blocks_and_promises_none_of_them() {
    let rain = || ToolResult::new(vec![Content::text("Rain.")]);
    assert_eq!(given("Rain."), rain());
    assert_eq!(given("Rain.".to_owned()), rain());
    assert_eq!(given(rain()), rain());
    assert_eq!(given(()), ToolResult::new(Vec::new()));
    let promised = [
        <()>::promises(),
        String::promises(),
        <&'static str>::promises(),
        ToolResult::promises(),
        Result::<String, ToolError>::promises(),
    ];
    assert_eq!(promised, [None, None, None, None, None]);
}

#[test]
fn a_structured_value_is_given_as_its_json_twice_and_promised_by_its_type() {
    let forecast = Structured(Forecast { rain: true });
    assert!(format!("{forecast:?}").ends_with("Forecast)"));
    let json = r#"{"rain":true}"#;
    assert_eq!(
        given(forecast),
        ToolResult::new(vec![Content::text(json)]).structured(json)
    );
    let promised = Some(Described::of::<Forecast>());
    assert_eq!(Structured::<Forecast>::promises(), promised);
    assert_eq!(
        Result::<Structured<Forecast>, ToolError>::promises(),
        promised
    );
}

/// A type whose value is no JSON, as the keys of its map are no text.
#[derive(Serialize)]
struct Odd(BTreeMap<(u8, u8), u8>);

impl Typed for Odd {
    const NAME: &str = "Odd";
    const SCHEMA: &str = City::SCHEMA;
}

#[test]
fn a_value_that_cannot_be_written_is_a_failure_no_client_reads() {
    let odd = Structured(Odd(BTreeMap::from([((1, 2), 3)])));
    assert!(odd.given().unwrap_err().error().is_some());
}

#[test]
fn an_error_is_hidden_and_a_text_of_the_application_s_is_shown() {
    let failed = || -> Result<String, ToolError> { Ok("hunter2".parse::<u8>()?.to_string()) };
    let hidden = failed().given().unwrap_err();
    assert_eq!(hidden.text(), None);
    assert_eq!(
        hidden.error().map(ToString::to_string).as_deref(),
        Some("invalid digit found in string")
    );
    assert_eq!(format!("{hidden:?}"), "ToolError(hidden)");

    let shown = Err::<String, _>(ToolError::shown("hunter2"))
        .given()
        .unwrap_err();
    assert_eq!(shown.text(), Some("hunter2"));
    assert!(shown.error().is_none());
    assert_eq!(format!("{shown:?}"), "ToolError(shown)");
    let worded = ToolError::hidden("the store is down");
    assert_eq!(
        worded.error().map(ToString::to_string).as_deref(),
        Some("the store is down")
    );
}

#[test]
fn a_client_is_told_that_a_tool_failed_and_why_where_it_is_shown() {
    let told = |text: &str| ToolResult::new(vec![Content::text(text)]).failed();
    assert_eq!(
        ToolError::shown("Name a city.").told(),
        told("Name a city.")
    );
    assert_eq!(
        ToolError::hidden("hunter2").told(),
        told("The tool failed.")
    );
}
