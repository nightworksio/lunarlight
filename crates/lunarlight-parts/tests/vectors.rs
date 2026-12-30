//! The shared vectors of `vectors/parts/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is its first directory. Attributes are written as an
//! object, each name with its value, or `null` where the element is to lose
//! it. A step is one of the words below as a text, or an object whose one
//! key is the word.
//!
//! - `id/…`: `input` holds `of` and `keys`. `expect` is `{ "ok": { "<key>":
//!   "<id>" } }`.
//! - `writing/…`: `input` holds `texts`, each `{ "language", "direction" }`
//!   or `null` for one nobody said anything of. `expect` is `{ "ok": [ … ]
//!   }`, the attributes of each.
//! - `list/…`: `input` holds `id`, `role`, `guess` and `rows`, a list of
//!   keys or how many there are, whose keys are then `0`, `1` and so on; it
//!   may hold `focus` and `across`, the direction its rows are side by side
//!   in, and `several`, whether several rows may be chosen; and `steps`.
//!   `expect` is `{ "ok": [ … ] }`, an answer for each:
//!   - `press`, `{ "key", "page" }`, which may hold `shift`, `step` and
//!     `step_choosing`, `{ "step", "page" }`, and `step_from`, the same with
//!     `from`, a key, and `order`, keys: `{ "to": <a move> }`, `{ "past":
//!     "<end>" }`, or `null` for a key the list does not answer;
//!   - `go`, a key: a move, `{ "key", "id", "focus" }`, or `null`;
//!   - `choose`, a key or `null`, and `toggle`, a key: `null`;
//!   - `chosen`: the keys that are chosen; and `is_chosen`, a key: whether it
//!     is;
//!   - `measure`, `{ "key", "height" }`: whether it changed anything;
//!   - `draw`, a view, `{ "top", "height", "beyond" }`: `{ "first", "end",
//!     "before", "after", "kept" }`;
//!   - `reveal`, a view: a scroll place, or `null`;
//!   - `change`, `{ "rows", "top" }`: `{ "top", "moved", "emptied" }`, or
//!     `{ "error", "at" }`;
//!   - `mark`, a view: `{ "active", "at", "first", "into", "rows" }`, where
//!     `active` is a key or `null` and each row `{ "key", "height" }`; and `resume`, `{ "mark", "height" }`, a mark written so:
//!     as `change`;
//!   - `row` and `link`, a key, `attributes` and `holder`: attributes, or `null`;
//!   - `place`, a key: `{ "at", "top" }`; and `height`: the whole height.
//! - `focus/…`: `input` holds `wanted`, `last` and `there`, the ids that are
//!   in the page. `expect` is `{ "ok": "<id>" }`, or `null` for it.
//! - `dialog/…`: `input` holds `id`, `name`, `{ "by" }` or `{ "text" }`, and
//!   may hold `help`, `urgent` and `first`, and holds what `focus/` does.
//!   `expect` is `{ "ok": { "attributes", "opened", "closed" } }`.
//! - `tabs/…`: `input` holds `id`, `tabs`, `activation`, `axis`, `direction`
//!   and `steps`: `press`, a key, or `{ "key", "shift" }`, and `go`, a tab, answered `{ "focus",
//!   "shown" }` or `null`; `left`, answered `null`; `tab`, a tab, `panel`,
//!   `{ "tab", "reached" }`, and `attributes`, answered with attributes or
//!   `null`.
//! - `notice/…`: `input` holds `urgency` and `texts`. `expect` is `{ "ok": {
//!   "region", "written" } }`.
//! - `field/…`: `input` holds `id`, `helped`, `wrong` and `required`.
//!   `expect` is `{ "ok": { "control", "label", "help", "error" } }`.
//! - `asking/…`: `input` holds `pause_ms` and `steps`: `typed`, `{ "text",
//!   "at_ms" }`, `tick` and `again`, a moment, `answered`, `{ "number",
//!   "answer" }`, `failed`, a number, and `clear`. Each is answered `{
//!   "drops", "asks", "says", "state", "good", "due_ms" }`, where `asks` is
//!   `{ "number", "text" }` and `good` is `{ "text", "answer" }`.
//! - `leaving/…`: `input` holds `steps`: `changed` and `saved`, a part,
//!   answered with whether anything is unsaved; `leave`, a way, answered
//!   `go`, `browser` or `{ "stay": { "back", "ask" } }`; and `answered`,
//!   answered with the way to go, or `null`.
//! - `copying/…`: `input` holds `asked`, each `{ "there", "focused",
//!   "gesture", "thrown" }`, where `gesture` is `null` where the browser does
//!   not say and `thrown` is the error's name. `expect` is `{ "ok": [ … ] }`,
//!   why each was not copied.
//! - `by-hand/…`: `input` holds `elements`, each `{ "tag", "type" }`. `expect`
//!   is `{ "ok": [ … ] }`, how each is selected.
//! - `shelf/…`: `input` holds `prefix` and `steps`: `key`, a name, answered
//!   with its key; `keep`, `{ "name", "value", "times" }`, a value of `value`
//!   written `times` over, answered with the key it is kept under; and
//!   `name_of`, a key, answered with its name or `null`. A refusal is `{
//!   "unkept": "<why>" }`, and a prefix that is refused is the answer of the
//!   whole case.
//! - `thrown/…`: `input` holds `thrown`, the names of what a browser threw.
//!   `expect` is `{ "ok": [ … ] }`, why each value was not kept.
//!
//! An error is its kind, `empty`, `twice` or `many`, and `twice` names `at`
//! beside it.

