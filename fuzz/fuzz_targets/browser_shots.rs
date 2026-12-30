//! `lunarlight_browser::Shots` reads any frame, any close and any time
//! handed to it in any order without stopping the process, in both
//! protocols, and holds to what it promises whatever it was handed: every
//! frame it sends is one JSON object with a method and an id above the
//! last; while it goes on, each call ends with the wait its deadline
//! names; each page is handed over once, shot or failed, in the plan's
//! order; a page that was shot is within every bound, whatever the page
//! said of itself, its marked texts too; no page is shot after a step before
//! them failed; nothing it shows holds an address's query or the value of a
//! field; and once it is over it does nothing more.
//!
//! The same run carried by `Driven` over a socket that receives the same
//! frames ends within its time, opens the browser's endpoint alone and
//! sends only such frames.
//!
//! A step may answer the command the run sent last as a browser would,
//! with the fuzzer's measures and captures, so the run goes past its
//! first command. The limits are small, so every bound is reached.

#![no_main]

#[path = "socket_heard.rs"]
mod heard;

use std::collections::{BTreeSet, VecDeque};
use std::future::ready;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_browser::{
    ACT, CLOSE, Driven, Effect, Event, FIND, HIGHLIGHT, Limits, MOST_SIDE, Page, Place, Plan,
    Protocol, Rect, Shots, Step as Prepared, is_name,
};
use lunarlight_clock::Timer as _;
use lunarlight_http::HttpError;
use lunarlight_port::{Raced, first};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::{DynWebSocket, Handshake, Received, WebSocket, WebSockets};
use lunarlight_testkit::{StoppedClock, StoppedTimer};
use lunarlight_textmark::mark;
use serde_json::{Value as Json, json};

/// Where the browser of a driven run listens.
const ENDPOINT: &str = "ws://127.0.0.1:9222/devtools/browser/fuzz";

/// The eight bytes a PNG begins with, in base64.
const PNG: &str = "iVBORw0KGgo=";

/// The id and the method of the command `frame` is, which every frame a
/// run sends is.
fn command(frame: &str) -> (u64, Json) {
    let sent: Json = serde_json::from_str(frame).unwrap();
    assert!(sent["method"].is_string() && sent["params"].is_object());
    (sent["id"].as_u64().unwrap(), sent)
}

/// What the socket of a driven run receives, in turn.
#[derive(Clone, Default)]
struct Heard(Arc<Mutex<VecDeque<Received>>>);

impl WebSockets for Heard {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, HttpError> {
        assert_eq!(handshake.url.expose().as_str(), ENDPOINT);
        ready(()).await;
        Ok(Box::new(self.clone()))
    }
}

impl WebSocket for Heard {
    async fn send(&mut self, frame: SecretText) -> Result<(), HttpError> {
        command(&frame.expose());
        ready(()).await;
        Ok(())
    }

    async fn send_binary(&mut self, _: Vec<u8>) -> Result<(), HttpError> {
        panic!("a run sends text alone")
    }

    async fn receive(&mut self) -> Result<Received, HttpError> {
        heard::next(&self.0).await
    }

    async fn ping(&mut self) -> Result<bool, HttpError> {
        ready(Ok(false)).await
    }

    async fn close(&mut self, code: u16) {
        assert_eq!(code, CLOSE);
        ready(()).await;
    }
}

/// A run of `plan` carried by a driver over a socket that receives
/// `heard`, for a day of fake time at most: each page is handed over
/// once.
fn driven(plan: Plan, protocol: Protocol, heard: VecDeque<Received>) {
    let pages = plan.urls().len();
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let sockets = Heard(Arc::new(Mutex::new(heard)));
    let shots = Shots::new(plan, protocol);
    let mut driven = Driven::new(shots, ENDPOINT, sockets, &clock, &timer);
    let run = async {
        let mut handed = 0;
        while let Some(event) = driven.next().await {
            handed += usize::from(!matches!(event, Event::Unprepared(_)));
        }
        assert_eq!(handed, pages);
        assert!(driven.next().await.is_none());
    };
    let day = timer.sleep(Duration::from_secs(24 * 60 * 60));
    assert_eq!(
        timer.ran(first(run, day)),
        Ok(Raced::One(())),
        "a run ends within its day"
    );
}

/// What a page says of itself, the fuzzer's.
#[derive(Debug, Clone, Arbitrary)]
struct Measure {
    width: u32,
    height: u32,
    /// A name of a few, so that two are the same now and then, or any
    /// text; and a box.
    elements: Vec<(Result<u8, String>, i32, i32, u32, u32)>,
    /// A name to be marked by, or any text in a marker's place; the number of
    /// a place; a box; whether it is seen, and whole.
    texts: Vec<(Result<String, String>, u8, (i32, i32, u32, u32), bool, bool)>,
    frames: u8,
    /// What a step comes to, by its number.
    act: u8,
}

