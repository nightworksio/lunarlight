//! Runs of edits made up at random, each held to what the same edits give
//! made one by one, each on the text read again.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::*;
use crate::{Document, Indent, Limits, LineEnd, Node, Value};

/// Numbers that look random and are the same on each run.
struct Dice {
    seed: u64,
    rolled: u64,
}

impl Dice {
    /// A number below `sides`.
    fn roll(&mut self, sides: usize) -> usize {
        self.rolled = self.rolled.saturating_add(1);
        let mut hasher = DefaultHasher::new();
        (self.seed, self.rolled).hash(&mut hasher);
        let sides = u64::try_from(sides).expect("it is small");
        let rolled = hasher.finish().checked_rem(sides).expect("it has a side");
        usize::try_from(rolled).expect("it is small")
    }

    fn of<'a>(&mut self, some: &[&'a str]) -> &'a str {
        some[self.roll(some.len())]
    }
}

/// A session that reads its text again before each edit, and knows of each
/// byte where it was in the text as it was given, or that it was added.
struct Slow {
    original: String,
    text: String,
    options: Options,
    bytes: Vec<(u8, Option<usize>)>,
}

impl Slow {
    fn new(text: &str, options: Options) -> Self {
        let bytes = text.bytes().enumerate();
        Self {
            original: text.to_owned(),
            text: text.to_owned(),
            options,
            bytes: bytes.map(|(at, byte)| (byte, Some(at))).collect(),
        }
    }

