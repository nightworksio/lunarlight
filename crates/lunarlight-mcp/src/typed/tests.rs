use lunarlight_typed::Typed;

use super::testing::{City, Forecast};
use super::*;
use crate::{Info, Limits, Session, Step};

fn server(limits: Limits) -> Server {
    Server::new(Info::new("weather", "1"), limits)
}

fn refused(listed: Result<Server, McpError>) -> (&'static str, String) {
    let error = listed.unwrap_err();
    (error.kind(), error.tool().to_owned())
}

/// The tools `server` lists, as a client reads them.
fn listed(server: &Server) -> String {
    let mut session = Session::new();
    let hello = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"#,
        r#""protocolVersion":"2025-11-25","capabilities":{},"#,
        r#""clientInfo":{"name":"host","version":"1"}}}"#,
    );
    session.receive(server, hello);
    session.receive(
        server,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    );
    let steps = session.receive(server, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
    match steps.as_slice() {
        [Step::Reply(reply)] => reply.clone(),
        steps => panic!("{steps:?}"),
    }
}

#[test]
fn a_tool_is_listed_by_its_types_and_what_it_does() {
    let about = About::reads("forecast", "Says the weather.").titled("Forecast");
    let (takes, gives) = (Described::of::<City>(), Described::of::<Forecast>());
    let server = server(Limits::new())
        .typed(about, Some(&takes), Some(&gives))
        .unwrap();
    let listed = listed(&server);
    for part in [
        r#""name":"forecast""#,
        r#""title":"Forecast""#,
        r#""description":"Says the weather.""#,
        r#""readOnlyHint":true"#,
        &format!(r#""inputSchema":{}"#, City::SCHEMA),
        &format!(r#""outputSchema":{}"#, Forecast::SCHEMA),
    ] {
        assert!(listed.contains(part), "{part} in {listed}");
    }
}

#[test]
fn a_tool_that_takes_and_promises_nothing_is_listed_so() {
    let server = server(Limits::new())
        .typed(About::adds("a", ""), None, None)
        .unwrap();
    let listed = listed(&server);
    assert!(listed.contains(&format!(r#""inputSchema":{NOTHING}"#)));
    assert!(!listed.contains("outputSchema"), "{listed}");
    assert!(!listed.contains("title"), "{listed}");
}

#[test]
fn a_tool_is_named_as_the_protocol_asks() {
    let named = |name: &str| server(Limits::new()).typed(About::reads(name, ""), None, None);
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
    let one = |limits| {
        server(limits)
            .typed(About::reads("a", ""), None, None)
            .unwrap()
    };
    let full = one(Limits::new().entries(1)).typed(About::reads("b", ""), None, None);
    assert_eq!(refused(full), ("unlisted", "b".to_owned()));
    let twice = one(Limits::new()).typed(About::adds("a", ""), None, None);
    assert_eq!(refused(twice), ("unlisted", "a".to_owned()));
}

#[test]
fn a_type_that_is_no_object_or_has_no_schema_is_neither_taken_nor_given() {
    for schema in [r#"{"type":"integer"}"#, r#"{"type":"object","minimun":1}"#] {
        let off = Described::new("Off", schema);
        for (takes, gives) in [(Some(&off), None), (None, Some(&off))] {
            let listed = server(Limits::new()).typed(About::reads("a", ""), takes, gives);
            assert_eq!(refused(listed), ("schema", "a".to_owned()), "{schema}");
        }
    }
}
