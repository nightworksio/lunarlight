//! Runs of edits over generated files, each held to what a model of the
//! array says it holds once the edit is made.

use lunarlight_testkit::Seeded;

use super::super::literal::{Quote, quoted};
use super::*;

/// A fixed source of numbers, so that a failure is found again.
struct Dice(Seeded);

impl Dice {
    fn roll(&mut self, bound: usize) -> usize {
        self.0.below(bound)
    }

    fn chance(&mut self, one_in: usize) -> bool {
        self.roll(one_in) == 0
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.roll(from.len())]
    }
}

/// What the file's array holds, as the model has it.
#[derive(Clone, Debug, PartialEq)]
enum Model {
    Text(String),
    Map(Vec<(String, Model)>),
    List(Vec<Model>),
    Expression(&'static str),
}

impl Model {
    fn value(&self) -> Value {
        match self {
            Self::Text(text) => Value::Text(text.clone()),
            Self::Map(entries) => Value::Array(
                entries
                    .iter()
                    .map(|(key, value)| (Some(key.clone()), value.value()))
                    .collect(),
            ),
            Self::List(items) => Value::Array(
                items
                    .iter()
                    .enumerate()
                    .map(|(index, value)| (Some(index.to_string()), value.value()))
                    .collect(),
            ),
            Self::Expression(_) => Value::Expression,
        }
    }

    /// The node at `step` of this one.
    fn at(&mut self, step: &str) -> Option<&mut Self> {
        match self {
            Self::Map(entries) => entries
                .iter_mut()
                .find(|(key, _)| key == step)
                .map(|(_, value)| value),
            Self::List(items) => items.get_mut(step.parse::<usize>().ok()?),
            _ => None,
        }
    }