impl Measure {
    /// What the function `script` of the crate's writes.
    fn wrote(&self, script: &str) -> String {
        match script {
            FIND => self.found(),
            HIGHLIGHT => "done".to_owned(),
            ACT => ["done", "absent", "unfit"][usize::from(self.act % 3)].to_owned(),
            _ => self.text(),
        }
    }

    fn found(&self) -> String {
        let texts = self.texts.iter().map(|(name, place, at, seen, whole)| {
            let marker = match name {
                Ok(name) => mark("", name).unwrap_or_default(),
                Err(text) => text.clone(),
            };
            let place = Place::ALL[usize::from(*place) % Place::ALL.len()].name();
            json!([marker, place, at.0, at.1, at.2, at.3, seen, whole])
        });
        json!({ "texts": texts.collect::<Vec<Json>>(), "frames": self.frames }).to_string()
    }

    fn text(&self) -> String {
        let elements: Vec<Json> = self
            .elements
            .iter()
            .map(|(name, x, y, width, height)| {
                let name = match name {
                    Ok(number) => format!("part-{}", number % 8),
                    Err(text) => text.clone(),
                };
                json!([name, x, y, width, height])
            })
            .collect();
        json!({ "width": self.width, "height": self.height, "elements": elements }).to_string()
    }
}

#[derive(Debug, Arbitrary)]
enum Step {
    Start,
    Frame(String),
    /// The command the run sent last, answered as a browser answers it:
    /// with this measure where it measures, and a PNG where it captures
    /// unless the capture is the fuzzer's.
    Answered(Measure, Option<String>),
    /// The page the run went to, loaded.
    Loaded,
    /// The tab gone.
    Gone,
    Closed,
    Tick,
}

#[derive(Debug, Arbitrary)]
struct Input {
    bidi: bool,
    pages: u8,
    bytes: u16,
    depth: u8,
    most_elements: u8,
    /// How many marked texts of a page are shot, and the margin around each,
    /// where they are looked for.
    texts: Option<(u8, u16)>,
    /// Whether the run signs in first.
    signs_in: bool,
    settle: u16,
    within: u16,
    steps: Vec<(u16, Step)>,
}

/// The reply a browser gives the command `sent`.
fn answered(bidi: bool, sent: &Json, measure: &Measure, capture: Option<&str>) -> String {
    let script = sent["params"]["functionDeclaration"].as_str();
    let wrote = json!({ "type": "string", "value": measure.wrote(script.unwrap_or_default()) });
    let result = match sent["method"].as_str().unwrap_or_default() {
        "Target.createTarget" => json!({ "targetId": "T" }),
        "Target.attachToTarget" => json!({ "sessionId": "S" }),
        "Page.navigate" => json!({ "frameId": "F", "loaderId": "L" }),
        "Page.createIsolatedWorld" => json!({ "executionContextId": 1 }),
        "Runtime.callFunctionOn" => json!({ "result": wrote }),
        "script.callFunction" => json!({ "type": "success", "result": wrote }),
        "browsingContext.create" => json!({ "context": "C" }),
        "Page.captureScreenshot" | "browsingContext.captureScreenshot" => {
            json!({ "data": capture.unwrap_or(PNG) })
        }
        _ => json!({}),
    };
    let mut reply = json!({ "type": "success", "id": sent["id"], "result": result });
    // The DevTools Protocol reads no `type`, and names the tab's session
    // where the command did.
    if !bidi && sent["sessionId"].is_string() {
        reply["sessionId"] = sent["sessionId"].clone();
    }
    reply.to_string()
}

