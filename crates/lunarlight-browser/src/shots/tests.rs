use std::collections::VecDeque;

use lunarlight_encoding::encode_base64;
use lunarlight_secret::Secret;
use lunarlight_textmark::mark;
use serde_json::{Value as Json, json};

use super::*;
use crate::page::SIGNATURE;
use crate::plan::Rect;
use crate::scripts::HOSTS;
use crate::{Page, Skipped};

fn at(millis: i64) -> Timestamp {
    Timestamp::from_millisecond(millis).unwrap()
}

fn shots() -> Shots {
    let plan = Plan::new(["https://a.example/x?token=t-1"]).unwrap();
    Shots::new(plan, Protocol::Bidi)
}

#[test]
fn a_run_does_nothing_before_it_starts_and_waits_once_it_has() {
    let mut run = shots();
    assert_eq!(run.deadline(), None);
    assert_eq!(run.most_bytes(), 64 * 1024 * 1024);
    assert_eq!(run.plan().urls().len(), 1);
    assert_eq!(run.tick(at(5)), Vec::<Effect>::new());
    assert_eq!(run.received(at(5), "{}"), Vec::<Effect>::new());
    let started = run.start(at(100));
    assert_eq!(started.len(), 2);
    assert_eq!(started.last(), Some(&Effect::Wait(at(30_100))));
    assert_eq!(run.deadline(), Some(at(30_100)));
    assert_eq!(run.start(at(200)), [Effect::Wait(at(30_100))]);
    assert_eq!(run.tick(at(30_099)), [Effect::Wait(at(30_100))]);
}

#[test]
fn a_run_shows_no_query_and_a_failure_says_which_page() {
    let mut run = shots();
    let effects = run.start(at(0));
    let debug = format!("{run:?} {effects:?}");
    assert!(!debug.contains("t-1"), "{debug}");
    let ended = run.closed();
    let [Effect::Failed(failed), Effect::Done] = ended.as_slice() else {
        unreachable!("{ended:?}")
    };
    assert_eq!(failed.index(), 0);
    assert_eq!(failed.url().as_str(), "https://a.example/x?token=t-1");
    assert_eq!(failed.reason(), Reason::Closed);
    assert_eq!(run.deadline(), None);
    assert_eq!(run.closed(), Vec::<Effect>::new());
    assert!(!format!("{ended:?}").contains("t-1"));
}

/// What a pretended page answers a function of the crate's with: a text, or
/// none where the browser refuses the call.
type Said<'a> = &'a mut dyn FnMut(&str, &[Json]) -> Option<String>;

/// A browser that carries out every command it is sent, and answers with a
/// capture that is told from every other by its number.
struct Browser {
    protocol: Protocol,
    now: i64,
    captures: usize,
    /// The methods it was sent, and where of each capture.
    sent: Vec<String>,
    /// Whether it says which shadow roots are closed.
    tells: bool,
    /// The function that is called in the world made last.
    script: String,
}

impl Browser {
    fn new(protocol: Protocol) -> Self {
        Self {
            protocol,
            now: 0,
            captures: 0,
            sent: Vec::new(),
            tells: true,
            script: String::new(),
        }
    }

    fn reply(&self, id: &Json, result: &Json) -> String {
        match self.protocol {
            Protocol::Cdp => json!({ "id": id, "result": result }),
            Protocol::Bidi => json!({ "type": "success", "id": id, "result": result }),
        }
        .to_string()
    }

    fn refuse(&self, id: &Json) -> String {
        match self.protocol {
            Protocol::Cdp => json!({ "id": id, "error": { "code": -32000 } }),
            Protocol::Bidi => json!({ "type": "error", "id": id, "error": "no such frame" }),
        }
        .to_string()
    }