    fn walk(&mut self, steps: &[String]) -> Option<&mut Self> {
        steps.iter().try_fold(self, |node, step| node.at(step))
    }
}

const KEYS: &[&str] = &["a", "b", "name", "it's", "x y", "7", "", "é", "$k"];
const SAID: &[&str] = &[
    "a", " ", "$", "{", "'", "\"", "\\", "\n", "\t", "é", "$x", "{$", "1",
];
const EXPRESSIONS: &[&str] = &[
    "env('A', 'b')",
    "true",
    "42",
    "Foo::class",
    "\"hi $name\"",
    "[1] + $x",
    "fn () => [1]",
];

/// A random text.
fn said(dice: &mut Dice) -> String {
    (0..dice.roll(5)).map(|_| dice.pick(SAID)).collect()
}

/// A random array, `depth` deep at most.
fn model(dice: &mut Dice, depth: usize) -> Model {
    let count = dice.roll(4);
    let node = |dice: &mut Dice| match dice.roll(if depth == 0 { 2 } else { 4 }) {
        0 => Model::Text(said(dice)),
        1 => Model::Expression(dice.pick(EXPRESSIONS)),
        _ => model(dice, depth.saturating_sub(1)),
    };
    if dice.chance(3) {
        return Model::List((0..count).map(|_| node(dice)).collect());
    }
    let mut entries: Vec<(String, Model)> = Vec::new();
    for _ in 0..count {
        let key = dice.pick(KEYS).to_owned();
        if entries.iter().all(|(there, _)| *there != key) {
            let value = node(dice);
            entries.push((key, value));
        }
    }
    Model::Map(entries)
}

/// `model` written as PHP, in a random style, at `indent`.
fn written(dice: &mut Dice, model: &Model, indent: &str) -> String {
    let entries: Vec<(Option<String>, &Model)> = match model {
        Model::Text(text) => {
            let quote = if dice.chance(2) {
                Quote::Single
            } else {
                Quote::Double
            };
            return quoted(text, quote);
        }
        Model::Expression(expression) => return (*expression).to_owned(),
        Model::Map(entries) => entries
            .iter()
            .map(|(key, value)| (Some(key.clone()), value))
            .collect(),
        Model::List(items) => items.iter().map(|value| (None, value)).collect(),
    };
    let lined = dice.roll(3) > 0;
    let (open, close) = if dice.chance(4) {
        ("array(", ")")
    } else {
        ("[", "]")
    };
    let trailing = dice.roll(3) > 0;
    let aligned = lined && dice.chance(2);
    let inner = format!("{indent}    ");
    let widest = entries
        .iter()
        .filter_map(|(key, _)| {
            key.as_ref()
                .map(|key| key.chars().count().saturating_add(2))
        })
        .max();
    let widest = aligned.then(|| widest.unwrap_or(0));
    let mut parts = Vec::new();
    for (key, value) in &entries {
        let value = written(dice, value, &inner);
        let key = key.as_ref().map(|key| written_key(dice, key, widest));
        let comment = comment(dice, lined, &inner);
        parts.push(format!("{comment}{}{value}", key.unwrap_or_default()));
    }
    if parts.is_empty() {
        return format!("{open}{close}");
    }
    if !lined {
        let comma = if trailing && dice.chance(3) { "," } else { "" };
        return format!("{open}{}{comma}{close}", parts.join(", "));
    }
    let count = parts.len();
    let mut out = vec![format!("{open}\n")];
    for (index, part) in parts.into_iter().enumerate() {
        let comma = if index.saturating_add(1) < count || trailing {
            ","
        } else {
            ""
        };
        let note = if dice.chance(5) { " // note" } else { "" };
        let blank = if dice.chance(5) { "\n" } else { "" };
        out.push(format!("{inner}{part}{comma}{note}\n{blank}"));
    }
    out.push(format!("{indent}{close}"));
    out.concat()
}

/// `key` written as PHP, up to its value: its `=>` after a space, or
/// after as many as put it a column past `widest` where that is given.
fn written_key(dice: &mut Dice, key: &str, widest: Option<usize>) -> String {
    let mut written = match key.parse::<i64>() {
        Ok(number) if number.to_string() == key && dice.chance(2) => key.to_owned(),
        _ => quoted(
            key,
            if dice.chance(3) {
                Quote::Double
            } else {
                Quote::Single
            },
        ),
    };
    let pad = widest.map_or(1, |widest| {
        widest
            .saturating_add(1)
            .saturating_sub(written.chars().count())
    });
    written.push_str(&" ".repeat(pad.max(1)));
    written.push_str("=> ");
    written
}

/// A comment before an element, or none; one of a line of its own only
/// in an array on lines.
fn comment(dice: &mut Dice, lined: bool, inner: &str) -> String {
    match dice.roll(6) {
        0 if lined => format!("// about it\n{inner}"),
        1 if lined => format!("/**\n{inner} * About it.\n{inner} */\n{inner}"),
        2 => "/* it */ ".to_owned(),
        _ => String::new(),
    }
}

/// What `value` holds, written out, for a failure to show.
fn shown(value: &Value) -> String {
    match value {
        Value::Text(text) => format!("{text:?}"),
        Value::Expression => "<expression>".to_owned(),
        Value::Array(entries) => {
            let entries: Vec<String> = entries
                .iter()
                .map(|(key, value)| format!("{key:?} => {}", shown(value)))
                .collect();
            format!("[{}]", entries.join(", "))
        }
    }
}

/// `model` with each expression in it a text, as a value is written.
fn written_only(model: Model) -> Model {
    match model {
        Model::Expression(expression) => Model::Text(expression.to_owned()),
        Model::Map(entries) => Model::Map(
            entries
                .into_iter()
                .map(|(key, value)| (key, written_only(value)))
                .collect(),
        ),
        Model::List(items) => Model::List(items.into_iter().map(written_only).collect()),
        text @ Model::Text(_) => text,
    }
}

/// A path the model has, a step past it, or a step that names nothing.
fn path(dice: &mut Dice, model: &Model) -> Vec<String> {
    let mut steps = Vec::new();
    let mut node = model;
    loop {
        let keys: Vec<(String, &Model)> = match node {
            Model::Map(entries) => entries
                .iter()
                .map(|(key, value)| (key.clone(), value))
                .collect(),
            Model::List(items) => items
                .iter()
                .enumerate()
                .map(|(index, value)| (index.to_string(), value))
                .collect(),
            _ => Vec::new(),
        };
        if keys.is_empty() || dice.chance(3) {
            if dice.chance(4) {
                steps.push(dice.pick(KEYS).to_owned());
            }
            return steps;
        }
        let (key, next) = &keys[dice.roll(keys.len())];
        steps.push(key.clone());
        node = next;
    }
}

#[test]
fn a_run_of_edits_holds_what_the_model_holds() {
    let mut edits = 0_usize;
    for seed in 1..1_000_u64 {
        let mut dice = Dice(Seeded::new(seed));
        let mut held = match model(&mut dice, 3) {
            list @ Model::List(_) => Model::Map(vec![("list".to_owned(), list)]),
            map => map,
        };
        let text = format!("<?php\n\nreturn {};\n", written(&mut dice, &held, ""));
        let mut file =
            Php::read(&text, Limits::new()).unwrap_or_else(|error| panic!("{error}\n{text}"));
        assert_eq!(
            file.get(NONE).as_ref().map(shown),
            Some(shown(&held.value())),
            "{text}"
        );
        for _ in 0..dice.roll(12) {
            let before = file.text().to_owned();
            let steps = path(&mut dice, &held);
            let new = if dice.chance(2) {
                Model::Text(said(&mut dice))
            } else {
                written_only(model(&mut dice, 1))
            };
            let key = dice.pick(KEYS).to_owned();
            let Some((answer, want)) = edit(&mut dice, &mut file, &mut held, &steps, &key, &new)
            else {
                continue;
            };
            match (&answer, want) {
                (Ok(()), Ok(())) => edits = edits.saturating_add(1),
                (Err(error), Err(kind)) => {
                    assert_eq!(error.kind(), kind, "{steps:?}\n{before}");
                    assert_eq!(file.text(), before);
                }
                _ => panic!(
                    "{answer:?} where {want:?}: {steps:?} {key:?}\n{before}\n{}",
                    file.text()
                ),
            }
            assert_eq!(
                file.get(NONE).as_ref().map(shown),
                Some(shown(&held.value())),
                "{steps:?} {key:?}\n{before}\n{}",
                file.text()
            );
            assert_eq!(
                Php::read(file.text(), Limits::new()).map(|read| read.get(NONE)),
                Ok(Some(held.value()))
            );
        }
    }
    assert!(edits > 500, "{edits}");
}

/// What an edit is answered: done, or refused for a kind of reason.
type Answer = Result<(), &'static str>;

/// What an edit is made over: the path, the key a rename gives, the value
/// written, and how much of the path the model has.
struct Over<'e> {
    steps: &'e [String],
    key: &'e str,
    new: &'e Model,
    /// How many of the steps the model has.
    depth: usize,
    /// What an edit of a path the model does not have is refused for.
    missing: Answer,
}

