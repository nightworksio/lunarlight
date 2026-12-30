use std::sync::{Arc, Mutex};

use lunarlight_mcp::typed::Structured;
use lunarlight_mcp::{Content, Contents, Info, Resource, Tool};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, duplex, split};

use super::*;
use crate::serve::{Ended, Serve};

#[derive(Deserialize)]
struct City {
    city: String,
}

impl Typed for City {
    const NAME: &str = "City";
    const SCHEMA: &str = r#"{"type":"object","properties":{"city":{"type":"string","minLength":1}},"required":["city"]}"#;
}

#[derive(Serialize)]
struct Forecast {
    rain: bool,
}

impl Typed for Forecast {
    const NAME: &str = "Forecast";
    const SCHEMA: &str =
        r#"{"type":"object","properties":{"rain":{"type":"boolean"}},"required":["rain"]}"#;
}

fn server() -> Server {
    Server::new(Info::new("weather", "1"), Limits::new())
}

/// What a client that says each of `lines` and nothing more reads, and what the
/// program notes.
async fn said<F, A>((server, answer): (Server, F), lines: &[&str]) -> (Vec<String>, Vec<Note>)
where
    F: Fn(Ask, Caller) -> A + Send + Sync + 'static,
    A: Future<Output = Outcome> + Send + 'static,
{
    let hello = concat!(
        r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"#,
        r#""protocolVersion":"2025-11-25","capabilities":{},"#,
        r#""clientInfo":{"name":"host","version":"1"}}}"#,
    );
    let ready = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    let notes = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&notes);
    let (mut client, other_end) = duplex(65_536);
    let (input, output) = split(other_end);
    let serving = Serve::new(server)
        .noting(move |note| kept.lock().unwrap().push(note.clone()))
        .over(input, output, std::future::pending(), answer);
    let asking = async {
        for line in [hello, ready].iter().chain(lines) {
            client.write_all(line.as_bytes()).await.unwrap();
            client.write_all(b"\n").await.unwrap();
        }
        client.shutdown().await.unwrap();
        let mut said = String::new();
        client.read_to_string(&mut said).await.unwrap();
        said.lines().skip(1).map(str::to_owned).collect()
    };
    let (ended, said) = tokio::join!(serving, asking);
    assert_eq!(ended.unwrap(), Ended::Input);
    let notes = notes.lock().unwrap().clone();
    (said, notes)
}

/// The call of the tool `name` with `arguments`, which asks to be told how far
/// it has come.
fn call(name: &str, arguments: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{name}","arguments":{arguments},"_meta":{{"progressToken":"t"}}}}}}"#
    )
}

/// What a client is answered that calls the one tool `run` with `arguments`.
async fn answered<Args, F: Call<Args>>(run: F, arguments: &str) -> (Vec<String>, Vec<Note>) {
    let tools = Tools::new(server()).tool(About::reads("run", ""), run);
    said(tools.unwrap().into_parts(), &[&call("run", arguments)]).await
}

/// The answer to a call that gave the text `said`.
fn text(said: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","result":{{"content":[{{"type":"text","text":"{said}"}}]}},"id":1}}"#
    )
}

const UTRECHT: &str = r#"{"city":"Utrecht"}"#;

#[tokio::test]
async fn a_tool_takes_nothing_its_arguments_its_caller_or_both() {
    let nothing = || async { "nothing" };
    let input = |Input(City { city }): Input<City>| async move { city };
    let caller = |caller: Caller| async move {
        caller.progress(1.0, None, None);
        "told"
    };
    let both = |Input(City { city }): Input<City>, caller: Caller| async move {
        caller.progress(1.0, None, None);
        city
    };
    assert_eq!(answered(nothing, "{}").await.0, [text("nothing")]);
    assert_eq!(answered(input, UTRECHT).await.0, [text("Utrecht")]);
    let (told, _) = answered(caller, "{}").await;
    assert_eq!(told.len(), 2);
    assert!(told[0].contains("notifications/progress"), "{told:?}");
    assert_eq!(told[1], text("told"));
    let (told, _) = answered(both, UTRECHT).await;
    assert_eq!(told.len(), 2);
    assert_eq!(told[1], text("Utrecht"));
}

#[test]
fn a_tool_is_listed_by_what_it_takes_and_promises() {
    fn typed<A, F: Call<A>>(_: &F) -> (Option<Described>, Option<Described>) {
        (F::takes(), F::promises())
    }
    let forecast = || Structured(Forecast { rain: true });
    let (city, promised) = (Described::of::<City>(), Described::of::<Forecast>());
    let promised = Some(promised);
    let takes = Some(city);
    assert_eq!(typed(&move || ready(forecast())), (None, promised.clone()));
    assert_eq!(
        typed(&move |_: Caller| ready(forecast())),
        (None, promised.clone())
    );
    assert_eq!(
        typed(&move |_: Input<City>| ready(forecast())),
        (takes.clone(), promised.clone())
    );
    assert_eq!(
        typed(&move |_: Input<City>, _: Caller| ready(forecast())),
        (takes, promised)
    );
    assert_eq!(typed(&|| ready(())), (None, None));
}

