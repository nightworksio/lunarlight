use super::*;
use crate::Input;
use crate::gives::Structured;
use crate::testing::{City, Forecast};

fn mcp(limits: Limits) -> Mcp<()> {
    Mcp::new(Info::new("weather", "1"), limits, Listening::here(8080))
}

fn refused(listed: Result<Mcp<()>, McpError>) -> (&'static str, String) {
    let error = listed.unwrap_err();
    (error.kind(), error.tool().to_owned())
}

async fn done() {}

#[test]
fn a_tool_is_named_as_the_protocol_asks() {
    let named = |name: &str| mcp(Limits::new()).tool(About::reads(name, ""), done);
    let longest = "a".repeat(MOST_NAME);
    for name in ["getUser", "DATA_EXPORT_v2", "admin.tools-list", &longest] {
        assert!(named(name).is_ok(), "{name}");
    }
    let long = "a".repeat(MOST_NAME + 1);
    for name in ["", "a b", "a/b", "é", "a\n", &long] {
        assert_eq!(refused(named(name)), ("name", name.to_owned()));
    }
}

#[test]
fn a_tool_is_listed_once_and_within_the_limits() {
    let one = mcp(Limits::new().entries(1))
        .tool(About::reads("a", ""), done)
        .unwrap();
    let full = one.tool(About::reads("b", ""), done);
    assert_eq!(refused(full), ("unlisted", "b".to_owned()));
    let twice = mcp(Limits::new())
        .tool(About::reads("a", ""), done)
        .and_then(|one| one.tool(About::adds("a", ""), done));
    assert_eq!(refused(twice), ("unlisted", "a".to_owned()));
}

/// A type that is no object.
#[derive(serde::Deserialize, serde::Serialize)]
struct Number(u8);

impl lunarlight_moth_contract::Typed for Number {
    const NAME: &str = "Number";
    const SCHEMA: &str = r#"{"type":"integer"}"#;
}

#[test]
fn a_type_that_is_no_object_is_neither_taken_nor_given() {
    let takes = |Input(Number(number)): Input<Number>| async move { number.to_string() };
    let gives = || async { Structured(Number(1)) };
    let listed = mcp(Limits::new()).tool(About::reads("takes", ""), takes);
    assert_eq!(refused(listed), ("schema", "takes".to_owned()));
    let listed = mcp(Limits::new()).tool(About::reads("gives", ""), gives);
    assert_eq!(refused(listed), ("schema", "gives".to_owned()));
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
fn a_type_with_a_schema_that_is_none_is_not_taken() {
    /// A type whose schema has a keyword nobody knows.
    #[derive(serde::Deserialize)]
    struct Misspelt {}

    impl lunarlight_moth_contract::Typed for Misspelt {
        const NAME: &str = "Misspelt";
        const SCHEMA: &str = r#"{"type":"object","minimun":1}"#;
    }

    let takes = |Input(Misspelt {}): Input<Misspelt>| async {};
    let listed = mcp(Limits::new()).tool(About::reads("takes", ""), takes);
    assert_eq!(refused(listed), ("schema", "takes".to_owned()));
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
