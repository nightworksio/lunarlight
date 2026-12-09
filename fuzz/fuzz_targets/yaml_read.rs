//! `lunarlight_yaml::read` and `read_all` never stop the process, and what
//! they read is within the bounds they were handed however the text's
//! aliases multiply: a walk of the whole value, each alias followed, meets
//! no more values, no more text and no more depth than the options allow.
//!
//! The first byte picks the bounds, so that small ones are met as often as
//! the defaults. Every place is within the text on a character's boundary,
//! no mapping has a key twice, and the two readers agree: one document is
//! the stream of one, no document is the empty stream, and whatever else
//! refuses the one refuses the stream.

#![no_main]

use std::collections::BTreeSet;

use libfuzzer_sys::fuzz_target;
use lunarlight_yaml::{Document, Kind, Limits, Node, Options, Value, read, read_all};

fuzz_target!(|data: &[u8]| {
    let Some((&pick, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let options = bounds(pick);
    let (bytes, depth, values) = match pick % 4 {
        0 => (1 << 20, 64, Options::VALUES),
        _ => small(pick),
    };

    let one = read(text, &options);
    let all = read_all(text, &options);
    match (&one, &all) {
        (Ok(document), Ok(documents)) => {
            assert_eq!(documents.len(), 1, "one document is a stream of one");
            assert_eq!(document.len(), documents[0].len());
        }
        (Err(error), Ok(documents)) => match error.reason() {
            Kind::Empty => assert!(documents.is_empty(), "{error:?}"),
            Kind::Documents => assert!(documents.len() > 1, "{error:?}"),
            _ => panic!("the stream reads what is refused: {error:?}"),
        },
        (Ok(_), Err(error)) => panic!("the stream refuses what is read: {error:?}"),
        (Err(one), Err(all)) => {
            // A second document is refused where it starts, and a stream
            // goes on to a fault further on.
            if one.reason() != Kind::Documents {
                assert_eq!(one, all);
            }
        }
    }
    for error in one.as_ref().err().into_iter().chain(all.as_ref().err()) {
        assert!(error.at() <= text.len(), "{error:?}");
        if !matches!(error.reason(), Kind::TooLarge { .. }) {
            assert!(text.is_char_boundary(error.at()), "{error:?}");
        }
        assert!(error.line() >= 1, "{error:?}");
    }
    let Ok(documents) = all else {
        return;
    };
    // What is spent is spent over the whole stream.
    let mut spent = Spent {
        values: 0,
        bytes: 0,
    };
    for document in &documents {
        walk(text, document, depth, &mut spent);
    }
    assert!(
        spent.values <= values,
        "{} values within {values}",
        spent.values
    );
    assert!(spent.bytes <= bytes, "{} bytes within {bytes}", spent.bytes);
});

/// Small bounds, from the byte that picks them.
fn small(pick: u8) -> (usize, usize, usize) {
    let pick = usize::from(pick);
    (16 + pick, pick % 7, 1 + pick / 4)
}

fn bounds(pick: u8) -> Options {
    if pick % 4 == 0 {
        return Options::new();
    }
    let (bytes, depth, values) = small(pick);
    Options::new()
        .limits(Limits::default().bytes(bytes).depth(depth))
        .values(values)
}

/// What a walk has met so far.
struct Spent {
    values: usize,
    bytes: usize,
}

/// Walks `document` with every alias followed, with a list of what is still
/// to visit, and stops the process where it passes a bound: the bounds are
/// what make this walk end.
fn walk(text: &str, document: &Document, deepest: usize, spent: &mut Spent) {
    let mut pending: Vec<(Node<'_>, usize)> = vec![(document.root(), 0)];
    while let Some((node, depth)) = pending.pop() {
        spent.values += 1;
        assert!(
            spent.values <= Options::VALUES,
            "the walk passes every bound"
        );
        within(text, node.at());
        match node.value() {
            Value::Null | Value::Bool(_) | Value::Integer(_) | Value::Float(_) => {}
            Value::String(said) => spent.bytes += said.len(),
            Value::Sequence(sequence) => {
                assert!(depth < deepest, "a sequence {depth} deep within {deepest}");
                pending.extend(sequence.items().map(|item| (item, depth + 1)));
            }
            Value::Mapping(mapping) => {
                assert!(depth < deepest, "a mapping {depth} deep within {deepest}");
                let mut names = BTreeSet::new();
                for (key, value) in mapping.members() {
                    within(text, key.at());
                    assert!(names.insert(key.name()), "a key twice");
                    spent.values += 1;
                    spent.bytes += key.name().len();
                    assert_eq!(mapping.get(key.name()).map(Node::at), Some(value.at()));
                    pending.push((value, depth + 1));
                }
            }
        }
    }
}

/// Holds a place to the text: within it, on a character's boundary.
fn within(text: &str, at: usize) {
    assert!(at <= text.len() && text.is_char_boundary(at), "{at}");
}