    /// What it answers the frame `sent` with.
    fn answer(&mut self, sent: &str, page: Said<'_>) -> Vec<String> {
        let sent: Json = serde_json::from_str(sent).unwrap();
        let (id, params) = (&sent["id"], &sent["params"]);
        let method = sent["method"].as_str().unwrap();
        self.sent.push(method.to_owned());
        let result = match method {
            "Target.createTarget" => json!({ "targetId": "T" }),
            "Target.attachToTarget" => json!({ "sessionId": "S" }),
            "browsingContext.create" => json!({ "context": "C" }),
            "Page.navigate" => {
                self.sent.push(params["url"].as_str().unwrap().to_owned());
                let loaded = json!({ "method": "Page.lifecycleEvent", "sessionId": "S",
                    "params": { "loaderId": "L", "name": "load" } });
                let begun = self.reply(id, &json!({ "frameId": "F", "loaderId": "L" }));
                return vec![begun, loaded.to_string()];
            }
            "browsingContext.navigate" => {
                self.sent.push(params["url"].as_str().unwrap().to_owned());
                json!({})
            }
            "Page.createIsolatedWorld" => json!({ "executionContextId": 7 }),
            "DOMSnapshot.captureSnapshot" => {
                if !self.tells {
                    return vec![self.refuse(id)];
                }
                let roots =
                    |value: Json| json!({ "nodes": { "shadowRootType": { "value": value } } });
                json!({ "strings": ["open", "closed"],
                    "documents": [roots(json!([1, 0, 1])), roots(json!([1])), { "nodes": {} }] })
            }
            "Runtime.callFunctionOn" | "script.callFunction" => {
                script(params["functionDeclaration"].as_str().unwrap())
                    .clone_into(&mut self.script);
                if self.script == "hosts" {
                    if !self.tells {
                        return vec![self.refuse(id)];
                    }
                    let host = |mode: &str| {
                        json!({ "type": "node",
                        "value": { "shadowRoot": { "type": "node", "value": { "mode": mode } } } })
                    };
                    let bare = json!({ "type": "node", "value": { "shadowRoot": null } });
                    let hosts = json!([
                        host("closed"),
                        bare,
                        host("open"),
                        host("closed"),
                        host("closed")
                    ]);
                    let result =
                        json!({ "type": "success", "result": { "type": "array", "value": hosts } });
                    return vec![self.reply(id, &result)];
                }
                let arguments: Vec<Json> = params["arguments"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|argument| argument["value"].clone())
                    .collect();
                let Some(said) = page(&self.script, &arguments) else {
                    return vec![self.refuse(id)];
                };
                self.sent.push(self.script.clone());
                let said = json!({ "type": "string", "value": said });
                match self.protocol {
                    Protocol::Cdp => json!({ "result": said }),
                    Protocol::Bidi => json!({ "type": "success", "result": said }),
                }
            }
            "Page.captureScreenshot" | "browsingContext.captureScreenshot" => {
                self.captures = self.captures.saturating_add(1);
                let clip = &params["clip"];
                let clip = ["x", "y", "width", "height"].map(|side| clip[side].to_string());
                self.sent.push(clip.join(" "));
                let mut png = SIGNATURE.to_vec();
                png.push(u8::try_from(self.captures).unwrap());
                json!({ "data": encode_base64(&png) })
            }
            _ => json!({}),
        };
        vec![self.reply(id, &result)]
    }

    /// `shots` carried to its end, what it handed over in its order.
    fn carry(&mut self, shots: &mut Shots, page: Said<'_>) -> Vec<Effect> {
        let mut handed = Vec::new();
        let mut effects: VecDeque<Effect> = shots.start(at(self.now)).into();
        let mut frames = VecDeque::new();
        // More than any run here needs, so that one that never ends fails.
        for _ in 0..5_000 {
            while let Some(effect) = effects.pop_front() {
                match effect {
                    Effect::Send(frame) => frames.extend(self.answer(frame.as_str(), page)),
                    Effect::Wait(_) => {}
                    Effect::Done => return handed,
                    other => handed.push(other),
                }
            }
            if let Some(frame) = frames.pop_front() {
                self.now = self.now.saturating_add(1);
                effects.extend(shots.received(at(self.now), &frame));
            } else {
                self.now = shots.deadline().unwrap().as_millisecond();
                effects.extend(shots.tick(at(self.now)));
            }
        }
        panic!("the run never ends: {handed:?}")
    }
}

/// Which function of the crate's `text` is.
fn script(text: &str) -> &'static str {
    let all = [
        (SCRIPT, "measure"),
        (FIND, "find"),
        (HIGHLIGHT, "draw"),
        (ACT, "act"),
        (HOSTS, "hosts"),
    ];
    all.into_iter()
        .find(|(script, _)| *script == text)
        .unwrap()
        .1
}

fn marker(name: &str) -> String {
    let both = mark("", name).unwrap();
    both[..both.rfind('\u{200C}').unwrap()].to_owned()
}