impl Over<'_> {
    fn last(&self) -> Option<(&str, &[String])> {
        self.steps
            .split_last()
            .map(|(last, parent)| (last.as_str(), parent))
    }

    fn found(&self) -> bool {
        self.depth == self.steps.len()
    }
}

/// One random edit of `file`, made to the model too: whether the file
/// made it, and whether the model says it is made. Nothing for an edit the
/// model does not follow, which is not made.
fn edit(
    dice: &mut Dice,
    file: &mut Php,
    held: &mut Model,
    steps: &[String],
    key: &str,
    new: &Model,
) -> Option<(Result<(), Error>, Answer)> {
    let mut model = held.clone();
    let mut depth = 0;
    let mut node = held.clone();
    while let Some(next) = steps
        .get(depth)
        .and_then(|step| node.clone().at(step).cloned())
    {
        node = next;
        depth = depth.saturating_add(1);
    }
    let blocked = depth != steps.len() && matches!(node, Model::Text(_) | Model::Expression(_));
    let missing = if blocked {
        Err("mismatch")
    } else {
        Err("no_path")
    };
    let over = Over {
        steps,
        key,
        new,
        depth,
        missing,
    };
    let (answer, want) = match dice.roll(6) {
        0 => (file.set(steps, &new.value()), set(&mut model, &over)),
        1 => inserted(dice, file, &mut model, &over)?,
        2 => {
            let want = removed(&mut model, &over)?;
            (file.remove(steps), want)
        }
        3 => {
            let want = renamed(&mut model, &over)?;
            (file.rename(steps, key), want)
        }
        _ => {
            let want = put(&mut model, &over)?;
            (file.put(steps, &new.value()), want)
        }
    };
    if answer.is_ok() && want.is_ok() {
        *held = model;
    }
    Some((answer, want))
}

