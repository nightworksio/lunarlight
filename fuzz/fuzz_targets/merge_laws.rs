//! `lunarlight_merge` merges any three maps and any three texts without
//! stopping the process, and every merge keeps the laws of one.
//!
//! The first byte of the input chooses: maps or texts, and for texts the
//! limits, the defaults or small ones. The rest are what is merged.
//!
//! Three maps are drawn two bytes at a time, a small key into one of them
//! or into all three, with a small value, so that keys meet. Three texts
//! are drawn a byte at a time, each a line of a few, with and without a
//! line end, `\n` and `\r\n`, and a zero byte starts the next text, so that
//! lines repeat and changes touch.
//!
//! A thing merged with itself over itself is itself. A change one side
//! alone makes survives, whichever side it is. The sides swapped give the
//! same merge with the sides of its conflicts swapped. A key is settled or
//! a conflict, never both, and a conflict holds what its kind says it
//! holds. A merged text has no empty part and no two settled parts in a
//! row, is a text exactly where it is clean, and is written as itself
//! where it has no conflict. A refusal is of the kind the texts call for,
//! about a text that calls for it.

#![no_main]

use std::collections::BTreeMap;

use libfuzzer_sys::fuzz_target;
use lunarlight_merge::{
    ConflictKind, Equal, Error, Hunk, Kind, Limits, Markers, Merged, Side, TextMerge, TextOptions,
    Version, merge, merge_text,
};

/// A map of small keys and small values.
type Map = BTreeMap<u8, u8>;

fuzz_target!(|data: &[u8]| {
    let Some((&choices, rest)) = data.split_first() else {
        return;
    };
    if choices & 1 == 0 {
        let [base, ours, theirs] = maps(rest);
        keyed(&base, &ours, &theirs);
    } else {
        let limits = if choices & 2 == 0 {
            Limits::new()
        } else {
            Limits::new().lines(8).edits(4)
        };
        let [base, ours, theirs] = texts(rest);
        text(&base, &ours, &theirs, limits);
    }
});

/// The base, ours and theirs `bytes` draw: each two bytes put a key of
/// eight into one of them, or into all three, with a value of four.
fn maps(bytes: &[u8]) -> [Map; 3] {
    let mut maps = [Map::new(), Map::new(), Map::new()];
    for pair in bytes.chunks_exact(2) {
        let (key, value) = (pair[0] >> 2 & 7, pair[1] & 3);
        match usize::from(pair[0] & 3) {
            3 => maps.iter_mut().for_each(|map| {
                map.insert(key, value);
            }),
            one => {
                maps[one].insert(key, value);
            }
        }
    }
    maps
}

