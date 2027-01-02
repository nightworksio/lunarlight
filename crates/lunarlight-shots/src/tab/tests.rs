use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use lunarlight_http::UnansweredKind;
use lunarlight_secret::SecretText;

use super::*;

/// A clock that only a socket's waits move.
#[derive(Clone)]
struct Waited(Arc<Mutex<Timestamp>>);

impl Clock for Waited {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

/// What a browser was sent, and the code it was closed with.
#[derive(Clone, Default)]
struct Sent(Arc<Mutex<(Vec<String>, Option<u16>)>>);

/// A browser that opens a tab, and then says what a test has it say, in
/// turn, whatever it is sent.
struct Scripted {
    clock: Waited,
    says: VecDeque<Received>,
    sent: Sent,
    /// Whether it is lost once it has said all, and not only silent.
    breaks: bool,
}

fn gone() -> SocketError {
    SocketError::new(
        UnansweredKind::Broken,
        &SecretText::plain("ws://127.0.0.1:9222/"),
        "gone",
    )
}

impl Socket for Scripted {
    fn send(&mut self, frame: Frame) -> Result<(), SocketError> {
        let mut sent = self.sent.0.lock().unwrap();
        if self.breaks && self.says.is_empty() {
            return Err(gone());
        }
        sent.0.push(frame.into_string());
        Ok(())
    }

    fn receive(&mut self, wait: Duration) -> Result<Option<Received>, SocketError> {
        if let Some(received) = self.says.pop_front() {
            return Ok(Some(received));
        }
        if self.breaks {
            return Err(gone());
        }
        let mut now = self.clock.0.lock().unwrap();
        *now = now.checked_add(wait).unwrap();
        Ok(None)
    }