// The helpers of a runner are test code, which clippy does not tell from
// other code outside a test's own body, so the crate says it is one.
#![cfg(test)]

use lunarlight_parts::{
    Activation, Asking, Attribute, Axis, ByHand, Changed, Copying, Dialog, Direction, Does, Error,
    Field, Focus, Key, Leave, Leaving, List, Mark, Move, Name, Notices, Plan, Pressed, Role, Shelf,
    State, Step, Tabs, Turn, Unkept, Urgency, View, Walked, Way, Writing, id,
};
use lunarlight_testkit::vectors::Vector;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

/// `vectors/parts/`, read when each test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/parts");

/// The value of a closed set `name` says, by the set's own `named`.
fn named<T>(find: fn(&str) -> Option<T>, name: &str) -> T {
    find(name).expect("a name of the set")
}

/// `attributes` as a vector writes them.
fn written(attributes: Vec<Attribute>) -> Value {
    let all: Map<String, Value> = attributes
        .into_iter()
        .map(|one| (one.name.to_owned(), json!(one.value)))
        .collect();
    all.into()
}

/// The refusal `error`, as a vector writes one.
fn refusal(error: Error) -> Value {
    match error.at() {
        Some(at) => json!({ "error": error.kind(), "at": at }),
        None => json!({ "error": error.kind() }),
    }
}

/// What a case of `id/` hands over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ids {
    of: String,
    keys: Vec<String>,
}

fn ids(input: Ids) -> Value {
    let all: Map<String, Value> = input
        .keys
        .into_iter()
        .map(|key| {
            let id = id(&input.of, &key);
            (key, id.into())
        })
        .collect();
    all.into()
}

/// A text of a case of `writing/`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Text {
    language: String,
    direction: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Texts {
    texts: Vec<Option<Text>>,
}

fn writing(input: Texts) -> Value {
    let of = |text: Option<Text>| {
        text.map_or(Writing::Unknown, |text| Writing::Known {
            language: text.language,
            direction: named(Direction::named, &text.direction),
        })
    };
    input
        .texts
        .into_iter()
        .map(|text| written(of(text).attributes()))
        .collect()
}

/// The rows of a list: their keys, or how many there are.
#[derive(Deserialize)]
#[serde(untagged)]
enum Rows {
    Keys(Vec<String>),
    Many(usize),
}

