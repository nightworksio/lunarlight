use std::future::{Future, pending, ready};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lunarlight_encoding::encode_base64;
use lunarlight_http::UnansweredKind;
use lunarlight_socket::WebSocket;
use lunarlight_testkit::{StoppedClock, StoppedTimer};
use serde_json::{Value as Json, json};

use super::*;
use crate::plan::Plan;
use crate::wire::Protocol;

const ENDPOINT: &str = "ws://127.0.0.1:9222/session?id=guid-1";

fn broken(kind: UnansweredKind) -> SocketError {
    SocketError::new(kind, &SecretText::plain(ENDPOINT), "gone")
}

/// What the other side of a socket did and was told, shared with the test.
#[derive(Default)]
struct Told {
    /// The methods of the commands sent, in their order.
    sent: Vec<String>,
    /// What is received next, in turn.
    receives: VecDeque<Result<Received, UnansweredKind>>,
    /// The code the socket was closed with.
    closed: Option<u16>,
    /// The longest message each opening was told to read, and whether it
    /// may send a secret in cleartext.
    opened: Vec<(usize, bool)>,
}

/// A browser that speaks `BiDi` well enough for a run, but for what a test
/// asks of it.
#[derive(Clone, Default)]
struct Browser {
    told: Arc<Mutex<Told>>,
    /// Whether no socket opens.
    shut: bool,
    /// The method whose command cannot be sent.
    unsendable: Option<&'static str>,
    /// The method whose answer is this, in place of a reply.
    instead: Option<(&'static str, Result<Received, UnansweredKind>)>,
    /// The clock of a browser that is never silent: with nothing to answer,
    /// it gives a sign of life each ten seconds.
    talks: Option<StoppedClock>,
}

impl Browser {
    fn told<A>(&self, read: impl FnOnce(&mut Told) -> A) -> A {
        read(&mut self.told.lock().unwrap())
    }

    /// The reply to the command `sent`, none where the page is the slow
    /// one, which never loads.
    fn reply(sent: &Json) -> Option<Json> {
        let result = match sent["method"].as_str().unwrap() {
            "browsingContext.create" => json!({ "context": "C1" }),
            "browsingContext.navigate" if sent["params"]["url"] == "https://slow.example/" => {
                return None;
            }
            "script.callFunction" => json!({ "type": "success", "result": {
                "type": "string",
                "value": r#"{"width":10,"height":20,"elements":[]}"#,
            }}),
            "browsingContext.captureScreenshot" => {
                json!({ "data": encode_base64(&crate::page::SIGNATURE) })
            }
            _ => json!({}),
        };
        Some(json!({ "type": "success", "id": sent["id"], "result": result }))
    }
}

impl WebSockets for Browser {
    fn open(
        &self,
        handshake: Handshake,
    ) -> impl Future<Output = Result<Box<dyn DynWebSocket>, SocketError>> + Send {
        assert_eq!(handshake.url.expose().as_str(), ENDPOINT);
        self.told(|told| told.opened.push((handshake.most, handshake.cleartext)));
        let opened: Result<Box<dyn DynWebSocket>, SocketError> = if self.shut {
            Err(broken(UnansweredKind::Unconnected))
        } else {
            Ok(Box::new(self.clone()))
        };
        ready(opened)
    }
}

impl WebSocket for Browser {
    fn send(&mut self, frame: SecretText) -> impl Future<Output = Result<(), SocketError>> + Send {
        let sent: Json = serde_json::from_str(frame.expose().as_str()).unwrap();
        let method = sent["method"].as_str().unwrap().to_owned();
        let answer = match &self.instead {
            Some((instead, answer)) if *instead == method => Some(answer.clone()),
            _ => Self::reply(&sent).map(|reply| Ok(Received::Text(reply.to_string()))),
        };
        let unsendable = self.unsendable == Some(method.as_str());
        self.told(|told| {
            told.sent.push(method);
            // A sign of life and bytes come before each answer, and are
            // neither protocol's to read.
            told.receives.push_back(Ok(Received::Heard));
            told.receives.push_back(Ok(Received::Binary(vec![1])));
            told.receives.extend(answer);
        });
        ready(if unsendable {
            Err(broken(UnansweredKind::Broken))
        } else {
            Ok(())
        })
    }

    fn send_binary(&mut self, _: Vec<u8>) -> impl Future<Output = Result<(), SocketError>> + Send {
        ready(Err(broken(UnansweredKind::Unsendable)))
    }

