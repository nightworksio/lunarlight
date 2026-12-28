use super::*;
use crate::plan::Rect;
use crate::wire::testing::{asked, heard};
use crate::wire::{Argument, Protocol, SCRIPT, Wire};

fn done(id: u64, result: &str) -> String {
    format!(r#"{{"type":"success","id":{id},"result":{result}}}"#)
}

const OPEN: Ask<'static> = Ask::Open {
    width: 390,
    height: 844,
    scale: 250,
};

/// A wire with its session begun and a tab open, as `C1`.
fn opened() -> Wire {
    let mut wire = Wire::new(Protocol::Bidi);
    assert_eq!(
        asked(&mut wire, &OPEN),
        [r#"{"id":1,"method":"session.new","params":{"capabilities":{}}}"#]
    );
    let (nothing, subscribe) = heard(&mut wire, &done(1, "{}"));
    assert_eq!(nothing, "Nothing");
    assert_eq!(
        subscribe,
        [
            r#"{"id":2,"method":"session.subscribe","params":{"events":["browsingContext.contextDestroyed"]}}"#
        ]
    );
    let (_, create) = heard(&mut wire, &done(2, "{}"));
    assert_eq!(
        create,
        [r#"{"id":3,"method":"browsingContext.create","params":{"type":"tab"}}"#]
    );
    let (_, viewport) = heard(&mut wire, &done(3, r#"{"context":"C1"}"#));
    assert_eq!(
        viewport,
        [concat!(
            r#"{"id":4,"method":"browsingContext.setViewport","params":{"context":"C1","#,
            r#""viewport":{"width":390,"height":844},"devicePixelRatio":2.5}}"#
        )]
    );
    let (answered, nothing) = heard(&mut wire, &done(4, "{}"));
    assert_eq!(answered, "Done");
    assert_eq!(nothing, Vec::<String>::new());
    wire
}

#[test]
fn a_command_is_written_with_its_id() {
    let frame = command(u64::MAX, "session.end", New::Object(vec![]));
    assert_eq!(
        frame.as_str(),
        r#"{"id":18446744073709551615,"method":"session.end","params":{}}"#
    );
}

#[test]
fn a_page_is_gone_to_measured_and_captured_in_its_context() {
    let mut wire = opened();
    let load = Ask::Load {
        url: "https://a.example/?q=1",
        wait: Wait::Parsed,
    };
    assert_eq!(
        asked(&mut wire, &load),
        [concat!(
            r#"{"id":5,"method":"browsingContext.navigate","params":{"context":"C1","#,
            r#""url":"https://a.example/?q=1","wait":"interactive"}}"#
        )]
    );
    assert_eq!(heard(&mut wire, &done(5, "{}")).0, "Done");
    let measure = Ask::Call {
        script: SCRIPT,
        arguments: &[Argument::Text("data-shot"), Argument::Number(64)],
    };
    let expected = format!(
        r#"{{"id":6,"method":"script.callFunction","params":{{"functionDeclaration":"{SCRIPT}","awaitPromise":false,"target":{{"context":"C1","sandbox":"lunarlight"}},"arguments":[{{"type":"string","value":"data-shot"}},{{"type":"number","value":64}}],"resultOwnership":"none"}}}}"#
    );
    assert_eq!(asked(&mut wire, &measure), [expected]);
    let wrote = r#"{"type":"success","realm":"R","result":{"type":"string","value":"{}"}}"#;
    assert_eq!(heard(&mut wire, &done(6, wrote)).0, r#"Answer("{}")"#);

    let rect = Rect {
        x: 1,
        y: 2,
        width: 3,
        height: 4,
    };
    assert_eq!(
        asked(&mut wire, &Ask::Capture(rect)),
        [concat!(
            r#"{"id":7,"method":"browsingContext.captureScreenshot","params":{"context":"C1","#,
            r#""origin":"document","format":{"type":"image/png"},"#,
            r#""clip":{"type":"box","x":1,"y":2,"width":3,"height":4}}}"#
        )]
    );
    assert_eq!(
        heard(&mut wire, &done(7, r#"{"data":"AAAA"}"#)).0,
        r#"Answer("AAAA")"#
    );
    assert_eq!(
        heard(&mut wire, &done(7, r#"{"data":"AAAA"}"#)).0,
        "Nothing",
        "it is answered once"
    );
    assert_eq!(
        asked(&mut wire, &Ask::Close),
        [r#"{"id":8,"method":"browsingContext.close","params":{"context":"C1"}}"#]
    );
    assert_eq!(asked(&mut wire, &Ask::Close), Vec::<String>::new());
    assert_eq!(
        asked(&mut wire, &OPEN),
        [r#"{"id":9,"method":"browsingContext.create","params":{"type":"tab"}}"#],
        "the session is begun once"
    );
}

#[test]
fn a_closed_tab_leaves_nothing_waited_for() {
    let mut wire = opened();
    let load = Ask::Load {
        url: "https://a.example/",
        wait: Wait::Loaded,
    };
    asked(&mut wire, &load);
    asked(&mut wire, &Ask::Close);
    assert_eq!(heard(&mut wire, &done(5, "{}")).0, "Nothing");
    let destroyed =
        r#"{"type":"event","method":"browsingContext.contextDestroyed","params":{"context":"C1"}}"#;
    assert_eq!(heard(&mut wire, destroyed).0, "Nothing");
}

#[test]
fn a_destroyed_tab_is_gone_and_leaves_nothing_waited_for() {
    let mut wire = opened();
    asked(
        &mut wire,
        &Ask::Capture(Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        }),
    );
    let destroyed =
        r#"{"type":"event","method":"browsingContext.contextDestroyed","params":{"context":"C1"}}"#;
    assert_eq!(heard(&mut wire, destroyed).0, "Gone");
    assert_eq!(heard(&mut wire, destroyed).0, "Nothing");
    assert_eq!(
        heard(&mut wire, &done(5, r#"{"data":"AAAA"}"#)).0,
        "Nothing"
    );
    assert_eq!(asked(&mut wire, &Ask::Close), Vec::<String>::new());
}

#[test]
fn a_failure_is_a_navigation_s_only_for_the_navigation() {
    let mut wire = opened();
    let failed = |id: &str| format!(r#"{{"type":"error","id":{id},"error":"unknown error"}}"#);
    assert_eq!(
        heard(&mut wire, &failed("null")).0,
        "Nothing",
        "nothing is waited for"
    );
    asked(
        &mut wire,
        &Ask::Capture(Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        }),
    );
    assert_eq!(heard(&mut wire, &failed("4")).0, "Nothing");
    assert_eq!(heard(&mut wire, &failed("5")).0, "Refused(Refused)");
    assert_eq!(heard(&mut wire, &failed("5")).0, "Nothing");
    let load = Ask::Load {
        url: "https://a.example/",
        wait: Wait::Loaded,
    };
    asked(&mut wire, &load);
    assert_eq!(heard(&mut wire, &failed("6")).0, "Refused(Navigation)");
}

#[test]
fn a_wait_has_the_readiness_state_for_it() {
    assert_eq!(Wait::Loaded.readiness(), "complete");
    assert_eq!(Wait::Parsed.readiness(), "interactive");
}