impl Rows {
    fn keys(self) -> Vec<String> {
        match self {
            Self::Keys(keys) => keys,
            Self::Many(many) => (0..many).map(|at| at.to_string()).collect(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seen {
    top: u64,
    height: u32,
    #[serde(default)]
    beyond: u32,
}

impl Seen {
    const fn view(&self) -> View {
        View {
            top: self.top,
            height: self.height,
            beyond: self.beyond,
        }
    }
}

/// A row that was in view.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shown {
    key: String,
    height: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Marked {
    active: Option<String>,
    at: usize,
    first: usize,
    into: u32,
    rows: Vec<Shown>,
}

impl Marked {
    fn mark(self) -> Mark {
        let rows = self.rows.into_iter();
        Mark {
            active: self.active,
            at: self.at,
            first: self.first,
            into: self.into,
            rows: rows.map(|row| (row.key, row.height)).collect(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum ListStep {
    Press {
        key: String,
        page: u32,
        #[serde(default)]
        shift: bool,
    },
    Step {
        step: String,
        page: u32,
    },
    StepChoosing {
        step: String,
        page: u32,
    },
    StepFrom {
        from: String,
        order: Vec<String>,
        step: String,
        page: u32,
    },
    Go(String),
    Choose(Option<String>),
    Toggle(String),
    Chosen,
    IsChosen(String),
    Measure {
        key: String,
        height: u32,
    },
    Draw(Seen),
    Reveal(Seen),
    Change {
        rows: Rows,
        top: u64,
    },
    Mark(Seen),
    Resume {
        mark: Marked,
        height: u32,
    },
    Row(String),
    Link(String),
    Attributes,
    Holder,
    Place(String),
    Height,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listed {
    id: String,
    role: String,
    guess: u32,
    rows: Rows,
    focus: Option<String>,
    across: Option<String>,
    #[serde(default)]
    several: bool,
    steps: Vec<ListStep>,
}

/// `to` as a vector writes it.
fn moved(to: Option<Move>) -> Value {
    to.map_or(
        Value::Null,
        |to| json!({ "key": to.key, "id": to.id, "focus": to.focus }),
    )
}

/// What a step came to, as a vector writes it.
fn walked(walked: Walked) -> Value {
    match walked {
        Walked::To(to) => json!({ "to": moved(Some(to)) }),
        Walked::Past(edge) => json!({ "past": edge.name() }),
    }
}

/// What came of rows that changed, as a vector writes it.
fn came(changed: Changed) -> Value {
    json!({
        "top": changed.top,
        "moved": moved(changed.moved),
        "emptied": changed.emptied,
    })
}

fn marked(mark: Mark) -> Value {
    let rows = mark.rows.into_iter();
    let rows = rows.map(|(key, height)| json!({ "key": key, "height": height }));
    json!({
        "active": mark.active,
        "at": mark.at,
        "first": mark.first,
        "into": mark.into,
        "rows": rows.collect::<Value>(),
    })
}

fn list_step(list: &mut List, step: ListStep) -> Value {
    match step {
        ListStep::Press { key, page, shift } => {
            let key = named(Key::named, &key);
            let answer = list.press(Pressed { key, shift }, page);
            answer.map_or(Value::Null, walked)
        }
        ListStep::Step { step, page } => walked(list.step(named(Step::named, &step), page)),
        ListStep::StepChoosing { step, page } => {
            walked(list.step_choosing(named(Step::named, &step), page))
        }
        ListStep::StepFrom {
            from,
            order,
            step,
            page,
        } => walked(list.step_from(&from, &order, named(Step::named, &step), page)),
        ListStep::Go(key) => moved(list.go(&key)),
        ListStep::Choose(key) => {
            list.choose(key.as_deref());
            Value::Null
        }
        ListStep::Toggle(key) => {
            list.toggle(&key);
            Value::Null
        }
        ListStep::Chosen => json!(list.chosen()),
        ListStep::IsChosen(key) => list.is_chosen(&key).into(),
        ListStep::Measure { key, height } => list.measure(&key, height).into(),
        ListStep::Draw(seen) => {
            let drawn = list.draw(&seen.view());
            json!({
                "first": drawn.first,
                "end": drawn.end,
                "before": drawn.before,
                "after": drawn.after,
                "kept": drawn.kept,
            })
        }
        ListStep::Reveal(seen) => json!(list.reveal(&seen.view())),
        ListStep::Change { rows, top } => list.change(rows.keys(), top).map_or_else(refusal, came),
        ListStep::Mark(seen) => marked(list.mark(&seen.view())),
        ListStep::Resume { mark, height } => came(list.resume(&mark.mark(), height)),
        ListStep::Row(key) => list.row(&key).map_or(Value::Null, written),
        ListStep::Link(key) => list.link(&key).map_or(Value::Null, written),
        ListStep::Attributes => written(list.attributes()),
        ListStep::Holder => written(list.holder()),
        ListStep::Place(key) => json!({ "at": list.place(&key), "top": list.top(&key) }),
        ListStep::Height => list.height().into(),
    }
}

fn list(input: Listed) -> Result<Value, Error> {
    let role = named(Role::named, &input.role);
    let mut list = List::new(&input.id, role, input.rows.keys(), input.guess)?;
    if let Some(focus) = &input.focus {
        list = list.focus(named(Focus::named, focus));
    }
    if let Some(direction) = &input.across {
        list = list.horizontal(named(Direction::named, direction));
    }
    if input.several {
        list = list.several();
    }
    let steps = input.steps.into_iter();
    Ok(steps.map(|step| list_step(&mut list, step)).collect())
}

/// Where the focus is to go, and what is in the page.
#[derive(Deserialize)]
struct Going {
    wanted: Vec<String>,
    last: String,
    there: Vec<String>,
}

impl Going {
    fn plan(&self) -> Plan {
        let plan = Plan::new(&self.last);
        self.wanted.iter().fold(plan, |plan, id| plan.or(id))
    }

    fn is_there(&self, id: &str) -> bool {
        self.there.iter().any(|there| there == id)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Called {
    By(String),
    Text(String),
}

#[derive(Deserialize)]
struct Opened {
    id: String,
    name: Called,
    help: Option<String>,
    #[serde(default)]
    urgent: bool,
    first: Option<String>,
    #[serde(flatten)]
    going: Going,
}

fn dialog(input: Opened) -> Value {
    let name = match input.name {
        Called::By(id) => Name::By(id),
        Called::Text(text) => Name::Text(text),
    };
    let mut dialog = Dialog::new(&input.id, name, input.going.plan());
    if let Some(help) = &input.help {
        dialog = dialog.help(help);
    }
    if input.urgent {
        dialog = dialog.urgent();
    }
    if let Some(first) = &input.first {
        dialog = dialog.first(first);
    }
    json!({
        "attributes": written(dialog.attributes()),
        "opened": dialog.opened(),
        "closed": dialog.closed(&|id| input.going.is_there(id)),
    })
}

/// A key pressed on a tab: by its name where it was pressed alone.
#[derive(Deserialize)]
#[serde(untagged)]
enum TabKey {
    Alone(String),
    Held { key: String, shift: bool },
}

impl TabKey {
    fn pressed(&self) -> Pressed {
        let (key, shift) = match self {
            Self::Alone(key) => (key, false),
            Self::Held { key, shift } => (key, *shift),
        };
        Pressed {
            key: named(Key::named, key),
            shift,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum TabStep {
    Press(TabKey),
    Go(String),
    Left,
    Tab(String),
    Panel { tab: String, reached: bool },
    Attributes,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tabbed {
    id: String,
    tabs: Vec<String>,
    activation: String,
    axis: String,
    direction: String,
    steps: Vec<TabStep>,
}

fn tab_step(tabs: &mut Tabs, step: TabStep) -> Value {
    let turned = |turn: Option<Turn>| {
        turn.map_or(
            Value::Null,
            |turn| json!({ "focus": turn.focus, "shown": turn.shown }),
        )
    };
    match step {
        TabStep::Press(key) => turned(tabs.press(key.pressed())),
        TabStep::Go(tab) => turned(tabs.go(&tab)),
        TabStep::Left => {
            tabs.left();
            Value::Null
        }
        TabStep::Tab(tab) => tabs.tab(&tab).map_or(Value::Null, written),
        TabStep::Panel { tab, reached } => tabs.panel(&tab, reached).map_or(Value::Null, written),
        TabStep::Attributes => written(tabs.attributes()),
    }
}

fn tabs(input: Tabbed) -> Result<Value, Error> {
    let activation = named(Activation::named, &input.activation);
    let mut tabs = Tabs::new(&input.id, input.tabs, activation)?.along(
        named(Axis::named, &input.axis),
        named(Direction::named, &input.direction),
    );
    let steps = input.steps.into_iter();
    Ok(steps.map(|step| tab_step(&mut tabs, step)).collect())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    urgency: String,
    texts: Vec<String>,
}

fn notice(input: &Said) -> Value {
    let mut notices = Notices::new();
    let texts = input.texts.iter().map(|text| notices.say(text).to_owned());
    let texts: Vec<String> = texts.collect();
    let region = named(Urgency::named, &input.urgency).region();
    json!({ "region": written(region), "written": texts })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Filled {
    id: String,
    helped: bool,
    wrong: bool,
    required: bool,
}

fn field(input: &Filled) -> Value {
    let mut field = Field::new(&input.id).wrong(input.wrong);
    if input.helped {
        field = field.helped();
    }
    if input.required {
        field = field.required();
    }
    json!({
        "control": written(field.control()),
        "label": written(field.label()),
        "help": written(field.help()),
        "error": written(field.error()),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum AskStep {
    Typed { text: String, at_ms: u64 },
    Tick(u64),
    Again(u64),
    Answered { number: u64, answer: String },
    Failed(u64),
    Clear,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    pause_ms: u64,
    steps: Vec<AskStep>,
}

fn asking(input: Asked) -> Value {
    let mut asking = Asking::new(input.pause_ms);
    let mut answers = Vec::new();
    for step in input.steps {
        let does: Does = match step {
            AskStep::Typed { text, at_ms } => asking.typed(&text, at_ms),
            AskStep::Tick(at_ms) => asking.tick(at_ms),
            AskStep::Again(at_ms) => asking.again(at_ms),
            AskStep::Answered { number, answer } => asking.answered(number, answer),
            AskStep::Failed(number) => asking.failed(number),
            AskStep::Clear => asking.clear(),
        };
        let good = asking.good();
        answers.push(json!({
            "drops": does.drops,
            "asks": does.asks.map(|(number, text)| json!({ "number": number, "text": text })),
            "says": does.says.map(State::name),
            "state": asking.state().name(),
            "good": good.map(|(text, answer)| json!({ "text": text, "answer": answer })),
            "due_ms": asking.due_ms(),
        }));
    }
    answers.into()
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum LeaveStep {
    Changed(String),
    Saved(String),
    Leave(String),
    Answered(bool),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Left {
    steps: Vec<LeaveStep>,
}

fn leaving(input: Left) -> Value {
    let mut leaving = Leaving::new();
    let mut answers = Vec::new();
    for step in input.steps {
        answers.push(match step {
            LeaveStep::Changed(part) => {
                leaving.changed(&part);
                leaving.is_unsaved().into()
            }
            LeaveStep::Saved(part) => {
                leaving.saved(&part);
                leaving.is_unsaved().into()
            }
            LeaveStep::Leave(way) => match leaving.leave(named(Way::named, &way)) {
                Leave::Stay { back, ask } => json!({ "stay": { "back": back, "ask": ask } }),
                other => other.name().into(),
            },
            LeaveStep::Answered(leave) => json!(leaving.answered(leave).map(Way::name)),
        });
    }
    answers.into()
}

/// What a page was as it asked, and what the browser threw.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Refusal {
    there: bool,
    focused: bool,
    gesture: Option<bool>,
    thrown: String,
}

/// What a case of `copying/` hands over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Refusals {
    asked: Vec<Refusal>,
}

fn copying(input: Refusals) -> Value {
    let why = |one: Refusal| {
        let copying = Copying {
            there: one.there,
            focused: one.focused,
            gesture: one.gesture,
        };
        copying.uncopied(&one.thrown).name()
    };
    input.asked.into_iter().map(why).collect()
}

/// An element of a case of `by-hand/`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selected {
    tag: String,
    r#type: String,
}

/// What a case of `by-hand/` hands over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Elements {
    elements: Vec<Selected>,
}

fn by_hand(input: &Elements) -> Value {
    let way = |one: &Selected| ByHand::of(&one.tag, &one.r#type).name();
    input.elements.iter().map(way).collect()
}

/// A value of a case of `shelf/`, written `times` over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    name: String,
    value: String,
    times: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ShelfStep {
    Key(String),
    Keep(Kept),
    NameOf(String),
}

/// What a case of `shelf/` hands over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shelved {
    prefix: String,
    steps: Vec<ShelfStep>,
}

/// A key, or why there is none, as a vector writes it.
fn kept(key: Result<String, Unkept>) -> Value {
    key.map_or_else(|why| json!({ "unkept": why.name() }), Value::from)
}

fn shelf(input: Shelved) -> Value {
    let shelf = match Shelf::new(&input.prefix) {
        Ok(shelf) => shelf,
        Err(why) => return kept(Err(why)),
    };
    let answer = |step: ShelfStep| match step {
        ShelfStep::Key(name) => kept(shelf.key(&name)),
        ShelfStep::Keep(one) => kept(shelf.keep(&one.name, &one.value.repeat(one.times))),
        ShelfStep::NameOf(key) => json!(shelf.name_of(&key)),
    };
    input.steps.into_iter().map(answer).collect()
}

/// What a case of `thrown/` hands over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Thrown {
    thrown: Vec<String>,
}

fn thrown(input: &Thrown) -> Value {
    let why = |name: &String| Unkept::thrown(name).name();
    input.thrown.iter().map(why).collect()
}

/// `input` as the kind of case `T`.
fn read<T: DeserializeOwned>(input: Value) -> T {
    serde_json::from_value(input).expect("an input of its kind")
}

/// The answer to a vector of `case`, or the refusal.
fn answer(case: &str, input: Value) -> Result<Value, Error> {
    let kind = case.split('/').next().unwrap_or_default();
    Ok(match kind {
        "id" => ids(read(input)),
        "writing" => writing(read(input)),
        "list" => list(read(input))?,
        "focus" => {
            let going: Going = read(input);
            json!(going.plan().settle(&|id| going.is_there(id)))
        }
        "dialog" => dialog(read(input)),
        "tabs" => tabs(read(input))?,
        "notice" => notice(&read(input)),
        "field" => field(&read(input)),
        "asking" => asking(read(input)),
        "copying" => copying(read(input)),
        "by-hand" => by_hand(&read(input)),
        "shelf" => shelf(read(input)),
        "thrown" => thrown(&read(input)),
        _ => {
            assert_eq!(kind, "leaving", "{case} is of no kind this runner knows");
            leaving(read(input))
        }
    })
}

#[test]
fn every_vector_is_answered_as_it_expects() {
    lunarlight_testkit::vectors::answer_vectors(VECTORS, "parts", |vector: Vector| {
        let answered = answer(&vector.case, vector.input);
        let answered = answered.map_or_else(refusal, |ok| json!({ "ok": ok }));
        (vector.expect, answered)
    })
    .unwrap();
}