#[tokio::test]
async fn arguments_off_the_schema_never_reach_the_tool() {
    let never = |_: Input<City>| async { "called" };
    let (told, notes) = answered(never, r#"{"city":""}"#).await;
    assert_eq!(told.len(), 1);
    assert!(told[0].contains(r#""isError":true"#), "{told:?}");
    assert!(told[0].contains("minLength"), "{told:?}");
    assert_eq!(notes, []);
}

/// Arguments whose type reads less than its schema lets past.
#[derive(Deserialize)]
struct Narrow {
    city: u8,
}

impl Typed for Narrow {
    const NAME: &str = "Narrow";
    const SCHEMA: &str = City::SCHEMA;
}

#[tokio::test]
async fn arguments_that_are_not_the_type_are_a_failure_no_client_reads() {
    let one = answered(
        |Input(Narrow { city }): Input<Narrow>| async move { city.to_string() },
        UTRECHT,
    )
    .await;
    let two = answered(
        |Input(Narrow { city }): Input<Narrow>, _: Caller| async move { city.to_string() },
        UTRECHT,
    )
    .await;
    for (told, notes) in [one, two] {
        assert_eq!(told.len(), 1);
        assert!(told[0].contains("The tool failed."), "{told:?}");
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].kind(), "failed");
    }
}

#[tokio::test]
async fn a_failure_is_told_as_the_tool_shows_it_and_noted_where_it_hides_it() {
    let shows = || async { Err::<(), _>(ToolError::shown("Name a city.")) };
    let (told, notes) = answered(shows, "{}").await;
    assert!(told[0].contains("Name a city."), "{told:?}");
    assert!(told[0].contains(r#""isError":true"#), "{told:?}");
    assert_eq!(notes, []);

    let hides = || async { Err::<(), _>(ToolError::hidden("hunter2")) };
    let (told, notes) = answered(hides, "{}").await;
    assert!(told[0].contains("The tool failed."), "{told:?}");
    assert!(!told[0].contains("hunter2"), "{told:?}");
    let hidden = Note::Failed {
        what: "the tool `run`".to_owned(),
        why: Secret::new("hunter2"),
    };
    assert_eq!(notes, [hidden]);
}

#[tokio::test]
async fn what_is_no_tool_of_these_is_answered_by_another_or_fails() {
    let offered = || {
        server()
            .tool(Tool::new("before", r#"{"type":"object"}"#))
            .and_then(|server| server.resource(Resource::new("a:b", "b")))
            .unwrap()
    };
    let tools = || {
        Tools::new(offered())
            .tool(About::reads("run", ""), || async { "run" })
            .unwrap()
    };
    let read = r#"{"jsonrpc":"2.0","id":1,"method":"resources/read","params":{"uri":"a:b"}}"#;
    let other = |ask: Ask, _: Caller| async move {
        match ask {
            Ask::Tool { name, .. } => Outcome::Tool(ToolResult::new(vec![Content::text(&name)])),
            _ => Outcome::Resource(vec![Contents::text("a:b", None, "read")]),
        }
    };
    for (line, part) in [
        (call("run", "{}"), r#""text":"run""#),
        (call("before", "{}"), r#""text":"before""#),
        (read.to_owned(), r#""text":"read""#),
    ] {
        let (told, _) = said(tools().into_parts_or(other), &[&line]).await;
        assert!(told[0].contains(part), "{told:?}");
    }
    let (told, _) = said(tools().into_parts(), &[read]).await;
    assert!(told[0].contains(r#""error""#), "{told:?}");
}

#[test]
fn a_tool_that_is_not_listed_is_refused_and_the_names_of_the_others_are_shown() {
    let tools = Tools::new(server())
        .tool(About::reads("b", "hidden words"), || ready(()))
        .and_then(|tools| tools.tool(About::reads("a", ""), || ready(())))
        .unwrap();
    assert_eq!(format!("{tools:?}"), r#"Tools { tools: ["a", "b"], .. }"#);
    let twice = tools.tool(About::adds("a", ""), || ready(()));
    assert_eq!(twice.unwrap_err().kind(), "unlisted");
}

#[test]
fn a_call_under_way_shows_nothing_of_what_it_does() {
    let calling = Calling::new(std::future::pending());
    assert_eq!(format!("{calling:?}"), "Calling { .. }");
}
