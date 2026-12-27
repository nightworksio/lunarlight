//! The shared vectors of `vectors/shortcuts/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is its first directory. Keys are written as `Keys::read`
//! reads them.
//!
//! - `read/…`: `input` holds `keys`, a text. `expect` is `{ "ok": <text> }`,
//!   the keys written again.
//! - `keeper/…`: `input` holds `strokes`, a list of texts. `expect` is `{
//!   "ok": { "<stroke>": { "apple", "other" } } }`, who keeps each on each
//!   platform, `system`, `assistive` or `browser`, or `null`.
//! - `list/…`: `input` holds a list, as below. `expect` is `{ "ok": <how
//!   many are listed> }`.
//! - `press/…`: `input` holds a list, `platform`, `pause_ms` and `steps`.
//!   `expect` is `{ "ok": [ … ] }`, an answer for each step.
//! - `help/…`: `input` holds a list and `platform`. `expect` is `{ "ok": [
//!   { "does", "label", "scope", "on", "keys" } ] }`, each of the keys as
//!   `{ "shown", "spoken", "aria" }`, in English.
//! - `field/…`: `input` holds `elements`, each `[<tag>, <type>, <whether a
//!   person may edit it>]`. `expect` is `{ "ok": [ … ] }`, what each is to
//!   what is typed, `text` or `select`, or `null`.
//! - `platform/…`: `input` holds `names`. `expect` is `{ "ok": { "<name>":
//!   "<platform>" } }`.
//!
//! A list is `scopes`, the lowest first, each `[<name>, <whether it stands
//! alone>]`, and `shortcuts`, each `{ "does", "scope", "keys" }`, whose
//! `keys` is a list, one text for each way to press it, and which may hold
//! `label`, `typing` (`modified`, `always` or `never`), `repeats`,
//! `takes_over` and `character` (`setting` or `focus`).
//!
//! A step holds one of:
//!
//! - `press`, `{ "key", "code" }`, at `at_ms`, answered `passed`, `kept`,
//!   `begun` or `{ "act": "<what it does>" }`. It may hold `held`, a list
//!   of modifiers, `typing`, what it was pressed in, `text` or `select`,
//!   `is`, a list of `alt_graph`, `repeated` and `composing`, and `key_code`.
//! - `decline`, that what the last press was to do was not done, answered
//!   `null`.
//! - `open` or `close`, a scope one part of the page holds, answered whether
//!   that changed which scopes cover which.
//! - `turn`, what a shortcut does, with `on`; `remap`, the same, with
//!   `keys`; or `restore`, answered whether it is listed, or `{ "error",
//!   "at", "with" }`.
//!
//! An error is its kind. One of a shortcut names `at` beside it, its place
//! in the list, and `clash` and `twice` name `with`, the place of the other.

// The helpers of a runner are test code, which clippy does not tell from
// other code outside a test's own body, so the crate says it is one.
#![cfg(test)]

use lunarlight_shortcuts::{
    Answer, Error, Input as Typed, Keeper, Keys, Modifier, Platform, Press, Scope, Shortcut,
    Shortcuts, Stroke, Typing, Way, english, keeper,
};
use lunarlight_testkit::vectors::Vector;
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// `vectors/shortcuts/`, read when each test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/shortcuts");

type List = Shortcuts<String, String>;

/// What a vector hands over: the fields each kind of case uses.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    keys: Option<String>,
    #[serde(default)]
    strokes: Vec<String>,
    #[serde(default)]
    elements: Vec<(String, String, bool)>,
    #[serde(default)]
    names: Vec<String>,
    #[serde(default)]
    scopes: Vec<(String, bool)>,
    #[serde(default)]
    shortcuts: Vec<Given>,
    platform: Option<String>,
    #[serde(default)]
    pause_ms: u64,
    #[serde(default)]
    steps: Vec<Step>,
}

/// A shortcut of a list.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    does: String,
    scope: String,
    keys: Vec<String>,
    #[serde(default)]
    label: String,
    typing: Option<String>,
    #[serde(default)]
    repeats: bool,
    #[serde(default)]
    takes_over: bool,
    character: Option<String>,
}

/// One thing that is done with a list.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    press: Option<Pressed>,
    #[serde(default)]
    at_ms: u64,
    #[serde(default)]
    decline: bool,
    open: Option<String>,
    close: Option<String>,
    turn: Option<String>,
    #[serde(default)]
    on: bool,
    remap: Option<String>,
    #[serde(default)]
    keys: Vec<String>,
    restore: Option<String>,
}

/// A press, as an event tells of it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pressed {
    key: String,
    code: String,
    #[serde(default)]
    held: Vec<String>,
    typing: Option<String>,
    #[serde(default)]
    is: Vec<String>,
    #[serde(default)]
    key_code: u32,
}

/// The refusal `error`, as a vector writes one.
fn refusal(error: Error) -> Value {
    let mut told = json!({ "error": error.kind() });
    if let Some(at) = error.at() {
        told["at"] = json!(at);
    }
    if let Some(with) = error.with() {
        told["with"] = json!(with);
    }
    told
}

/// Each of `texts` as keys.
fn read(texts: &[String]) -> Result<Vec<Keys>, Error> {
    texts.iter().map(|text| Keys::read(text)).collect()
}