/// Every promise a merge of maps keeps.
fn keyed(base: &Map, ours: &Map, theirs: &Map) {
    for map in [base, ours, theirs] {
        assert_eq!(
            merge(map, map, map, &Equal),
            settled(map),
            "a map merged with itself"
        );
    }
    assert_eq!(
        merge(base, ours, base, &Equal),
        settled(ours),
        "ours alone changed"
    );
    assert_eq!(
        merge(base, base, theirs, &Equal),
        settled(theirs),
        "theirs alone changed"
    );

    let merged = merge(base, ours, theirs, &Equal);
    let swapped = merge(base, theirs, ours, &Equal);
    assert_eq!(
        merged.merged, swapped.merged,
        "the sides swapped merge to the same"
    );
    assert_eq!(merged.conflicts.len(), swapped.conflicts.len());
    for (one, other) in merged.conflicts.iter().zip(&swapped.conflicts) {
        assert_eq!(
            (&one.key, &one.base, &one.ours, &one.theirs, one.kind),
            (
                &other.key,
                &other.base,
                &other.theirs,
                &other.ours,
                other.kind.swapped()
            ),
            "the sides swapped swap the sides of a conflict"
        );
    }
    assert_eq!(merged.is_clean(), merged.conflicts.is_empty());

    let mut before = None;
    for conflict in &merged.conflicts {
        let key = conflict.key;
        assert!(
            before < Some(key),
            "conflicts are in the order of their keys"
        );
        before = Some(key);
        assert!(
            !merged.merged.contains_key(&key),
            "{key} is settled and a conflict"
        );
        let held = (base.get(&key), ours.get(&key), theirs.get(&key));
        assert_eq!(
            (
                conflict.base.as_ref(),
                conflict.ours.as_ref(),
                conflict.theirs.as_ref()
            ),
            held,
            "a conflict holds what each map holds"
        );
        assert!(held.0 != held.1 && held.0 != held.2 && held.1 != held.2);
        let kind = match held {
            (Some(_), Some(_), Some(_)) => ConflictKind::BothEdited,
            (None, Some(_), Some(_)) => ConflictKind::BothAdded,
            (Some(_), None, Some(_)) => ConflictKind::EditedAndDeleted {
                deleted: Side::Ours,
            },
            (Some(_), Some(_), None) => ConflictKind::EditedAndDeleted {
                deleted: Side::Theirs,
            },
            _ => panic!("{key} is a conflict no two sides hold a value for"),
        };
        assert_eq!(conflict.kind, kind);
    }
    for key in base.keys().chain(ours.keys()).chain(theirs.keys()) {
        let held = (base.get(key), ours.get(key), theirs.get(key));
        let settled = merged.merged.get(key);
        if held.0 == held.1 {
            assert_eq!(settled, held.2, "{key}: what theirs alone changed survives");
        } else if held.0 == held.2 || held.1 == held.2 {
            assert_eq!(settled, held.1, "{key}: what ours changed survives");
        } else {
            assert!(settled.is_none(), "{key}: no side is taken in a conflict");
            assert!(merged.conflicts.iter().any(|conflict| conflict.key == *key));
        }
    }
    assert!(
        merged
            .merged
            .keys()
            .all(|key| ours.contains_key(key) || theirs.contains_key(key))
    );
}

/// The merge that settles on `map`, with no conflict.
fn settled(map: &Map) -> Merged<u8, u8, u8> {
    Merged {
        merged: map.clone(),
        conflicts: Vec::new(),
    }
}

/// The lines a text is drawn from: with `\n`, with `\r\n` and with no line
/// end, so that the same words meet with every line end.
const LINES: [&str; 8] = ["a\n", "b\n", "c\n", "a\r\n", "\n", "a", "b\r", "é\n"];

/// The base, ours and theirs `bytes` draw: each byte a line, and a zero
/// byte the start of the next text. Texts the bytes do not reach are empty,
/// and what follows a third zero byte is theirs too.
fn texts(bytes: &[u8]) -> [String; 3] {
    let mut texts = [String::new(), String::new(), String::new()];
    let mut at = 0;
    for &byte in bytes {
        if byte == 0 && at < 2 {
            at += 1;
        } else {
            texts[at].push_str(LINES[usize::from(byte & 7)]);
        }
    }
    texts
}

