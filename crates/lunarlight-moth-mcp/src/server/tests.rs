use lunarlight_mcp::typed::{Input, Structured};
use lunarlight_typed::Described;

use super::*;
use crate::testing::{City, Forecast};

fn mcp(limits: Limits) -> Mcp<()> {
    Mcp::new(Info::new("weather", "1"), limits, Listening::here(8080))
}

/// The kind a tool named `name` is refused by.
fn refused(listed: Result<Mcp<()>, McpError>, name: &str) -> &'static str {
    let error = listed.unwrap_err();
    assert_eq!(error.tool(), name);
    error.kind()
}

async fn done() {}

#[test]
fn a_tool_that_is_not_listed_is_refused() {
    let twice = mcp(Limits::new())
        .tool(About::reads("a", ""), done)
        .and_then(|one| one.tool(About::adds("a", ""), done));
    assert_eq!(refused(twice, "a"), "unlisted");
}

/// A type that is no object.
#[derive(serde::Deserialize, serde::Serialize)]
struct Number(u8);

impl lunarlight_typed::Typed for Number {
    const NAME: &str = "Number";
    const SCHEMA: &str = r#"{"type":"integer"}"#;
}

#[test]
fn a_type_that_is_no_object_is_neither_taken_nor_given() {
    let takes = |Input(Number(number)): Input<Number>| async move { number.to_string() };
    let gives = || async { Structured(Number(1)) };
    let listed = mcp(Limits::new()).tool(About::reads("takes", ""), takes);
    assert_eq!(refused(listed, "takes"), "schema");
    let listed = mcp(Limits::new()).tool(About::reads("gives", ""), gives);
    assert_eq!(refused(listed, "gives"), "schema");
}

#[test]
fn a_tool_takes_and_promises_what_its_types_say() {
    async fn forecast(Input(City { city }): Input<City>) -> Structured<Forecast> {
        Structured(Forecast {
            rain: city == "Utrecht",
        })
    }
    fn typed<C, A, F: Call<C, A>>(_: &F) -> (Option<Described>, Option<Described>) {
        (F::takes(), F::promises())
    }
    assert_eq!(
        typed::<(), _, _>(&forecast),
        (
            Some(Described::of::<City>()),
            Some(Described::of::<Forecast>())
        )
    );
    assert_eq!(typed::<(), _, _>(&done), (None, None));
}

#[test]
fn it_prints_its_tools_and_where_it_listens() {
    let listed = mcp(Limits::new())
        .origin("https://inspector.example")
        .tool(About::reads("a", "hidden words"), done)
        .unwrap();
    let shown = format!("{listed:?}");
    assert!(
        shown.starts_with(r#"Mcp { tools: ["a"], listening: "#),
        "{shown}"
    );
    assert!(shown.contains("https://inspector.example"), "{shown}");
    assert!(!shown.contains("hidden words"), "{shown}");
}