    fn receive(&mut self) -> impl Future<Output = Result<Received, SocketError>> + Send {
        let next = self.told(|told| told.receives.pop_front()).or_else(|| {
            self.talks.as_ref()?.advance(Duration::from_secs(10));
            Some(Ok(Received::Heard))
        });
        async move {
            match next {
                Some(received) => received.map_err(broken),
                None => pending().await,
            }
        }
    }

    fn ping(&mut self) -> impl Future<Output = Result<bool, SocketError>> + Send {
        ready(Ok(false))
    }

    fn close(&mut self, code: u16) -> impl Future<Output = ()> + Send {
        self.told(|told| told.closed = Some(code));
        ready(())
    }
}

/// Every event of a run of `urls` against `browser`, the time it ended at
/// in milliseconds, and what its socket came to.
fn run(browser: &Browser, urls: &[&str]) -> (Vec<String>, i64, Option<UnansweredKind>) {
    run_by(browser, Plan::new(urls).unwrap())
}

/// The same, of `plan`.
fn run_by(browser: &Browser, plan: Plan) -> (Vec<String>, i64, Option<UnansweredKind>) {
    let clock = browser.talks.clone().unwrap_or_default();
    let timer = StoppedTimer::new(&clock);
    let many = plan.urls().len() > 1;
    let shots = Shots::new(plan, Protocol::Bidi);
    let mut driven = Driven::new(shots, ENDPOINT, browser, &clock, &timer);
    if many {
        driven = driven.cleartext_allowed();
    }
    let shown = format!("{driven:?}");
    assert!(shown.starts_with("Driven { shots: ") && shown.contains("connected: false"));
    assert!(!shown.contains("guid-1"));
    let mut events = Vec::new();
    while let Some(event) = timer.ran(driven.next()).unwrap() {
        assert!(events.len() < 16, "{events:?}");
        events.push(match event {
            Event::Page(page) => format!("page {} {}", page.index(), page.png().len()),
            Event::Unprepared(step) => {
                format!("unprepared {} {}", step.step(), step.reason().name())
            }
            Event::Failed(failed) => {
                format!("failed {} {}", failed.index(), failed.reason().name())
            }
        });
    }
    assert_eq!(timer.ran(driven.next()).unwrap(), None, "it stays over");
    let lost = driven.lost().map(SocketError::unanswered);
    (events, clock.now().as_millisecond(), lost)
}

const PAGE: [&str; 8] = [
    "session.new",
    "session.subscribe",
    "browsingContext.create",
    "browsingContext.setViewport",
    "browsingContext.navigate",
    "script.callFunction",
    "browsingContext.captureScreenshot",
    "browsingContext.close",
];

#[test]
fn a_run_is_carried_to_its_end_and_its_socket_closed() {
    let browser = Browser::default();
    let (events, ended, lost) = run(&browser, &["https://a.example/"]);
    assert_eq!(events, ["page 0 8"]);
    assert_eq!((ended, lost), (0, None));
    assert_eq!(browser.told(|told| told.sent.clone()), PAGE);
    assert_eq!(browser.told(|told| told.closed), Some(CLOSE));
    assert_eq!(
        browser.told(|told| told.opened.clone()),
        [(64 * 1024 * 1024, false)]
    );
}

#[test]
fn a_step_that_is_not_carried_out_is_handed_over_before_the_pages_it_fails() {
    let steps = vec![crate::Step::go("https://slow.example/").unwrap()];
    let plan = Plan::new(["https://a.example/"]).unwrap();
    let ran = run_by(&Browser::default(), plan.prepared_by(steps).unwrap());
    assert_eq!(ran.0, ["unprepared 0 timed_out", "failed 0 not_prepared"]);
}

#[test]
fn a_page_that_never_loads_fails_when_its_time_comes_and_the_run_goes_on() {
    let browser = Browser::default();
    let urls = ["https://slow.example/", "https://a.example/"];
    let (events, ended, lost) = run(&browser, &urls);
    assert_eq!(events, ["failed 0 timed_out", "page 1 8"]);
    assert_eq!((ended, lost), (30_000, None));
    let sent = browser.told(|told| told.sent.clone());
    assert_eq!(sent.len(), 12);
    assert_eq!(
        sent.last().map(String::as_str),
        Some("browsingContext.close")
    );
    assert_eq!(browser.told(|told| told.closed), Some(CLOSE));
    assert_eq!(
        browser.told(|told| told.opened.clone()),
        [(64 * 1024 * 1024, true)],
        "cleartext is allowed where the caller says so"
    );
}

#[test]
fn a_browser_that_never_stops_talking_does_not_hold_a_page_s_time_off() {
    let browser = Browser {
        talks: Some(StoppedClock::default()),
        ..Browser::default()
    };
    let (events, ended, lost) = run(&browser, &["https://slow.example/"]);
    assert_eq!(events, ["failed 0 timed_out"]);
    assert_eq!((ended, lost), (30_000, None));
}

#[test]
fn a_socket_that_does_not_open_fails_every_page_and_says_why() {
    let browser = Browser {
        shut: true,
        ..Browser::default()
    };
    let (events, ended, lost) = run(&browser, &["https://a.example/", "https://b.example/"]);
    assert_eq!(events, ["failed 0 closed", "failed 1 closed"]);
    assert_eq!((ended, lost), (0, Some(UnansweredKind::Unconnected)));
    assert_eq!(browser.told(|told| told.sent.clone()), Vec::<String>::new());
    assert_eq!(browser.told(|told| told.closed), None);
}

#[test]
fn a_socket_the_browser_closes_fails_every_page_left() {
    let browser = Browser {
        instead: Some(("script.callFunction", Ok(Received::Closed(Some(1001))))),
        ..Browser::default()
    };
    let (events, ended, lost) = run(&browser, &["https://a.example/", "https://b.example/"]);
    assert_eq!(events, ["failed 0 closed", "failed 1 closed"]);
    assert_eq!((ended, lost), (0, None));
    assert_eq!(browser.told(|told| told.sent.clone()), PAGE[..6]);
    assert_eq!(
        browser.told(|told| told.closed),
        None,
        "it is closed already"
    );
}

#[test]
fn a_socket_that_breaks_off_fails_every_page_left_and_says_why() {
    let receiving = Browser {
        instead: Some(("browsingContext.navigate", Err(UnansweredKind::Broken))),
        ..Browser::default()
    };
    let (events, _, lost) = run(&receiving, &["https://a.example/"]);
    assert_eq!(events, ["failed 0 closed"]);
    assert_eq!(lost, Some(UnansweredKind::Broken));
    assert_eq!(receiving.told(|told| told.sent.clone()), PAGE[..5]);

    let sending = Browser {
        unsendable: Some("session.new"),
        ..Browser::default()
    };
    let (events, _, lost) = run(&sending, &["https://a.example/", "https://b.example/"]);
    assert_eq!(events, ["failed 0 closed", "failed 1 closed"]);
    assert_eq!(lost, Some(UnansweredKind::Broken));
    assert_eq!(sending.told(|told| told.sent.clone()), PAGE[..1]);
}

#[test]
fn a_page_shot_before_the_socket_broke_is_still_handed_over() {
    let browser = Browser {
        instead: Some(("browsingContext.close", Err(UnansweredKind::Broken))),
        ..Browser::default()
    };
    let (events, _, lost) = run(&browser, &["https://a.example/", "https://b.example/"]);
    assert_eq!(events, ["page 0 8", "failed 1 closed"]);
    assert_eq!(lost, Some(UnansweredKind::Broken));
}

#[test]
fn a_socket_that_breaks_at_the_last_command_ends_a_run_that_lost_no_page() {
    let browser = Browser {
        unsendable: Some("browsingContext.close"),
        ..Browser::default()
    };
    let (events, ended, lost) = run(&browser, &["https://a.example/"]);
    assert_eq!(events, ["page 0 8"]);
    assert_eq!((ended, lost), (0, Some(UnansweredKind::Broken)));
    assert_eq!(browser.told(|told| told.closed), None);
}

#[test]
fn what_a_run_still_sends_goes_nowhere_once_its_socket_broke() {
    let browser = Browser {
        unsendable: Some("browsingContext.close"),
        ..Browser::default()
    };
    let (events, _, lost) = run(&browser, &["https://a.example/", "https://b.example/"]);
    assert_eq!(events, ["page 0 8", "failed 1 closed"]);
    assert_eq!(lost, Some(UnansweredKind::Broken));
    let sent = browser.told(|told| told.sent.clone());
    assert_eq!(sent, PAGE, "the next page's tab is not asked for");
}