/// What a page 800 by 600 with no marked element and these texts answers.
fn page_with(texts: &Json) -> impl FnMut(&str, &[Json]) -> Option<String> + use<> {
    let texts = json!({ "texts": texts, "frames": 1 }).to_string();
    move |script, _| {
        Some(match script {
            "measure" => r#"{"width":800,"height":600,"elements":[["hero",0,0,80,40]]}"#.to_owned(),
            "find" => texts.clone(),
            _ => "done".to_owned(),
        })
    }
}

fn plan() -> Plan {
    Plan::new(["https://a.example/one", "https://a.example/two"]).unwrap()
}

#[test]
fn each_text_that_is_seen_is_shot_with_a_box_around_it() {
    let texts = json!([
        [marker("a.title"), "text", 100, 100, 50, 20, true, true],
        [marker("a.gone"), "text", 0, 0, 0, 0, false, true],
        [marker("a.go"), "value", 300, 200, 40, 20, true, false],
    ]);
    for protocol in Protocol::ALL {
        let mut browser = Browser::new(protocol);
        let plan = Plan::new(["https://a.example/"])
            .unwrap()
            .texts(10)
            .unwrap();
        let mut shots = Shots::new(plan, protocol);
        let mut drawn = Vec::new();
        let mut answers = page_with(&texts);
        let handed = browser.carry(&mut shots, &mut |script, arguments| {
            if script == "draw" {
                drawn.push(json!(arguments));
            }
            if script == "find" {
                assert_eq!(arguments, [json!(256)]);
            }
            answers(script, arguments)
        });
        let [Effect::Page(page)] = handed.as_slice() else {
            panic!("{handed:?}")
        };
        assert_eq!(
            drawn,
            [json!([100, 100, 50, 20]), json!([300, 200, 40, 20])]
        );
        let names: Vec<_> = page.texts().iter().map(crate::Text::name).collect();
        assert_eq!(names, ["a.title", "a.gone", "a.go"]);
        // The page, its element and then the two texts that are seen.
        let last = |png: Result<&[u8], Skipped>| png.map(|png| png[8]);
        assert_eq!(page.png()[8], 1);
        assert_eq!(last(page.elements()[0].shot()), Ok(2));
        let shot: Vec<_> = page.texts().iter().map(|text| last(text.shot())).collect();
        assert_eq!(shot, [Ok(3), Err(Skipped::Hidden), Ok(4)]);
        let around = Rect {
            x: 90,
            y: 90,
            width: 70,
            height: 40,
        };
        assert_eq!(page.texts()[0].around(), around);
        assert!(
            browser.sent.contains(&"90 90 70 40".to_owned()),
            "{:?}",
            browser.sent
        );
        let passed = page.passed_over().unwrap();
        assert_eq!(
            (passed.frames, passed.closed_roots),
            (1, Some(3)),
            "{protocol:?}"
        );
    }
}

#[test]
fn a_browser_that_does_not_say_what_is_closed_is_one_that_does_not_say() {
    for protocol in Protocol::ALL {
        let mut browser = Browser::new(protocol);
        browser.tells = false;
        let mut shots = Shots::new(plan().most_texts(3), protocol);
        let handed = browser.carry(&mut shots, &mut page_with(&json!([])));
        let [Effect::Page(one), Effect::Page(_)] = handed.as_slice() else {
            panic!("{handed:?}")
        };
        assert_eq!(one.passed_over().unwrap().closed_roots, None);
        assert_eq!(one.texts(), []);
    }
}

#[test]
fn a_page_is_not_asked_for_texts_nobody_looks_for() {
    let mut browser = Browser::new(Protocol::Cdp);
    let mut shots = Shots::new(plan(), Protocol::Cdp);
    let handed = browser.carry(&mut shots, &mut page_with(&json!([])));
    assert!(!browser.sent.contains(&"find".to_owned()));
    let passed = handed.iter().filter_map(|effect| match effect {
        Effect::Page(page) => Some(page),
        _ => None,
    });
    assert_eq!(
        passed.map(Page::passed_over).collect::<Vec<_>>(),
        [None, None]
    );
}