    fn close(&mut self, code: u16) {
        self.sent.0.lock().unwrap().1 = Some(code);
    }
}

fn frame(text: &str) -> Received {
    Received::Text(text.to_owned())
}

/// The three replies a tab is opened with.
const OPENED: [&str; 3] = [
    r#"{"id":1,"result":{"targetId":"T1"}}"#,
    r#"{"id":2,"result":{"sessionId":"S1"}}"#,
    r#"{"id":3,"result":{},"sessionId":"S1"}"#,
];

/// A tab that is opened by a browser that then says each of `says`, and what
/// that browser was sent from there on.
fn tab(says: &[&str], breaks: bool) -> (Tab<Scripted, Waited>, Sent) {
    let sent = Sent::default();
    let clock = Waited(Arc::new(Mutex::new(Timestamp::UNIX_EPOCH)));
    let browser = Scripted {
        clock: clock.clone(),
        says: OPENED.iter().chain(says).map(|text| frame(text)).collect(),
        sent: sent.clone(),
        breaks,
    };
    let tab = Tab::open(browser, clock, Duration::from_secs(5)).unwrap();
    let opening = std::mem::take(&mut sent.0.lock().unwrap().0);
    assert_eq!(
        opening,
        [
            r#"{"id":1,"method":"Target.createTarget","params":{"url":"about:blank"}}"#,
            r#"{"id":2,"method":"Target.attachToTarget","params":{"flatten":true,"targetId":"T1"}}"#,
            r#"{"id":3,"method":"Page.enable","params":{},"sessionId":"S1"}"#,
        ]
    );
    (tab, sent)
}

fn methods(sent: &Sent) -> Vec<String> {
    let sent = sent.0.lock().unwrap();
    let method = |frame: &String| {
        let frame: Json = serde_json::from_str(frame).unwrap();
        frame["method"].as_str().unwrap().to_owned()
    };
    sent.0.iter().map(method).collect()
}

#[test]
fn a_command_is_answered_by_its_own_reply() {
    let (mut tab, sent) = tab(
        &[
            r#"{"method":"Page.loadEventFired","params":{},"sessionId":"S1"}"#,
            r#"{"id":3,"result":{"late":true}}"#,
            r#"{"id":2,"error":{"code":1}}"#,
            r#"{"id":4,"result":{"zoom":1.5}}"#,
        ],
        false,
    );
    let answered = tab.ask("Page.zoom", &json!({ "by": 2 })).unwrap();
    assert_eq!(answered, json!({ "zoom": 1.5 }));
    assert_eq!(
        sent.0.lock().unwrap().0,
        [r#"{"id":4,"method":"Page.zoom","params":{"by":2},"sessionId":"S1"}"#]
    );
    drop(tab);
    assert_eq!(sent.0.lock().unwrap().1, Some(CLOSE));
}

#[test]
fn a_command_that_is_not_carried_out_says_which() {
    let refused = |says: &[&str], breaks: bool| {
        let (mut tab, _) = tab(says, breaks);
        tab.ask("Page.zoom", &json!({})).unwrap_err().to_string()
    };
    assert_eq!(
        refused(&[r#"{"id":4,"error":{"code":-32601}}"#], false),
        "the browser refused Page.zoom"
    );
    assert_eq!(refused(&[], false), "Page.zoom did not come in time");
    assert_eq!(
        refused(&["{"], false),
        "the browser was not understood: the frame is not JSON, at byte 1"
    );
    assert!(refused(&[], true).starts_with("the browser was lost: "));
}

#[test]
fn a_browser_that_closes_ends_what_is_waited_for() {
    let (mut tab, _) = tab(&[], false);
    tab.socket.says.push_back(Received::Heard);
    tab.socket.says.push_back(Received::Closed(Some(1001)));
    let closed = tab.evaluate("1").unwrap_err();
    assert_eq!(closed.to_string(), "the browser closed the connection");
}

#[test]
fn an_event_is_waited_for_and_one_that_came_is_kept_until_something_is_asked() {
    const OPENING: &str = r#"{"method":"Page.javascriptDialogOpening","params":{"type":"alert"}}"#;
    let (mut tab, sent) = tab(
        &[
            OPENING,
            r#"{"id":4,"result":{}}"#,
            r#"{"method":"Page.other"}"#,
            r#"{"method":"Page.javascriptDialogOpening","params":{"type":"beforeunload"}}"#,
        ],
        false,
    );
    tab.ask("Page.first", &json!({})).unwrap();
    let kind = |event: Json| event["type"].as_str().map(str::to_owned);
    let event = tab.event("Page.javascriptDialogOpening").unwrap();
    assert_eq!(kind(event).as_deref(), Some("alert"));
    assert_eq!(tab.tell("Page.navigate", &json!({})).unwrap(), 5);
    let event = tab.event("Page.javascriptDialogOpening").unwrap();
    assert_eq!(kind(event).as_deref(), Some("beforeunload"));
    assert_eq!(tab.event("Page.other").unwrap(), Json::Null);
    let late = tab.event("Page.other").unwrap_err();
    assert_eq!(late.to_string(), "Page.other did not come in time");
    assert_eq!(methods(&sent), ["Page.first", "Page.navigate"]);

    // What came before a command is not what comes of it.
    tab.socket.says.push_back(frame(OPENING));
    tab.socket.says.push_back(frame(r#"{"id":6,"result":{}}"#));
    tab.ask("Page.second", &json!({})).unwrap();
    tab.tell("Page.third", &json!({})).unwrap();
    assert!(tab.event("Page.javascriptDialogOpening").is_err());
}

#[test]
fn a_page_is_gone_to_and_waited_for() {
    let loaded = r#"{"id":5,"result":{"result":{"type":"boolean","value":true}}}"#;
    let (mut tab, sent) = tab(&[r#"{"id":4,"result":{"frameId":"F"}}"#, loaded], false);
    tab.go("http://127.0.0.1:8000/").unwrap();
    assert_eq!(methods(&sent), ["Page.navigate", "Runtime.evaluate"]);
    let first = sent.0.lock().unwrap().0[0].clone();
    assert!(
        first.contains(r#""url":"http://127.0.0.1:8000/""#),
        "{first}"
    );
}

#[test]
fn a_page_that_is_not_there_is_refused() {
    let nowhere = r#"{"id":4,"result":{"frameId":"F","errorText":"net::ERR_FAILED"}}"#;
    let (mut tab, _) = tab(&[nowhere], false);
    let refused = tab.go("http://127.0.0.1:1/").unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the browser refused the page: net::ERR_FAILED"
    );
}

#[test]
fn a_key_is_pressed_and_let_go() {
    let (mut tab, sent) = tab(
        &[r#"{"id":4,"result":{}}"#, r#"{"id":5,"result":{}}"#],
        false,
    );
    tab.press("Shift+Tab").unwrap();
    let frames = sent.0.lock().unwrap().0.clone();
    assert!(frames[0].contains(r#""id":4"#) && frames[0].contains("rawKeyDown"));
    assert!(frames[1].contains(r#""id":5"#) && frames[1].contains("keyUp"));
    assert_eq!(frames.len(), 2);
    let none = tab.press("Hyper+k").unwrap_err();
    assert_eq!(none.to_string(), "\"Hyper+k\" names no key");
    let late = tab.press("j").unwrap_err();
    assert_eq!(late.to_string(), "j did not come in time");
}

#[test]
fn a_text_is_composed_and_written() {
    let (mut tab, sent) = tab(
        &[r#"{"id":4,"result":{}}"#, r#"{"id":5,"result":{}}"#],
        false,
    );
    tab.compose("に").unwrap();
    tab.insert("日本").unwrap();
    assert_eq!(
        methods(&sent),
        ["Input.imeSetComposition", "Input.insertText"]
    );
    let late = |tried: Result<(), TabError>| tried.unwrap_err().to_string();
    assert_eq!(
        late(tab.compose("に")),
        "the composition did not come in time"
    );
    assert_eq!(late(tab.insert("日")), "the text did not come in time");
}

#[test]
fn a_page_answers_what_an_expression_comes_to() {
    let (mut tab, sent) = tab(
        &[
            r#"{"id":4,"result":{"result":{"type":"string","value":"turn"}}}"#,
            r#"{"id":5,"result":{"result":{"type":"undefined"}}}"#,
            r#"{"id":6,"result":{"result":{},"exceptionDetails":{"text":"Uncaught","exception":{"description":"Error: no"}}}}"#,
            r#"{"id":7,"result":{"result":{},"exceptionDetails":{"text":"Uncaught"}}}"#,
        ],
        false,
    );
    assert_eq!(tab.evaluate("one").unwrap(), json!("turn"));
    assert_eq!(tab.evaluate("two").unwrap(), Json::Null);
    let threw = |tab: &mut Tab<_, _>| tab.evaluate("three").unwrap_err().to_string();
    assert_eq!(threw(&mut tab), "the page threw Error: no");
    assert_eq!(threw(&mut tab), "the page threw Uncaught");
    assert_eq!(
        sent.0.lock().unwrap().0[0],
        concat!(
            r#"{"id":4,"method":"Runtime.evaluate","params":{"awaitPromise":true,"#,
            r#""expression":"one","returnByValue":true},"sessionId":"S1"}"#
        )
    );
}

#[test]
fn a_truth_is_waited_for_by_the_page_and_named_where_it_is_late() {
    let threw = r#"{"id":5,"result":{"exceptionDetails":{"text":"Uncaught"}}}"#;
    let (mut tab, sent) = tab(&[r#"{"id":4,"result":{}}"#, threw], false);
    tab.until("window.ready").unwrap();
    let asked = sent.0.lock().unwrap().0[0].clone();
    assert!(asked.contains("if (window.ready)"), "{asked}");
    assert!(asked.contains("requestAnimationFrame(look)"), "{asked}");
    let threw = tab.until("window.ready").unwrap_err();
    assert_eq!(threw.to_string(), "the page threw Uncaught");
    let late = tab.until("window.ready").unwrap_err();
    assert_eq!(late.to_string(), "window.ready did not come in time");
}

#[test]
fn the_tree_is_read_as_a_screen_reader_is_handed_it() {
    let tree = r#"{"id":4,"result":{"nodes":[{"ignored":false,"role":{"value":"button"},"name":{"value":"Turn"}}]}}"#;
    let (mut tab, sent) = tab(&[tree, r#"{"id":5,"result":{}}"#], false);
    let all = tab.tree().unwrap();
    assert_eq!((&*all[0].role, &*all[0].name), ("button", "Turn"));
    assert_eq!(methods(&sent), ["Accessibility.getFullAXTree"]);
    let none = tab.tree().unwrap_err().to_string();
    assert!(
        none.starts_with("the browser was not understood: "),
        "{none}"
    );
    let late = tab.tree().unwrap_err().to_string();
    assert_eq!(late, "the tree did not come in time");
}