    fn edit(
        &mut self,
        plan: impl FnOnce(&Document<'_>) -> Result<Edits, Error>,
    ) -> Result<(), Error> {
        let edits = plan(&parse(&self.text, &self.options).expect("each edit leaves JSON"))?;
        for replacement in edits.replacements().iter().rev() {
            let added = replacement.text().bytes().map(|byte| (byte, None));
            self.bytes.splice(replacement.range(), added);
        }
        self.text = edits.apply(&self.text).expect("it fits");
        Ok(())
    }

    fn edits(&self) -> Edits {
        let mut edits = Edits::new();
        let (mut from, mut added) = (0, Vec::new());
        let end = (0, Some(self.original.len()));
        for (byte, at) in self.bytes.iter().chain([&end]) {
            if let Some(at) = *at {
                if self.original.as_bytes()[from..at] != added {
                    let text = String::from_utf8(added).expect("it is UTF-8");
                    edits.replace(from..at, text);
                }
                added = Vec::new();
                from = at.saturating_add(1);
            } else {
                added.push(*byte);
            }
        }
        edits
    }
}

const KEYS: [&str; 9] = ["a", "b", "c", "d", "e\"", "é", "", "/x", "z<"];
const SPACES: [&str; 9] = ["", " ", "\n", "\r\n  ", "\r", "\n\n\t", "  ", "\n  ", " \r"];

/// A text of JSON as no tool would lay it out, with keys it repeats.
fn text(dice: &mut Dice, depth: usize, out: &mut String) {
    let bracket = dice.roll(if depth == 0 { 2 } else { 6 });
    if depth > 3 || bracket > 1 {
        out.push_str(dice.of(&[
            "null",
            "true",
            "1.50",
            "-0",
            "\"\"",
            "\"a/b\"",
            "\"\\u00E9\"",
            "\"é\\/\"",
            "\"\\n<\"",
            "\"\\u003c\"",
            "{}",
            "[]",
            "{ \r}",
            "[\n ]",
        ]));
        return;
    }
    let object = bracket == 0;
    out.push(if object { '{' } else { '[' });
    // One layout for most of it, so that its keys are in order at times.
    let (space, sorted) = (dice.of(&SPACES), dice.roll(2) == 0);
    let count = dice.roll(7);
    for index in 0..count {
        if index > 0 {
            out.push_str(if dice.roll(4) == 0 {
                dice.of(&SPACES)
            } else {
                ""
            });
            out.push(',');
        }
        out.push_str(if dice.roll(4) == 0 {
            dice.of(&SPACES)
        } else {
            space
        });
        if object {
            let key = if sorted {
                KEYS[index.min(3)]
            } else {
                dice.of(&KEYS)
            };
            out.push_str(&quoted(key, dice.roll(5) == 0));
            out.push_str(dice.of(&[":", ": ", " : ", "\r\n:", ":\r"]));
        }
        text(dice, depth.saturating_add(1), out);
    }
    out.push_str(dice.of(&SPACES));
    out.push(if object { '}' } else { ']' });
}

/// `key` as JSON, its characters beyond ASCII escaped where `wide`.
fn quoted(key: &str, wide: bool) -> String {
    let quoted = crate::quoted(key);
    if wide {
        quoted.replace('é', "\\u00e9")
    } else {
        quoted
    }
}

/// A path to a value there is, or, now and then, to one there may not be.
fn path(dice: &mut Dice, nodes: &[Vec<Step<'static>>]) -> Vec<Step<'static>> {
    let mut path = nodes[dice.roll(nodes.len())].clone();
    match dice.roll(12) {
        0 => path.push(Step::Key(dice.of(&KEYS))),
        1 => path.push(Step::Index(dice.roll(3))),
        2 => {
            path.pop();
        }
        _ => {}
    }
    path
}

fn value<'v>(dice: &mut Dice) -> New<'v> {
    match dice.roll(9) {
        0 => New::Null,
        1 => New::Bool(dice.roll(2) == 0),
        2 => New::number(dice.of(&["1", "1.50", "-0", "6.02e23"])).unwrap(),
        3 | 4 => New::String(dice.of(&["", "a/b", "é", "<\n\"", "x"])),
        5 => New::Object(vec![
            ("b", New::Array(vec![New::Null])),
            ("a", New::from("/")),
        ]),
        6 => New::Array(vec![New::Object(vec![]), New::number("2").unwrap()]),
        7 => New::Object(vec![]),
        _ => New::Raw(dice.of(&["{\"a\" :[1 ,\r\n2 ]}", "\"\\u00E9\"", " 1", "[[[[[[]]]]]]"])),
    }
}

/// Each path to a value of `text`, its keys as those the tests use.
fn paths(text: &str, options: &Options) -> Vec<Vec<Step<'static>>> {
    let document = parse(text, options).expect("it is JSON");
    let step = |step: Step<'_>| match step {
        Step::Key(key) => {
            let known = KEYS.iter().find(|known| **known == key);
            Step::Key(known.copied().unwrap_or("b"))
        }
        Step::Index(index) => Step::Index(index),
    };
    let path = |node: Node<'_>| node.path().into_iter().map(step).collect();
    document.nodes().map(path).collect()
}

#[test]
fn a_run_of_edits_gives_what_the_edits_give_one_by_one() {
    let mut refused = BTreeSet::new();
    for seed in 0..1000 {
        let mut dice = Dice { seed, rolled: 0 };
        let mut given = dice.of(&["", "\u{feff}", " \r", "\u{feff}\n"]).to_owned();
        text(&mut dice, 0, &mut given);
        given.push_str(dice.of(&SPACES));
        let limits = if dice.roll(4) == 0 {
            Limits::default()
                .bytes(given.len().saturating_add(40))
                .depth(6)
        } else {
            Limits::default()
        };
        let options = Options::new()
            .limits(limits)
            .indent(if dice.roll(2) == 0 {
                Indent::TAB
            } else {
                Indent::spaces(1).unwrap()
            })
            .line_end(if dice.roll(2) == 0 {
                LineEnd::CrLf
            } else {
                LineEnd::Lf
            });
        let mut fast = Session::new(&given, &options).expect("it is JSON");
        let mut slow = Slow::new(&given, options);
        for _ in 0..dice.roll(24) {
            let nodes = paths(&slow.text, &options);
            let (path, value) = (path(&mut dice, &nodes), value(&mut dice));
            let key = dice.of(&KEYS);
            let index = dice.roll(5);
            let (made, want) = match dice.roll(8) {
                0 => (
                    fast.set(&path, &value),
                    slow.edit(|text| text.set(&path, &value)),
                ),
                1 => (
                    fast.put(&path, &value),
                    slow.edit(|text| text.put(&path, &value)),
                ),
                2 => (
                    fast.insert(&path, key, &value),
                    slow.edit(|text| text.insert(&path, key, &value)),
                ),
                3 => (
                    fast.insert_at(&path, index, key, &value),
                    slow.edit(|text| text.insert_at(&path, index, key, &value)),
                ),
                4 => (
                    fast.rename(&path, key),
                    slow.edit(|text| text.rename(&path, key)),
                ),
                _ => (fast.remove(&path), slow.edit(|text| text.remove(&path))),
            };
            let shown = format!(
                "seed {seed}, {path:?}, {key:?}, {index}, in {:?}",
                slow.text
            );
            assert_eq!(made, want, "{shown}");
            assert_eq!(fast.text(), slow.text, "{shown}");
            assert_eq!(fast.edits(), slow.edits(), "{shown}");
            if let Err(error) = made {
                refused.insert(error.kind());
            }
        }
    }
    // Each refusal an edit has is among them.
    let kinds: Vec<&str> = refused.into_iter().collect();
    let all = [
        "duplicate_key",
        "key_exists",
        "mismatch",
        "no_path",
        "spelling",
        "too_deep",
        "too_large",
    ];
    assert_eq!(kinds, all);
}

/// An object of `count` members, their keys in order.
fn long(count: usize) -> String {
    let members: Vec<String> = (0..count)
        .map(|key| format!("  \"key{key:06}\": \"value {key}\""))
        .collect();
    format!("{{\n{}\n}}\n", members.join(",\n"))
}

/// A session that does not compact, whose work is the edits' own: one
/// that compacts reads its text again now and then, and starts counting
/// again.
fn uncompacted(text: &str) -> Session {
    Session::new(text, &Options::new().compaction(false)).expect("it is JSON")
}

/// How often a value was looked at while `count` edits of each kind were
/// made on a text of as many members.
fn work(count: usize) -> usize {
    let mut edited = uncompacted(&long(count));
    let before = edited.live.looked();
    for at in 0..count {
        let old = format!("key{at:06}");
        let kept = [Step::Key(old.as_str())];
        edited.set(&kept, &New::from("x")).expect("it is set");
        edited
            .insert(&[], &format!("{old}b"), &New::from("in its order"))
            .expect("it is added");
        edited
            .insert_at(&[], at, &format!("after {old}"), &New::Null)
            .expect("it is added");
        edited
            .put(&[Step::Key("nested"), Step::Key(old.as_str())], &New::Null)
            .expect("it is added");
        edited
            .insert(&[], &old, &New::Null)
            .expect_err("the key is there");
        if at % 2 == 0 {
            edited.remove(&kept).expect("it is taken out");
        }
    }
    let text = edited.text().to_owned();
    assert_eq!(
        edited.edits().apply(edited.original()).expect("they fit"),
        text
    );
    let read = parse(&text, &Options::new()).expect("it is JSON");
    assert!(
        matches!(read.root().value(), Value::Object(object) if object.len() > count.saturating_mul(2))
    );
    edited.live.looked().saturating_sub(before)
}

/// The work grows with the text and the edits, and not with one times the
/// other: eight times both is about eight times the work, and a little for
/// the trees that are deeper, where it would be sixty-four times.
#[test]
fn a_run_of_edits_takes_work_in_proportion_to_the_text_and_the_edits() {
    let (small, large) = (work(250), work(2000));
    assert!(large < small.saturating_mul(12), "{small} and then {large}");
}

/// A text laid out so that a step which reads more than it must reads all
/// of it: what an edit looks at is bounded however the text is made.
#[test]
fn a_text_all_of_one_kind_is_edited_in_proportion() {
    let looked = |text: &str, edit: fn(&mut Session)| {
        let mut edited = uncompacted(text);
        let before = edited.live.looked();
        edit(&mut edited);
        edited.live.looked().saturating_sub(before)
    };
    let first: fn(&mut Session) = |edited| {
        while edited.remove(&[Step::Index(0)]).is_ok() {}
        assert_eq!(edited.text(), "[]");
    };
    let last: fn(&mut Session) = |edited| {
        let count = edited.text().matches('1').count();
        for at in (0..count).rev() {
            edited.remove(&[Step::Index(at)]).expect("it is there");
        }
        assert_eq!(edited.text(), "[]");
    };
    let ones = |count: usize| format!("[{}1]", "1,".repeat(count));
    for edit in [first, last] {
        let (small, large) = (looked(&ones(500), edit), looked(&ones(4000), edit));
        assert!(large < small.saturating_mul(12), "{small} and then {large}");
    }
}