#[test]
fn a_page_whose_texts_cannot_be_read_fails_and_the_next_is_shot() {
    let mut finds = 0;
    let mut answers = page_with(&json!([]));
    let mut browser = Browser::new(Protocol::Bidi);
    let mut shots = Shots::new(plan().texts(0).unwrap(), Protocol::Bidi);
    let handed = browser.carry(&mut shots, &mut |script, arguments| {
        if script == "find" {
            finds += 1;
            if finds == 1 {
                return Some("[]".to_owned());
            }
        }
        answers(script, arguments)
    });
    let [Effect::Failed(failed), Effect::Page(page)] = handed.as_slice() else {
        panic!("{handed:?}")
    };
    assert_eq!((failed.index(), failed.reason()), (0, Reason::BadMeasure));
    assert_eq!(page.index(), 1);
}

fn sign_in() -> Vec<Step> {
    vec![
        Step::go("https://a.example/in").unwrap(),
        Step::fill("#word", Secret::new("hunter2")).unwrap(),
        Step::click("#go").unwrap(),
        Step::wait_at("https://A.example/home?x=1").unwrap(),
        Step::wait_for("h1").unwrap(),
    ]
}

#[test]
fn the_steps_are_done_once_in_a_tab_of_their_own_before_the_pages() {
    for protocol in Protocol::ALL {
        let mut browser = Browser::new(protocol);
        let mut shots = Shots::new(plan().prepared_by(sign_in()).unwrap(), protocol);
        let mut acts = Vec::new();
        let mut answers = page_with(&json!([]));
        let handed = browser.carry(&mut shots, &mut |script, arguments| {
            if script == "act" {
                acts.push(json!(arguments));
                // The field is there the third time it is asked for, and the
                // first of the two times before it the page has no document.
                match acts.len() {
                    1 => return None,
                    2 => return Some("absent".to_owned()),
                    _ => {}
                }
            }
            answers(script, arguments)
        });
        let fill = json!(["fill", "#word", "hunter2", "https://a.example"]);
        assert_eq!(
            acts,
            [
                fill.clone(),
                fill.clone(),
                fill,
                json!(["click", "#go", "", "https://a.example"]),
                json!(["address", "", "https://a.example/home", "https://a.example"]),
                json!(["wait", "h1", "", "https://a.example"]),
            ]
        );
        assert!(
            matches!(handed.as_slice(), [Effect::Page(_), Effect::Page(_)]),
            "{handed:?}"
        );
        let gone: Vec<_> = browser
            .sent
            .iter()
            .filter(|sent| sent.starts_with("https"))
            .collect();
        assert_eq!(
            gone,
            [
                "https://a.example/in",
                "https://a.example/one",
                "https://a.example/two"
            ]
        );
        let opened = |sent: &&String| {
            matches!(
                sent.as_str(),
                "Target.createTarget" | "browsingContext.create"
            )
        };
        assert_eq!(browser.sent.iter().filter(opened).count(), 3);
        // Twice a tenth of a second was waited, and nothing else was.
        assert!((200..300).contains(&browser.now), "{}", browser.now);
    }
}

#[test]
fn a_step_that_is_not_carried_out_ends_the_run() {
    let ended = |answer: Option<&str>| {
        let mut browser = Browser::new(Protocol::Cdp);
        let mut shots = Shots::new(plan().prepared_by(sign_in()).unwrap(), Protocol::Cdp);
        let handed = browser.carry(&mut shots, &mut |_, arguments| {
            let done = arguments[0] != json!("click");
            if done {
                Some("done".to_owned())
            } else {
                answer.map(str::to_owned)
            }
        });
        assert_eq!(shots.deadline(), None);
        let [
            Effect::Unprepared(step),
            Effect::Failed(one),
            Effect::Failed(two),
        ] = handed.as_slice()
        else {
            panic!("{handed:?}")
        };
        assert_eq!((one.index(), two.index()), (0, 1));
        assert_eq!(
            (one.reason(), two.reason()),
            (Reason::NotPrepared, Reason::NotPrepared)
        );
        assert_eq!(browser.sent.last().unwrap(), "Target.closeTarget");
        (step.step(), step.reason(), browser.now)
    };
    let (step, reason, _) = ended(Some("unfit"));
    assert_eq!((step, reason), (2, Reason::Unfit));
    assert_eq!(ended(Some("elsewhere")), (2, Reason::Elsewhere, 30_000));
    // What never comes is waited for as long as a page is.
    for never in [Some("absent"), None] {
        assert_eq!(ended(never), (2, Reason::TimedOut, 30_000));
    }
}

