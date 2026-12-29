//! Every edit of a `lunarlight_yaml::Yaml` gives a text that reads again
//! within the same bounds, holds the value it wrote at the path it was
//! asked, and leaves every other value of the document as it was: a set
//! changes one scalar, and a put adds keys besides. The document the file
//! keeps after an edit is the one its text reads as.
//!
//! The path is one the document has, picked by the input, so the edit
//! reaches as far into a text as the reader does; a put adds keys beside
//! the scalar it names, where its mapping is a block mapping. Where the
//! scalar is an item, one is added in its place and it is taken out besides.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_yaml::{Limits, Node, Options, Quoting, Scalar, Value, Yaml, read};

/// Texts that each style writes in its own way, or not at all.
const TEXTS: [&str; 10] = [
    "web",
    "",
    "true",
    "a: b",
    "it's",
    "x\ny",
    "- a",
    "\u{1}é😀",
    "no",
    "\n x\ty\n\nz\nw\n\n",
];

/// The most paths walked, so a document whose aliases multiply is not
/// walked whole.
const MOST: usize = 2000;

fuzz_target!(|data: &[u8]| {
    let Some((&[op, which, choice], rest)) = data.split_first_chunk::<3>() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    // Small bounds, so the fuzzer reaches them.
    let options = Options::new()
        .limits(Limits::default().bytes(4096).depth(16))
        .values(1000)
        .quoting(Quoting::ALL[usize::from(op / 2) % 2]);
    let Ok(file) = Yaml::read(text, &options) else {
        return;
    };
    let Some(document) = file.document() else {
        return;
    };
    let before = leaves(document.root());
    let Some((path, _)) = before.get(usize::from(which) % before.len().max(1)) else {
        return;
    };
    let said = TEXTS[usize::from(choice / 4) % TEXTS.len()];
    let value = match choice % 4 {
        0 => Scalar::Null,
        1 => Scalar::Bool(choice % 8 == 1),
        2 => Scalar::Integer(-12),
        _ => Scalar::Text(said),
    };
    let steps: Vec<&str> = path.iter().map(String::as_str).collect();
    items(&file, document.root(), &steps, value, &options);
    // A key added beside the scalar, in the mapping it is a value of.
    let mut longer: Vec<&str> = steps
        .iter()
        .copied()
        .take(steps.len().saturating_sub(1))
        .collect();
    longer.extend(["new", said]);
    let adds = op % 2 == 1;
    let mut edited = file.clone();
    let made = if adds {
        edited.put(&longer, value)
    } else {
        edited.set(&steps, value)
    };
    if made.is_err() {
        assert_eq!(edited, file, "a refused edit leaves the file as it was");
        return;
    }
    let again = read(edited.text(), &options).expect("what an edit writes reads again");
    kept(&edited, &again);
    let target = if adds { &longer } else { &steps };
    let node = at(again.root(), target).expect("the path names the value written");
    holds(node, value);
    let after = leaves(again.root());
    for (path, said) in &before {
        let changed = path.iter().map(String::as_str).eq(target.iter().copied());
        if !changed {
            let found = after
                .iter()
                .find(|(other, _)| other == path)
                .map(|(_, said)| said);
            assert_eq!(found, Some(said), "every other value is as it was");
        }
    }
});

/// Holds `node` to say what `value` does.
fn holds(node: Node<'_>, value: Scalar<'_>) {
    match value {
        Scalar::Null => assert!(node.is_null()),
        Scalar::Bool(flag) => assert_eq!(node.as_bool(), Some(flag)),
        Scalar::Integer(number) => assert_eq!(node.as_i64(), Some(number)),
        Scalar::Text(said) => assert_eq!(node.as_str(), Some(said)),
    }
}

/// Holds the document `file` keeps to be `again`, the one its text reads as.
fn kept(file: &Yaml, again: &lunarlight_yaml::Document) {
    let document = file.document().expect("an edit leaves a document");
    assert_eq!(leaves(document.root()), leaves(again.root()));
}

/// Where the scalar at `path` is an item, holds an item added at its index
/// to be the value, and the sequence without it to be one shorter.
fn items(file: &Yaml, root: Node<'_>, path: &[&str], value: Scalar<'_>, options: &Options) {
    let Some((last, list)) = path.split_last() else {
        return;
    };
    let Some(Value::Sequence(old)) = at(root, list).map(Node::value) else {
        return;
    };
    let index: usize = last.parse().expect("an item is named by its index");
    let mut added = file.clone();
    if added.insert_at(list, index, value).is_ok() {
        let again = read(added.text(), options).expect("what an edit writes reads again");
        kept(&added, &again);
        let node = at(again.root(), list).expect("the sequence is there still");
        holds(node.item(index).expect("the item is there"), value);
        assert!(node.item(old.len()).is_some() && node.item(old.len() + 1).is_none());
    }
    let mut removed = file.clone();
    if removed.remove_at(list, index).is_ok() {
        let again = read(removed.text(), options).expect("what an edit writes reads again");
        kept(&removed, &again);
        let node = at(again.root(), list).expect("the sequence is there still");
        let Value::Sequence(kept) = node.value() else {
            panic!("the sequence is one still");
        };
        assert_eq!(kept.len() + 1, old.len());
    }
}

/// Every scalar of the document, up to [`MOST`], with its path and what it
/// says, written so two of them compare.
fn leaves(root: Node<'_>) -> Vec<(Vec<String>, String)> {
    let mut found = Vec::new();
    let mut pending = vec![(Vec::new(), root)];
    while let Some((path, node)) = pending.pop() {
        if found.len() + pending.len() > MOST {
            break;
        }
        match node.value() {
            Value::Mapping(mapping) => {
                for (key, value) in mapping.members() {
                    let mut deeper = path.clone();
                    deeper.push(key.name().to_owned());
                    pending.push((deeper, value));
                }
            }
            Value::Sequence(sequence) => {
                for (index, value) in sequence.items().enumerate() {
                    let mut deeper = path.clone();
                    deeper.push(index.to_string());
                    pending.push((deeper, value));
                }
            }
            other => found.push((path, format!("{other:?}:{:?}", said(node)))),
        }
    }
    found.sort();
    found
}

/// What a scalar says, as text a test compares: a float by its bits, so
/// two NaNs are one answer.
fn said(node: Node<'_>) -> String {
    match node.value() {
        Value::Bool(flag) => flag.to_string(),
        Value::Integer(number) => number.to_string(),
        Value::Float(number) => number.to_bits().to_string(),
        Value::String(text) => text.to_owned(),
        _ => String::new(),
    }
}

/// The value at `path` from `node`, a step a key or an index.
fn at<'d>(node: Node<'d>, path: &[&str]) -> Option<Node<'d>> {
    path.iter().try_fold(node, |node, step| match node.value() {
        Value::Mapping(mapping) => mapping.get(step),
        Value::Sequence(sequence) => sequence.get(step.parse().ok()?),
        _ => None,
    })
}