/// The shortcut `given` describes.
fn shortcut(given: &Given) -> Result<Shortcut<String, String>, Error> {
    let mut keys = read(&given.keys)?.into_iter();
    let first = keys.next().expect("a shortcut has keys");
    let made = Shortcut::new(given.does.clone(), &given.label, given.scope.clone(), first);
    let mut made = keys.fold(made, Shortcut::or);
    if let Some(typing) = &given.typing {
        made = made.typing(Typing::named(typing).expect("a way of typing"));
    }
    if given.repeats {
        made = made.repeats();
    }
    if given.takes_over {
        made = made.takes_over();
    }
    if let Some(way) = &given.character {
        made = made.character(Way::named(way).expect("a way to be spared"));
    }
    Ok(made)
}

/// The platform `input` names.
fn platform(input: &Input) -> Platform {
    let name = input.platform.as_deref().unwrap_or("other");
    Platform::named(name).expect("a platform")
}

/// The list `input` describes.
fn list(input: &Input) -> Result<List, Error> {
    let scopes = input.scopes.iter().map(|(name, alone)| {
        let made = if *alone { Scope::alone } else { Scope::over };
        made(name.clone())
    });
    let shortcuts: Result<Vec<_>, Error> = input.shortcuts.iter().map(shortcut).collect();
    Shortcuts::new(
        platform(input),
        input.pause_ms,
        scopes.collect(),
        shortcuts?,
    )
}

/// The press `given` describes.
fn press(given: &Pressed) -> Press {
    let known = ["alt_graph", "repeated", "composing"];
    for name in &given.is {
        assert!(
            known.contains(&name.as_str()),
            "{name} is nothing of a press"
        );
    }
    let is = |name: &str| given.is.iter().any(|one| one == name);
    let typing = given.typing.as_deref();
    let press = Press::new(&given.key, &given.code)
        .alt_graph(is("alt_graph"))
        .typing(typing.map(|name| Typed::named(name).expect("what takes what is typed")))
        .repeated(is("repeated"))
        .composing(is("composing"), given.key_code);
    given.held.iter().fold(press, |press, name| {
        press.holding(Modifier::named(name).expect("a modifier"))
    })
}

/// What `step` comes to.
fn step(list: &mut List, step: &Step) -> Value {
    let listed = |answer: Result<bool, Error>| answer.map_or_else(refusal, Value::from);
    if let Some(given) = &step.press {
        return match list.press(&press(given), step.at_ms) {
            Answer::Passed => json!("passed"),
            Answer::Kept => json!("kept"),
            Answer::Begun => json!("begun"),
            Answer::Act(does) => json!({ "act": does }),
        };
    }
    if step.decline {
        list.decline();
        return Value::Null;
    }
    if let Some(scope) = &step.open {
        return list.open(scope).into();
    }
    if let Some(scope) = &step.close {
        return list.close(scope).into();
    }
    if let Some(does) = &step.turn {
        return list.turn(does, step.on).into();
    }
    if let Some(does) = &step.remap {
        return listed(read(&step.keys).and_then(|keys| list.remap(does, keys)));
    }
    let does = step.restore.as_ref().expect("a step does something");
    listed(list.restore(does))
}

/// The whole list of `input`, as its platform writes it.
fn help(input: &Input) -> Result<Value, Error> {
    let help = list(input)?.help(platform(input), &english);
    Ok(help
        .into_iter()
        .map(|one| {
            let keys: Vec<Value> = one
                .keys
                .into_iter()
                .map(
                    |keys| json!({ "shown": keys.shown, "spoken": keys.spoken, "aria": keys.aria }),
                )
                .collect();
            json!({
                "does": one.does,
                "label": one.label,
                "scope": one.scope,
                "on": one.on,
                "keys": keys,
            })
        })
        .collect())
}

/// Who keeps each stroke of `input` on each platform.
fn keepers(input: &Input) -> Result<Value, Error> {
    let mut kept = Map::new();
    for text in &input.strokes {
        let stroke = Stroke::read(text)?;
        let on = |platform| keeper(&stroke, platform).map(Keeper::name);
        kept.insert(
            text.clone(),
            json!({ "apple": on(Platform::Apple), "other": on(Platform::Other) }),
        );
    }
    Ok(kept.into())
}

/// The answer to a vector of `case`, or the refusal.
fn answer(case: &str, input: &Input) -> Result<Value, Error> {
    let kind = case.split('/').next().unwrap_or_default();
    match kind {
        "read" => {
            let text = input.keys.as_deref().expect("keys to read");
            Ok(Keys::read(text)?.to_string().into())
        }
        "keeper" => keepers(input),
        "list" => {
            let listed = list(input)?;
            Ok(listed.help(platform(input), &english).len().into())
        }
        "press" => {
            let mut list = list(input)?;
            let steps = input.steps.iter();
            Ok(steps.map(|one| step(&mut list, one)).collect())
        }
        "help" => help(input),
        "field" => {
            let elements = input.elements.iter();
            Ok(elements
                .map(|(tag, kind, editable)| Typed::of(tag, kind, *editable))
                .map(|typed| typed.map(Typed::name))
                .collect())
        }
        _ => {
            assert_eq!(kind, "platform", "{case} is of no kind this runner knows");
            let names = input.names.iter();
            let found: Map<String, Value> = names
                .map(|name| (name.clone(), Platform::of(name).name().into()))
                .collect();
            Ok(found.into())
        }
    }
}

#[test]
fn every_vector_is_answered_as_it_expects() {
    lunarlight_testkit::vectors::answer_vectors(VECTORS, "shortcuts", |vector: Vector<Input>| {
        let answered = answer(&vector.case, &vector.input);
        let answered = answered.map_or_else(refusal, |ok| json!({ "ok": ok }));
        (vector.expect, answered)
    })
    .unwrap();
}