#[test]
fn a_run_and_its_frames_show_no_value_of_a_field() {
    for protocol in Protocol::ALL {
        let mut shots = Shots::new(plan().prepared_by(sign_in()).unwrap(), protocol);
        let mut browser = Browser::new(protocol);
        let mut effects: VecDeque<Effect> = shots.start(at(0)).into();
        let mut answers = page_with(&json!([]));
        let mut filled = false;
        while let Some(effect) = effects.pop_front() {
            let Effect::Send(frame) = effect else {
                continue;
            };
            filled |= frame.as_str().contains("hunter2");
            for answer in browser.answer(frame.as_str(), &mut answers) {
                effects.extend(shots.received(at(1), &answer));
                let shown = format!("{shots:?} {effects:?}");
                assert!(!shown.contains("hunter2"), "{shown}");
            }
        }
        assert!(filled);
    }
}

#[test]
fn a_plan_takes_steps_that_begin_somewhere_and_end_by_waiting() {
    let (go, click) = (
        || Step::go("https://a.example/").unwrap(),
        || Step::click("a").unwrap(),
    );
    let refused = |steps| plan().prepared_by(steps).unwrap_err().reason();
    assert_eq!(refused(vec![click(), go()]), Reason::BadSteps);
    assert_eq!(refused(vec![go(), click()]), Reason::BadSteps);
    assert!(plan().prepared_by(vec![go(); 64]).is_ok());
    assert_eq!(refused(vec![go(); 65]), Reason::BadSteps);
    assert!(plan().prepared_by(Vec::new()).is_ok());
    assert!(plan().texts(1024).is_ok());
    assert_eq!(plan().texts(1025).unwrap_err().reason(), Reason::BadMargin);
    // Either of the two leaves what the other said.
    let both = plan().texts(7).unwrap().most_texts(9).texts.unwrap();
    assert_eq!((both.margin, both.most), (7, 9));
    let both = plan().most_texts(9).texts(7).unwrap().texts.unwrap();
    assert_eq!((both.margin, both.most), (7, 9));
    assert_eq!(plan().most_texts(9).texts.unwrap().margin, 48);
}

#[test]
fn a_value_bound_to_its_hosts_is_filled_in_nowhere_else() {
    let steps = |url: &str, then: Option<&str>| {
        let bound = Secret::new("hunter2").only_to(["id.example"]).unwrap();
        let mut steps = vec![Step::go(url).unwrap()];
        steps.extend(then.map(|url| Step::wait_at(url).unwrap()));
        steps.push(Step::click("a").unwrap());
        steps.push(Step::fill("#word", bound).unwrap());
        steps.push(Step::wait_for("h1").unwrap());
        plan()
            .prepared_by(steps)
            .map_err(|refused| refused.reason())
            .err()
    };
    assert_eq!(steps("https://id.example/in", None), None);
    assert_eq!(
        steps("https://a.example/", Some("https://id.example/in")),
        None
    );
    for (url, then) in [
        ("https://a.example/", None),
        ("https://id.example/", Some("https://a.example/")),
        ("http://id.example/", None),
    ] {
        assert_eq!(steps(url, then), Some(Reason::Misdirected), "{url}");
    }
}

#[test]
fn a_value_is_for_the_origin_the_steps_last_went_to_or_waited_at() {
    let steps = vec![
        Step::go("https://a.example:8443/in?token=t-1").unwrap(),
        Step::fill("#mail", Secret::new("m")).unwrap(),
        Step::wait_at("https://id.example/login").unwrap(),
        Step::click("b").unwrap(),
        Step::fill("#word", Secret::new("w")).unwrap(),
        Step::wait_for("h1").unwrap(),
    ];
    let mut shots = Shots::new(plan().prepared_by(steps).unwrap(), Protocol::Bidi);
    let mut origins = Vec::new();
    let mut answers = page_with(&json!([]));
    Browser::new(Protocol::Bidi).carry(&mut shots, &mut |script, arguments| {
        if script == "act" && arguments[0] == json!("fill") {
            origins.push(arguments[3].clone());
        }
        answers(script, arguments)
    });
    assert_eq!(
        origins,
        [json!("https://a.example:8443"), json!("https://id.example")]
    );
}
