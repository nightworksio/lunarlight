//! The shared vectors of `vectors/browser/`, run through this crate.
//!
//! They hold how a command of each protocol is written, how a frame of
//! each is read, and whole runs of the shots, scripted: what a run is
//! handed, step by step, and what it answers to each step. The runs are
//! written by hand from the published protocols, and are not recorded
//! from a browser.
//!
//! # The shapes
//!
//! A case's kind is the directories its path begins with.
//!
//! - `cdp/command/` and `bidi/command/`: `input` is `{ "id", "method",
//!   "params" }`, the params a JSON object whose keys are in the order of
//!   their bytes, and for `cdp/command/` it may have `session`. `expect`
//!   is `{ "ok": { "frame" } }`, the frame as the text that is sent.
//! - `cdp/message/` and `bidi/message/`: `input` is `{ "frame" }`, a text
//!   frame as text, and may have `limits`, `{ "bytes", "depth" }`, 64 MiB
//!   and 64 where absent. `expect` is `{ "ok": <message> }` or `{ "error":
//!   <kind>, "at": <byte> }`. A message is an object with one key:
//!   `reply`, `{ "id", "session", "result" }`; `failure`, `{ "id",
//!   "session", "code" }`; or `event`, `{ "method", "session", "params" }`.
//!   A session, a failure's id and its code, and an event's params are
//!   `null` where the frame has none, and a result and params are the
//!   JSON the frame holds.
//! - `cdp/press/`: `input` is `{ "id", "key" }`, a key as it is named with
//!   its modifiers, and may have `session`. `expect` is `{ "ok": { "frames"
//!   } }`, the two texts that press it and let go, or `{ "ok": null }`
//!   where it is the name of no key.
//! - `cdp/compose/`: `input` is `{ "id", "text" }`, and may have `session`.
//!   `expect` is `{ "ok": { "compose", "insert" } }`, the text that composes
//!   it and the one that writes it.
//! - `cdp/tree/`: `input` is `{ "frame" }`, the reply that holds the tree.
//!   `expect` is `{ "ok": [ … ] }`, each element `{ "role", "name",
//!   "description", "value", "states" }`, the states an object, or
//!   `{ "error": <kind>, "at": <byte> }`.
//! - `shots/cdp/` and `shots/bidi/`: a run over the protocol its
//!   directory names. `input` is `{ "plan", "steps" }`.
//!
//! A `plan` is `{ "urls" }`, a list of addresses, and may have `marker`,
//! `viewport` (`[width, height]`), `scale` (hundredths), `wait` (`loaded`
//! or `parsed`), `settle_ms`, `within_ms`, `most_elements` and `limits`,
//! each the crate's default where absent. With `texts`, `{ "margin", "most"
//! }`, each the default where absent, it looks for marked texts. Its `steps`
//! are what is done before the pages, each an object: `go`, an address;
//! `fill`, a selector, with `value` and, for one bound to its hosts,
//! `only_to`; `click` or `wait`, a selector; or `at`, an address.
//!
//! Every time is in whole milliseconds since 1970, on a clock that only
//! the steps move. `steps` is a list of objects, each with `at_ms` and one
//! key more: `start`, `tick` or `closed` (each `true`), or `frame`, a
//! text frame received, as text, or as a JSON object that is handed over
//! written compactly.
//!
//! `expect` is `{ "ok": [<answer>, …] }`, an answer for each step, or
//! `{ "error": <kind> }` where the plan is refused, with `at`, the number
//! of the page, for `bad_url`. An answer is `{ "out": [<effect>, …] }`. An
//! effect is an object with one key:
//!
//! - `send`, the frame to send, as a JSON value;
//! - `wait`, the time to wait until;
//! - `page`, `{ "index", "url", "width", "height", "truncated", "png",
//!   "elements" }`, the PNG in base64, and each element `{ "name", "rect",
//!   "png" }` or `{ "name", "rect", "skipped" }`, a rectangle `{ "x", "y",
//!   "width", "height" }` and `skipped` one of `zero_size` and `off_page`; and where
//!   the plan looks for texts `texts`, each `{ "name", "place", "rect",
//!   "around", "whole" }` with its `png` or `skipped`, which may be `hidden`,
//!   and `passed_over`, `{ "frames", "closed_roots", "unreadable" }`, the
//!   second `null` where the browser does not say;
//! - `unprepared`, `{ "step", "reason" }`;
//! - `failed`, `{ "index", "url", "reason" }`;
//! - `done`, `true`.
//!
//! Error kinds and reasons: `unreadable`, `too_large`, `too_deep`,
//! `repeated`, `malformed`, `no_pages`, `too_many_pages`, `bad_url`,
//! `bad_marker`, `bad_viewport`, `bad_scale`, `timed_out`, `navigation`,
//! `crashed`, `refused`, `bad_measure`, `bad_name`, `duplicate_name`,
//! `too_many`, `bad_rect`, `bad_image`, `closed`, `bad_selector`,
//! `bad_steps`, `misdirected`, `bad_margin`, `elsewhere`, `unfit` and `not_prepared`.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_browser::{
        Effect, Element, Error, Frame, Limits, MARGIN, Message, Page, Plan, Protocol, Rect, Shots,
        Skipped, Text, Wait, bidi, cdp, read,
    };
    use lunarlight_encoding::encode_base64;
    use lunarlight_json::New;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::{Bounds, Vector};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        id: u64,
        session: Option<String>,
        method: String,
        params: Json,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Received {
        frame: String,
        limits: Option<Bounds>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Pressed {
        id: u64,
        session: Option<String>,
        key: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Composed {
        id: u64,
        session: Option<String>,
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Run {
        plan: Planned,
        steps: Vec<Step>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Planned {
        urls: Vec<String>,
        marker: Option<String>,
        viewport: Option<[u32; 2]>,
        scale: Option<u32>,
        wait: Option<String>,
        settle_ms: Option<u64>,
        within_ms: Option<u64>,
        most_elements: Option<usize>,
        limits: Option<Bounds>,
        texts: Option<Looked>,
        #[serde(default)]
        steps: Vec<Prepared>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Looked {
        margin: Option<u32>,
        most: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(untagged, deny_unknown_fields)]
    enum Prepared {
        Go {
            go: String,
        },
        Fill {
            fill: String,
            value: String,
            only_to: Option<Vec<String>>,
        },
        Click {
            click: String,
        },
        Wait {
            wait: String,
        },
        At {
            at: String,
        },
    }

    impl Prepared {
        fn step(&self) -> Result<lunarlight_browser::Step, Error> {
            use lunarlight_browser::Step;
            match self {
                Self::Go { go } => Step::go(go),
                Self::Fill {
                    fill,
                    value,
                    only_to,
                } => {
                    let secret = Secret::new(value.as_str());
                    let secret = match only_to {
                        Some(hosts) => secret.only_to(hosts).unwrap(),
                        None => secret,
                    };
                    Step::fill(fill, secret)
                }
                Self::Click { click } => Step::click(click),
                Self::Wait { wait } => Step::wait_for(wait),
                Self::At { at } => Step::wait_at(at),
            }
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Step {
        at_ms: i64,
        start: Option<bool>,
        tick: Option<bool>,
        closed: Option<bool>,
        frame: Option<Json>,
    }

    fn limits(given: Option<Bounds>) -> Limits {
        Bounds::set(given, Limits::bytes, Limits::depth)
    }

    fn refused(error: &Error) -> Json {
        let mut shown = json!({ "error": error.kind() });
        if let Some(at) = error.offset() {
            shown["at"] = json!(at);
        }
        shown
    }

    fn protocol(name: &str) -> Protocol {
        Protocol::ALL
            .into_iter()
            .find(|protocol| protocol.name() == name)
            .unwrap()
    }

    fn written(protocol: Protocol, input: Json) -> Json {
        let written: Written = serde_json::from_value(input).unwrap();
        let params = written.params.to_string();
        let frame = if protocol == Protocol::Cdp {
            cdp::command(
                written.id,
                written.session.as_deref(),
                &written.method,
                New::Raw(&params),
            )
        } else {
            assert_eq!(written.session, None, "BiDi names no session");
            bidi::command(written.id, &written.method, New::Raw(&params))
        };
        json!({ "ok": { "frame": frame.as_str() } })
    }

    fn raw(text: &str) -> Json {
        serde_json::from_str(text).unwrap()
    }

    fn message(protocol: Protocol, input: Json) -> Json {
        let received: Received = serde_json::from_value(input).unwrap();
        let document = match read(&received.frame, limits(received.limits)) {
            Ok(document) => document,
            Err(error) => return refused(&error),
        };
        let message = match protocol {
            Protocol::Cdp => cdp::message(&document),
            _ => bidi::message(&document),
        };
        let shown = match message {
            Err(error) => return refused(&error),
            Ok(Message::Reply {
                id,
                session,
                result,
            }) => json!({ "reply": { "id": id, "session": session, "result": raw(result.raw()) } }),
            Ok(Message::Failure { id, session, code }) => {
                json!({ "failure": { "id": id, "session": session, "code": code } })
            }
            Ok(Message::Event {
                method,
                session,
                params,
            }) => json!({ "event": {
                "method": method,
                "session": session,
                "params": params.map(|params| raw(params.raw())),
            }}),
        };
        json!({ "ok": shown })
    }

    fn pressed(input: Json) -> Json {
        let Pressed { id, session, key } = serde_json::from_value(input).unwrap();
        let frames = cdp::Keystroke::read(&key).map(|stroke| {
            let frames = cdp::press(id, session.as_deref(), &stroke);
            json!({ "frames": frames.map(Frame::into_string) })
        });
        json!({ "ok": frames })
    }

    fn composed(input: Json) -> Json {
        let Composed { id, session, text } = serde_json::from_value(input).unwrap();
        let session = session.as_deref();
        json!({ "ok": {
            "compose": cdp::compose(id, session, &text).as_str(),
            "insert": cdp::insert(id, session, &text).as_str(),
        }})
    }

    fn exposed(input: Json) -> Json {
        let received: Received = serde_json::from_value(input).unwrap();
        let document = read(&received.frame, limits(received.limits)).unwrap();
        let Ok(Message::Reply { result, .. }) = cdp::message(&document) else {
            panic!("the frame is no reply");
        };
        let all = match cdp::exposed(&result) {
            Ok(all) => all,
            Err(error) => return refused(&error),
        };
        let shown = all.into_iter().map(|one| {
            let states: serde_json::Map<String, Json> = one
                .states
                .into_iter()
                .map(|(name, value)| (name, value.into()))
                .collect();
            json!({
                "role": one.role,
                "name": one.name,
                "description": one.description,
                "value": one.value,
                "states": states,
            })
        });
        json!({ "ok": shown.collect::<Vec<Json>>() })
    }

    fn planned(planned: &Planned) -> Result<Plan, Error> {
        let mut plan = Plan::new(&planned.urls)?;
        if let Some(marker) = &planned.marker {
            plan = plan.marker(marker)?;
        }
        if let Some([width, height]) = planned.viewport {
            plan = plan.viewport(width, height)?;
        }
        if let Some(scale) = planned.scale {
            plan = plan.scale(scale)?;
        }
        if let Some(name) = &planned.wait {
            let wait = Wait::ALL.into_iter().find(|wait| wait.name() == name);
            plan = plan.wait(wait.unwrap());
        }
        if let Some(settle) = planned.settle_ms {
            plan = plan.settle(Duration::from_millis(settle));
        }
        if let Some(within) = planned.within_ms {
            plan = plan.within(Duration::from_millis(within));
        }
        if let Some(most) = planned.most_elements {
            plan = plan.most_elements(most);
        }
        if let Some(looked) = &planned.texts {
            plan = plan.texts(looked.margin.unwrap_or(MARGIN))?;
            plan = looked
                .most
                .map_or(plan.clone(), |most| plan.most_texts(most));
        }
        let steps: Result<Vec<_>, Error> = planned.steps.iter().map(Prepared::step).collect();
        let plan = plan.prepared_by(steps?)?;
        Ok(plan.limits(limits(planned.limits)))
    }

    fn placed(rect: Rect) -> Json {
        let Rect {
            x,
            y,
            width,
            height,
        } = rect;
        json!({ "x": x, "y": y, "width": width, "height": height })
    }

    fn element(element: &Element) -> Json {
        let shown = json!({ "name": element.name(), "rect": placed(element.rect()) });
        with_shot(shown, element.shot())
    }

    fn text(text: &Text) -> Json {
        let shown = json!({
            "name": text.name(),
            "place": text.place().name(),
            "rect": placed(text.rect()),
            "around": placed(text.around()),
            "whole": text.is_whole(),
        });
        with_shot(shown, text.shot())
    }

    fn with_shot(mut shown: Json, shot: Result<&[u8], Skipped>) -> Json {
        match shot {
            Ok(png) => shown["png"] = json!(encode_base64(png)),
            Err(skipped) => shown["skipped"] = json!(skipped.name()),
        }
        shown
    }

    fn page(page: &Page) -> Json {
        let mut shown = json!({
            "index": page.index(),
            "url": page.url().as_str(),
            "width": page.width(),
            "height": page.height(),
            "truncated": page.truncated(),
            "png": encode_base64(page.png()),
            "elements": page.elements().iter().map(element).collect::<Vec<Json>>(),
        });
        if let Some(passed) = page.passed_over() {
            shown["texts"] = page.texts().iter().map(text).collect();
            shown["passed_over"] = json!({
                "frames": passed.frames,
                "closed_roots": passed.closed_roots,
                "unreadable": passed.unreadable,
            });
        }
        shown
    }

    fn effect(effect: &Effect) -> Json {
        match effect {
            Effect::Send(frame) => json!({ "send": raw(frame.as_str()) }),
            Effect::Wait(until) => json!({ "wait": until.as_millisecond() }),
            Effect::Page(shot) => json!({ "page": page(shot) }),
            Effect::Unprepared(step) => json!({ "unprepared": {
                "step": step.step(),
                "reason": step.reason().name(),
            }}),
            Effect::Failed(failed) => json!({ "failed": {
                "index": failed.index(),
                "url": failed.url().as_str(),
                "reason": failed.reason().name(),
            }}),
            Effect::Done => json!({ "done": true }),
            other => json!({ "unknown": format!("{other:?}") }),
        }
    }

    fn run(protocol: Protocol, input: Json) -> Json {
        let run: Run = serde_json::from_value(input).unwrap();
        let plan = match planned(&run.plan) {
            Ok(plan) => plan,
            Err(error) => return refused(&error),
        };
        let mut shots = Shots::new(plan, protocol);
        let answers: Vec<Json> = run
            .steps
            .iter()
            .map(|step| {
                let now = Timestamp::from_millisecond(step.at_ms).unwrap();
                let effects = if step.start == Some(true) {
                    shots.start(now)
                } else if step.tick == Some(true) {
                    shots.tick(now)
                } else if step.closed == Some(true) {
                    shots.closed()
                } else {
                    let frame = match step.frame.as_ref().unwrap() {
                        Json::String(text) => text.clone(),
                        other => other.to_string(),
                    };
                    shots.received(now, &frame)
                };
                let last = effects.last();
                let ends = shots.deadline().map(Effect::Wait);
                assert_eq!(
                    last.filter(|last| matches!(last, Effect::Wait(_))),
                    ends.as_ref(),
                    "a call ends with the wait the deadline names"
                );
                json!({ "out": effects.iter().map(effect).collect::<Vec<Json>>() })
            })
            .collect();
        json!({ "ok": answers })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        let mut kinds = case.split('/');
        match (kinds.next(), kinds.next()) {
            (Some(name @ ("cdp" | "bidi")), Some("command")) => written(protocol(name), input),
            (Some(name @ ("cdp" | "bidi")), Some("message")) => message(protocol(name), input),
            (Some("cdp"), Some("press")) => pressed(input),
            (Some("cdp"), Some("compose")) => composed(input),
            (Some("cdp"), Some("tree")) => exposed(input),
            (Some("shots"), Some(name)) => run(protocol(name), input),
            _ => json!({ "unknown": case }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/browser"),
            "browser",
            |vector: Vector<Json>| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(answered >= 316, "{answered} vectors");
    }
}