/// Every promise a merge of texts keeps, within `limits`.
fn text(base: &str, ours: &str, theirs: &str, limits: Limits) {
    let options = TextOptions::new().limits(limits);
    let merged = |base: &str, ours: &str, theirs: &str| {
        let merged = merge_text(base, ours, theirs, &options);
        match &merged {
            Ok(merged) => whole(merged),
            Err(error) => refused([base, ours, theirs], limits, error),
        }
        merged
    };
    for text in [base, ours, theirs] {
        // A text within the lines that are merged differs from itself by no line.
        if let Ok(merged) = merged(text, text, text) {
            assert_eq!(
                merged.text().as_deref(),
                Some(text),
                "a text merged with itself"
            );
        } else {
            assert!(lines(text) > limits.most_lines());
        }
    }
    if let Ok(merged) = merged(base, ours, base) {
        assert_eq!(merged.text().as_deref(), Some(ours), "ours alone changed");
    }
    if let Ok(merged) = merged(base, base, theirs) {
        assert_eq!(
            merged.text().as_deref(),
            Some(theirs),
            "theirs alone changed"
        );
    }
    if let Ok(merged) = merged(base, ours, ours) {
        assert_eq!(merged.text().as_deref(), Some(ours), "both changed alike");
    }
    match (merged(base, ours, theirs), merged(base, theirs, ours)) {
        (Ok(one), Ok(other)) => {
            let swapped: Vec<Hunk> = other.hunks.into_iter().map(swapped).collect();
            assert_eq!(
                one.hunks, swapped,
                "the sides swapped swap the sides of a conflict"
            );
            assert_eq!(one.clean, other.clean);
        }
        (Err(one), Err(other)) => assert_eq!(one.kind(), other.kind()),
        (one, other) => panic!(
            "the sides swapped are merged one way and refused the other: {} and {}",
            one.is_ok(),
            other.is_ok()
        ),
    }
}

/// A part with ours' lines and theirs' swapped.
fn swapped(hunk: Hunk) -> Hunk {
    match hunk {
        Hunk::Conflict { base, ours, theirs } => Hunk::Conflict {
            base,
            ours: theirs,
            theirs: ours,
        },
        clean @ Hunk::Clean(_) => clean,
    }
}

/// How many lines `text` has, counted here apart from the crate: a line
/// ends at `\n`, and a text that ends in one has no line after it.
fn lines(text: &str) -> usize {
    text.split_inclusive('\n').count()
}

/// Every promise a merged text keeps on its own.
fn whole(merged: &TextMerge) {
    let mut settled = false;
    for hunk in &merged.hunks {
        match hunk {
            Hunk::Clean(text) => {
                assert!(!text.is_empty(), "a settled part holds a line");
                assert!(!settled, "two settled parts in a row are one");
                settled = true;
            }
            Hunk::Conflict { ours, theirs, .. } => {
                assert_ne!(ours, theirs, "sides that hold the same are no conflict");
                settled = false;
            }
        }
    }
    assert_eq!(merged.clean, merged.hunks.iter().all(Hunk::is_clean));
    assert_eq!(merged.text().is_some(), merged.clean);
    let plain = Markers::new("ours", "theirs");
    let written = merged.written(&plain);
    let based = merged.written(&plain.clone().base("base"));
    if let Some(text) = merged.text() {
        assert_eq!(
            written, text,
            "a merge with no conflict is written as itself"
        );
        assert_eq!(based, text);
    } else {
        let conflicts = merged.hunks.iter().filter(|hunk| !hunk.is_clean()).count();
        let opened = |written: &str| written.matches("<<<<<<< ours").count();
        assert!(opened(&written) >= conflicts && opened(&based) >= conflicts);
        assert!(based.matches("||||||| base").count() >= conflicts);
        assert!(based.len() > written.len());
    }
}

/// Every promise a refusal of `texts`, the base, ours and theirs, keeps.
fn refused(texts: [&str; 3], limits: Limits, error: &Error) {
    let [base, ours, theirs] = texts;
    let about = match error.version() {
        Version::Base => base,
        Version::Ours => ours,
        Version::Theirs => theirs,
    };
    match error.reason() {
        Kind::TooManyLines { most } => {
            assert_eq!(most, limits.most_lines());
            assert!(
                lines(about) > most,
                "{} has no more than {most} lines",
                error.version()
            );
        }
        Kind::TooManyEdits { most } => {
            assert_eq!(most, limits.most_edits());
            assert_ne!(
                error.version(),
                Version::Base,
                "the base differs from itself"
            );
            assert_ne!(about, base, "a side that is the base differs by no line");
            assert!(texts.iter().all(|text| lines(text) <= limits.most_lines()));
            // No two texts differ by more lines than both have.
            assert!(lines(base) + lines(about) > most);
        }
        kind => panic!("{} is no refusal of a merge", kind.name()),
    }
}
