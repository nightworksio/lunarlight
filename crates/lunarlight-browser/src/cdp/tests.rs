use super::*;
use crate::plan::Rect;
use crate::wire::testing::{asked, heard};
use crate::wire::{Argument, Protocol, SCRIPT, Wire};

const OPEN: Ask<'static> = Ask::Open {
    width: 390,
    height: 844,
    scale: 250,
};

/// A wire with a tab open, as `T1` attached as `S1`.
fn opened() -> Wire {
    let mut wire = Wire::new(Protocol::Cdp);
    assert_eq!(
        asked(&mut wire, &OPEN),
        [r#"{"id":1,"method":"Target.createTarget","params":{"url":"about:blank"}}"#]
    );
    let (nothing, attach) = heard(&mut wire, r#"{"id":1,"result":{"targetId":"T1"}}"#);
    assert_eq!(nothing, "Nothing");
    assert_eq!(
        attach,
        [r#"{"id":2,"method":"Target.attachToTarget","params":{"targetId":"T1","flatten":true}}"#]
    );
    let (_, enable) = heard(&mut wire, r#"{"id":2,"result":{"sessionId":"S1"}}"#);
    assert_eq!(
        enable,
        [r#"{"id":3,"method":"Page.enable","params":{},"sessionId":"S1"}"#]
    );
    let (_, lifecycle) = heard(&mut wire, r#"{"id":3,"result":{},"sessionId":"S1"}"#);
    assert_eq!(
        lifecycle,
        [
            r#"{"id":4,"method":"Page.setLifecycleEventsEnabled","params":{"enabled":true},"sessionId":"S1"}"#
        ]
    );
    let (_, metrics) = heard(&mut wire, r#"{"id":4,"result":{},"sessionId":"S1"}"#);
    assert_eq!(
        metrics,
        [concat!(
            r#"{"id":5,"method":"Emulation.setDeviceMetricsOverride","params":"#,
            r#"{"width":390,"height":844,"deviceScaleFactor":2.5,"mobile":false},"sessionId":"S1"}"#
        )]
    );
    let (done, nothing) = heard(&mut wire, r#"{"id":5,"result":{},"sessionId":"S1"}"#);
    assert_eq!(done, "Done");
    assert_eq!(nothing, Vec::<String>::new());
    wire
}

#[test]
fn a_command_is_written_with_its_id_and_its_session() {
    let browser = command(1, None, "Target.createTarget", New::Object(vec![]));
    assert_eq!(
        browser.as_str(),
        r#"{"id":1,"method":"Target.createTarget","params":{}}"#
    );
    let tab = command(u64::MAX, Some("a\"b"), "Page.enable", New::Object(vec![]));
    assert_eq!(
        tab.as_str(),
        r#"{"id":18446744073709551615,"method":"Page.enable","params":{},"sessionId":"a\"b"}"#
    );
}

#[test]
fn a_page_is_gone_to_measured_and_captured_in_its_session() {
    let mut wire = opened();
    let load = Ask::Load {
        url: "https://a.example/?q=1",
        wait: Wait::Parsed,
    };
    assert_eq!(
        asked(&mut wire, &load),
        [
            r#"{"id":6,"method":"Page.navigate","params":{"url":"https://a.example/?q=1"},"sessionId":"S1"}"#
        ]
    );
    let reply = r#"{"id":6,"result":{"frameId":"F1","loaderId":"L1"},"sessionId":"S1"}"#;
    assert_eq!(heard(&mut wire, reply).0, "Nothing");
    let event = |name: &str| {
        format!(
            r#"{{"method":"Page.lifecycleEvent","params":{{"loaderId":"L1","name":"{name}"}},"sessionId":"S1"}}"#
        )
    };
    assert_eq!(heard(&mut wire, &event("load")).0, "Nothing");
    assert_eq!(heard(&mut wire, &event("DOMContentLoaded")).0, "Done");
    assert_eq!(heard(&mut wire, &event("DOMContentLoaded")).0, "Nothing");

    let measure = Ask::Call {
        script: SCRIPT,
        arguments: &[Argument::Text("data-shot"), Argument::Number(64)],
    };
    assert_eq!(
        asked(&mut wire, &measure),
        [
            r#"{"id":7,"method":"Page.createIsolatedWorld","params":{"frameId":"F1","worldName":"lunarlight"},"sessionId":"S1"}"#
        ]
    );
    let (_, call) = heard(
        &mut wire,
        r#"{"id":7,"result":{"executionContextId":12},"sessionId":"S1"}"#,
    );
    let expected = format!(
        r#"{{"id":8,"method":"Runtime.callFunctionOn","params":{{"functionDeclaration":"{SCRIPT}","executionContextId":12,"arguments":[{{"value":"data-shot"}},{{"value":64}}],"returnByValue":true}},"sessionId":"S1"}}"#
    );
    assert_eq!(call, [expected]);
    let wrote = r#"{"id":8,"result":{"result":{"type":"string","value":"{}"}},"sessionId":"S1"}"#;
    assert_eq!(heard(&mut wire, wrote).0, r#"Answer("{}")"#);
    // A function that threw wrote nothing to go by, whatever came with it.
    let mut threw = Wire::new(Protocol::Cdp);
    asked(&mut threw, &measure);
    heard(&mut threw, r#"{"id":1,"result":{"executionContextId":12}}"#);
    let thrown =
        r#"{"id":2,"result":{"result":{"type":"string","value":"{}"},"exceptionDetails":{}}}"#;
    assert_eq!(heard(&mut threw, thrown).0, "Refused(BadMeasure)");
    let mut wrote_it = Wire::new(Protocol::Cdp);
    asked(&mut wrote_it, &measure);
    heard(
        &mut wrote_it,
        r#"{"id":1,"result":{"executionContextId":12}}"#,
    );
    let plain = r#"{"id":2,"result":{"result":{"type":"string","value":"{}"}}}"#;
    assert_eq!(heard(&mut wrote_it, plain).0, r#"Answer("{}")"#);

    let rect = Rect {
        x: 1,
        y: 2,
        width: 3,
        height: 4,
    };
    assert_eq!(
        asked(&mut wire, &Ask::Capture(rect)),
        [concat!(
            r#"{"id":9,"method":"Page.captureScreenshot","params":{"format":"png","#,
            r#""clip":{"x":1,"y":2,"width":3,"height":4,"scale":1},"captureBeyondViewport":true},"sessionId":"S1"}"#
        )]
    );
    let data = r#"{"id":9,"result":{"data":"AAAA"},"sessionId":"S1"}"#;
    assert_eq!(heard(&mut wire, data).0, r#"Answer("AAAA")"#);
    assert_eq!(heard(&mut wire, data).0, "Nothing", "it is answered once");

    assert_eq!(
        asked(&mut wire, &Ask::Close),
        [r#"{"id":10,"method":"Target.closeTarget","params":{"targetId":"T1"}}"#]
    );
    assert_eq!(asked(&mut wire, &Ask::Close), Vec::<String>::new());
    assert_eq!(
        asked(&mut wire, &OPEN),
        [r#"{"id":11,"method":"Target.createTarget","params":{"url":"about:blank"}}"#],
        "the ids go on, and the next tab is the browser's to name"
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
    let reply = r#"{"id":6,"result":{"frameId":"F1"},"sessionId":"S1"}"#;
    assert_eq!(heard(&mut wire, reply).0, "Nothing");
    let crashed = r#"{"method":"Inspector.targetCrashed","sessionId":"S1"}"#;
    assert_eq!(heard(&mut wire, crashed).0, "Nothing");
}

#[test]
fn a_failure_is_a_navigation_s_only_for_the_navigation() {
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
    let failed = |id: u64| format!(r#"{{"id":{id},"error":{{"code":-32000}}}}"#);
    assert_eq!(heard(&mut wire, &failed(5)).0, "Nothing");
    assert_eq!(heard(&mut wire, &failed(6)).0, "Refused(Refused)");
    assert_eq!(heard(&mut wire, &failed(6)).0, "Nothing");
    let load = Ask::Load {
        url: "https://a.example/",
        wait: Wait::Loaded,
    };
    asked(&mut wire, &load);
    assert_eq!(heard(&mut wire, &failed(7)).0, "Refused(Navigation)");
}

#[test]
fn a_wait_has_the_lifecycle_s_name_for_it() {
    assert_eq!(Wait::Loaded.lifecycle(), "load");
    assert_eq!(Wait::Parsed.lifecycle(), "DOMContentLoaded");
}

#[test]
fn an_event_the_run_asks_nothing_of_is_passed_over() {
    let mut wire = opened();
    let told = r#"{"method":"Page.frameStartedLoading","params":{},"sessionId":"S1"}"#;
    assert_eq!(heard(&mut wire, told), ("Nothing".to_owned(), vec![]));
}

#[test]
fn a_crash_that_names_no_session_is_no_tab_s_before_one_is_attached() {
    let mut wire = Wire::new(Protocol::Cdp);
    asked(&mut wire, &OPEN);
    let crashed = r#"{"method":"Inspector.targetCrashed"}"#;
    assert_eq!(heard(&mut wire, crashed).0, "Nothing");
    let (nothing, attach) = heard(&mut wire, r#"{"id":1,"result":{"targetId":"T1"}}"#);
    assert_eq!(
        (nothing.as_str(), attach.len()),
        ("Nothing", 1),
        "it goes on"
    );
}

#[test]
fn what_a_tab_reached_before_it_was_sent_anywhere_is_not_the_navigation_s() {
    let mut wire = opened();
    let load = r#"{"method":"Page.lifecycleEvent","params":{"loaderId":"L1","name":"load"},"sessionId":"S1"}"#;
    assert_eq!(heard(&mut wire, load).0, "Nothing");
    let ask = Ask::Load {
        url: "https://a.example/",
        wait: Wait::Loaded,
    };
    asked(&mut wire, &ask);
    let reply = r#"{"id":6,"result":{"frameId":"F1","loaderId":"L1"},"sessionId":"S1"}"#;
    assert_eq!(heard(&mut wire, reply).0, "Nothing", "it is waited for");
    assert_eq!(heard(&mut wire, load).0, "Done");
}