/// A page that was shot is within every bound a run holds one to.
fn within_bounds(page: &Page, most: usize, most_texts: Option<usize>) {
    assert_eq!(page.passed_over().is_some(), most_texts.is_some());
    assert!(page.texts().len() <= most_texts.unwrap_or_default());
    for text in page.texts() {
        assert!((1..=4096).contains(&text.name().len()));
        if let Ok(png) = text.shot() {
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
            let (rect, around) = (text.rect(), text.around());
            assert!(around.x >= 0 && around.x <= rect.x && around.y >= 0 && around.y <= rect.y);
            let right = |rect: Rect| rect.x.unsigned_abs() + rect.width;
            let bottom = |rect: Rect| rect.y.unsigned_abs() + rect.height;
            assert!(rect.width > 0 && right(rect) <= right(around));
            assert!(rect.height > 0 && bottom(rect) <= bottom(around));
            assert!(right(around) <= u64::from(page.width()));
            assert!(bottom(around) <= u64::from(page.height()));
        }
    }
    assert!((1..=MOST_SIDE).contains(&page.width()));
    assert!((1..=MOST_SIDE).contains(&page.height()));
    assert!(page.png().starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(page.elements().len() <= most);
    let mut names = BTreeSet::new();
    for element in page.elements() {
        assert!(is_name(element.name()));
        assert!(names.insert(element.name()), "a name is one element's");
        let rect = element.rect();
        if let Ok(png) = element.shot() {
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
            assert!(rect.x >= 0 && rect.y >= 0 && rect.width > 0 && rect.height > 0);
            let right = rect.x.unsigned_abs() + rect.width;
            let bottom = rect.y.unsigned_abs() + rect.height;
            assert!(right <= u64::from(page.width()) && bottom <= u64::from(page.height()));
        }
    }
}

fuzz_target!(|input: Input| {
    let pages = usize::from(input.pages % 3) + 1;
    let urls = (0..pages).map(|page| format!("https://app.example/{page}?token=fuzz-token"));
    // Below the depth serde_json reads, which a frame is read back with.
    let limits = Limits::default()
        .bytes(usize::from(input.bytes).max(1024))
        .depth(usize::from(input.depth % 100));
    let most = usize::from(input.most_elements % 8);
    let plan = Plan::new(urls)
        .unwrap()
        .limits(limits)
        .most_elements(most)
        .settle(Duration::from_millis(u64::from(input.settle)))
        .within(Duration::from_millis(u64::from(input.within)));
    let most_texts = input.texts.map(|(most, _)| usize::from(most % 8));
    let plan = match input.texts {
        Some((_, margin)) => {
            let plan = plan.texts(u32::from(margin) % 1025).unwrap();
            plan.most_texts(most_texts.unwrap_or_default())
        }
        None => plan,
    };
    let signs_in = vec![
        Prepared::go("https://app.example/in?token=fuzz-token").unwrap(),
        Prepared::fill("#word", Secret::new("fuzz-secret")).unwrap(),
        Prepared::click("button").unwrap(),
        Prepared::wait_for("h1").unwrap(),
    ];
    let steps = if input.signs_in { signs_in } else { Vec::new() };
    let plan = plan.prepared_by(steps).unwrap();
    let protocol = if input.bidi {
        Protocol::Bidi
    } else {
        Protocol::Cdp
    };
    let heard = input
        .steps
        .iter()
        .filter_map(|(_, step)| match step {
            Step::Frame(frame) => Some(Received::Text(frame.clone())),
            Step::Closed => Some(Received::Closed(None)),
            Step::Tick => Some(Received::Heard),
            Step::Gone => Some(Received::Binary(Vec::new())),
            _ => None,
        })
        .collect();
    driven(plan.clone(), protocol, heard);

    let mut shots = Shots::new(plan, protocol);
    let mut now = Timestamp::UNIX_EPOCH;
    let (mut last, mut sent, mut handed, mut over) = (0, Json::Null, 0, false);
    let mut unprepared = false;
    for (passed, step) in input.steps {
        now = now
            .checked_add(Duration::from_millis(u64::from(passed)))
            .unwrap_or(now);
        let effects = match step {
            Step::Start => shots.start(now),
            Step::Frame(frame) => shots.received(now, &frame),
            Step::Answered(measure, capture) => {
                let frame = answered(input.bidi, &sent, &measure, capture.as_deref());
                shots.received(now, &frame)
            }
            Step::Loaded => {
                let event = json!({
                    "method": "Page.lifecycleEvent",
                    "params": { "loaderId": "L", "name": "load" },
                    "sessionId": "S",
                });
                shots.received(now, &event.to_string())
            }
            Step::Gone => {
                let event = if input.bidi {
                    json!({
                        "type": "event",
                        "method": "browsingContext.contextDestroyed",
                        "params": { "context": "C" },
                    })
                } else {
                    json!({ "method": "Inspector.targetCrashed", "sessionId": "S" })
                };
                shots.received(now, &event.to_string())
            }
            Step::Closed => shots.closed(),
            Step::Tick => shots.tick(now),
        };
        assert!(
            !over || effects.is_empty(),
            "a run that is over does nothing"
        );
        let shown = format!("{shots:?} {effects:?}");
        assert!(!shown.contains("fuzz-token") && !shown.contains("fuzz-secret"));
        let ends = shots.deadline().map(Effect::Wait);
        let waits = effects
            .last()
            .filter(|last| matches!(last, Effect::Wait(_)));
        assert_eq!(waits, ends.as_ref(), "a call ends with the wait");
        for effect in &effects {
            assert!(!over, "nothing follows the end");
            match effect {
                Effect::Send(frame) => {
                    let (id, command) = command(frame.as_str());
                    assert!(id > last, "each command takes the next id");
                    (last, sent) = (id, command);
                }
                Effect::Page(page) => {
                    assert_eq!(page.index(), handed, "each page once, in order");
                    assert!(!unprepared, "no page is shot after a step failed");
                    within_bounds(page, most, most_texts);
                    handed += 1;
                }
                Effect::Failed(failed) => {
                    assert_eq!(failed.index(), handed, "each page once, in order");
                    assert!(failed.url().as_str().ends_with("?token=fuzz-token"));
                    handed += 1;
                }
                Effect::Unprepared(step) => {
                    assert!(input.signs_in && handed == 0 && !unprepared && step.step() < 4);
                    unprepared = true;
                }
                Effect::Done => {
                    assert_eq!(handed, pages, "every page was handed over");
                    over = true;
                }
                _ => {}
            }
        }
    }
});