fn set(model: &mut Model, over: &Over<'_>) -> Answer {
    if over.steps.is_empty() {
        return Err("no_path");
    }
    let Some(node) = model.walk(over.steps) else {
        return over.missing;
    };
    *node = over.new.clone();
    Ok(())
}

fn inserted(
    dice: &mut Dice,
    file: &mut Php,
    model: &mut Model,
    over: &Over<'_>,
) -> Option<(Result<(), Error>, Answer)> {
    let (last, parent) = over.last()?;
    let Some(Model::Map(entries)) = model.walk(parent) else {
        return None;
    };
    if entries.iter().any(|(there, _)| there == last) {
        return None;
    }
    let index = dice.roll(entries.len().saturating_add(2));
    let answer = file.insert_at(parent, index, last, &over.new.value());
    let want = if index > entries.len() {
        Err("no_path")
    } else {
        entries.insert(index, (last.to_owned(), over.new.clone()));
        Ok(())
    };
    Some((answer, want))
}

fn removed(model: &mut Model, over: &Over<'_>) -> Option<Answer> {
    let Some((last, parent)) = over.last() else {
        return Some(Err("no_path"));
    };
    Some(match model.walk(parent) {
        Some(Model::Map(entries)) => match entries.iter().position(|(there, _)| there == last) {
            Some(at) => {
                entries.remove(at);
                Ok(())
            }
            None => Err("no_path"),
        },
        Some(Model::List(items)) => match last.parse::<usize>() {
            Ok(at) if at.saturating_add(1) == items.len() => {
                items.pop();
                Ok(())
            }
            // Taking out an element before others numbers them again.
            Ok(at) if at < items.len() => return None,
            _ => Err("no_path"),
        },
        _ => over.missing,
    })
}

fn renamed(model: &mut Model, over: &Over<'_>) -> Option<Answer> {
    let (last, parent) = over.last()?;
    let Some(Model::Map(entries)) = model.walk(parent) else {
        return None;
    };
    let at = entries.iter().position(|(there, _)| there == last)?;
    Some(if over.key == last {
        Ok(())
    } else if entries.iter().any(|(there, _)| there == over.key) {
        Err("key_exists")
    } else {
        entries[at].0 = over.key.to_owned();
        Ok(())
    })
}

fn put(model: &mut Model, over: &Over<'_>) -> Option<Answer> {
    let (steps, depth) = (over.steps, over.depth);
    let wrapped = |from: usize| {
        steps[from..]
            .iter()
            .rev()
            .fold(over.new.clone(), |inner, step| {
                Model::Map(vec![(step.clone(), inner)])
            })
    };
    let next = depth.saturating_add(1);
    Some(match model.walk(&steps[..depth]) {
        _ if steps.is_empty() => Err("no_path"),
        Some(node) if over.found() => {
            *node = over.new.clone();
            Ok(())
        }
        Some(Model::Map(entries)) => {
            entries.push((steps[depth].clone(), wrapped(next)));
            Ok(())
        }
        Some(Model::List(items)) if steps[depth] == items.len().to_string() => {
            items.push(wrapped(next));
            Ok(())
        }
        // A key added to a list makes it an array of both.
        Some(Model::List(_)) => return None,
        _ => Err("mismatch"),
    })
}
