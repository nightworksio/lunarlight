//! Which types of a plan are open: hold a value the schema does not say yet,
//! as a schema released later may.
//!
//! A closed set of strings and a tagged union each say which value they
//! hold, so one they were not generated with is told apart from every one
//! they were. So is an untagged union whose every option has a key of its
//! own, a string of a closed set or the one member of an object, as an enum
//! of serde's is written where nothing tags it.
//!
//! Any other untagged union is read by the first of its options that takes a
//! value, so what one of them holds stays closed where another could be
//! meant: opened, it would take what the other is for. Options no JSON value
//! could be two of, a string and an object, are told apart without that, and
//! what they hold is open.

use std::collections::BTreeSet;

use super::plan::{Body, Item, Planned, Remaining};

/// Whether each of `items`, by its place, is open where the generator is
/// asked for open types.
pub(super) fn opened(items: &[Item]) -> Vec<bool> {
    let mut open: Vec<bool> = items
        .iter()
        .map(|item| match &item.body {
            Body::Struct(_) | Body::Variant { .. } | Body::Tagged { .. } | Body::Words(_) => true,
            Body::Untagged(options) => keys(items, options).is_some(),
            Body::Alias(_) | Body::Unrecognised { .. } => false,
        })
        .collect();
    let mut closed = BTreeSet::new();
    for item in items {
        let Body::Untagged(options) = &item.body else {
            continue;
        };
        if keys(items, options).is_some() {
            // The union holds the string none of its sets do.
            let named = options.iter().filter_map(|option| aliased(items, option));
            closed.extend(
                named
                    .filter(|(_, item)| matches!(item.body, Body::Words(_)))
                    .map(|(id, _)| id),
            );
            continue;
        }
        let kinds: Vec<u8> = options.iter().map(|option| kinds(items, option)).collect();
        for (at, option) in options.iter().enumerate() {
            let own = kinds.get(at).copied().unwrap_or_default();
            let shared = kinds
                .iter()
                .enumerate()
                .any(|(other, kinds)| other != at && kinds & own != 0);
            if shared {
                let mut named = Vec::new();
                option.names(&mut named);
                closed.extend(named.iter().map(|item| item.id));
                close(items, &mut closed);
            }
        }
    }
    for id in closed {
        if let Some(open) = open.get_mut(id) {
            *open = false;
        }
    }
    open
}

/// Adds to `closed` every item that those it holds reach, each once.
fn close(items: &[Item], closed: &mut BTreeSet<usize>) {
    let mut reached: Vec<usize> = closed.iter().copied().collect();
    while let Some(id) = reached.pop() {
        let mut named = Vec::new();
        if let Some(item) = items.get(id) {
            item.body.refers(&mut named);
        }
        reached.extend(
            named
                .iter()
                .map(|other| other.id)
                .filter(|id| closed.insert(*id)),
        );
    }
}

/// The keys of each of `options`, where each has its own: the strings of a
/// closed set, or the name of an object's one member, which is always there.
/// None where an option is anything else, or two have a key in common.
pub(super) fn keys(items: &[Item], options: &[Planned]) -> Option<Vec<Vec<String>>> {
    let mut seen = BTreeSet::new();
    let mut every = Vec::with_capacity(options.len());
    for option in options {
        let keys: Vec<String> = match &aliased(items, option)?.1.body {
            Body::Words(words) => words.iter().map(|word| word.value.clone()).collect(),
            Body::Struct(fields) => match (fields.fields.as_slice(), &fields.rest) {
                ([field], Remaining::Closed | Remaining::Open) if field.required => {
                    vec![field.json.clone()]
                }
                _ => return None,
            },
            _ => return None,
        };
        if !keys.iter().all(|key| seen.insert(key.clone())) {
            return None;
        }
        every.push(keys);
    }
    Some(every)
}

/// The item `planned` names, itself or through aliases, and its place; none
/// where it names no item. A model holds no alias that names itself through
/// aliases alone, so every chain of them ends.
fn aliased<'a>(items: &'a [Item], planned: &Planned) -> Option<(usize, &'a Item)> {
    let Planned::Item(named) = planned else {
        return None;
    };
    let item = items.get(named.id)?;
    match &item.body {
        Body::Alias(inner) => aliased(items, inner),
        _ => Some((named.id, item)),
    }
}

/// The kinds of JSON value `planned` may be, each a bit: a boolean, a
/// number, a string, an array and an object. `null` is none of them, since
/// it is `null` whichever option it is read as. A model holds no union that
/// is one of its own options, so every chain of them ends too.
fn kinds(items: &[Item], planned: &Planned) -> u8 {
    const BOOLEAN: u8 = 1;
    const NUMBER: u8 = 2;
    const STRING: u8 = 4;
    const ARRAY: u8 = 8;
    const OBJECT: u8 = 16;
    const EVERY: u8 = 31;
    match planned {
        Planned::Any | Planned::Constants(_) => EVERY,
        Planned::Null => 0,
        Planned::Boolean => BOOLEAN,
        Planned::Integer(_) | Planned::Number => NUMBER,
        Planned::String => STRING,
        Planned::List(_) | Planned::Tuple(_) => ARRAY,
        Planned::Map(_) => OBJECT,
        Planned::Nullable(inner) => kinds(items, inner),
        Planned::Item(named) => match items.get(named.id).map(|item| &item.body) {
            Some(Body::Words(_)) => STRING,
            Some(Body::Alias(inner)) => kinds(items, inner),
            Some(Body::Untagged(options)) => options
                .iter()
                .fold(0, |every, option| every | kinds(items, option)),
            _ => OBJECT,
        },
    }
}
