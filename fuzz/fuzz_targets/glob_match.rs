//! `lunarlight_glob::Glob` reads any glob and matches any path without
//! stopping the process, within its bounds, and agrees with a matcher that
//! is worked out from the definition where both are small enough to ask.
//!
//! The first byte says how the glob is read: whether `**` crosses
//! directories, whether it is kept below its root, whether it reads classes
//! and escapes, whether it is read over a name rather than a path, whether
//! a class written wrongly is refused, and whether it reads named slots. The first line after it is
//! the glob, and each line after that a path. A glob that is read is no
//! longer than it says; a path it matches is below its base, or starts with
//! it over a name, has as many segments as its depth says, and holds at
//! least its literal characters; a literal glob matches the path its
//! characters spell, its base, and nothing else; and a confined glob
//! matches no path that leaves its root. Without classes and escapes it
//! agrees with the slow matcher. The first path, read as a glob with the
//! same options, overlaps the glob wherever a path matches both, and the
//! two overlap or not either way round, and a path that matches could
//! match from each of its beginnings. What each wildcard took is there
//! exactly where the path matches, each text where its range says in the
//! path, in order and none over another, and a slot held to a predicate,
//! but a word, takes only what it accepts, of a path the glob matches,
//! the predicate asked of each text where its range says with the rest of
//! the path after it. Each path captured is written back by `fill` as
//! itself, and given other values for its slots as a path the glob
//! matches, or refused. What a path keeps below its directory is kept of a
//! path that stays below as it is written, holds no segment that is empty,
//! `.` or `..`, and no separator, and is kept as itself when it is joined
//! and read again.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_glob::{Candidate, Glob, MOST_BYTES, Options, Wildcard, kept_below, stays_below};

/// The slow matcher, which glob's own tests hold it to as well.
#[path = "../../crates/lunarlight-glob/src/glob/reference.rs"]
mod reference;

use reference::reference;

/// The longest glob and path the slow matcher is asked about: it tries
/// every split, which grows quickly with the stars.
const SMALL: usize = 12;

fuzz_target!(|data: &[u8]| {
    let Some((&flags, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let (deep, confined) = (flags & 1 == 1, flags & 2 == 2);
    let (classes, escapes) = (flags & 4 == 4, flags & 8 == 8);
    let (segments, strict) = (flags & 16 == 0, flags & 32 == 32);
    let slots = flags & 64 == 64;
    let plain = !classes && !escapes && !slots;
    let mut lines = text.split('\n');
    let written = lines.next().unwrap_or_default();
    let options = Options::new()
        .deep(deep)
        .confined(confined)
        .classes(classes)
        .escapes(escapes)
        .segments(segments)
        .strict(strict)
        .slots(slots);
    let glob = match Glob::with(written, options) {
        Ok(glob) => glob,
        Err(error) => {
            let _ = error.to_string();
            return;
        }
    };
    assert!(written.len() <= MOST_BYTES);
    assert_eq!(glob.as_str(), written);
    assert!(!confined || stays_below(written).is_ok());
    if plain {
        assert!(!glob.is_literal() || glob.base() == written);
    }
    if glob.is_literal() {
        assert!(glob.matches(glob.base()));
    }
    let paths: Vec<&str> = lines.collect();
    let other = paths
        .first()
        .and_then(|first| Glob::with(first, options).ok());
    if let Some(other) = &other {
        assert_eq!(glob.overlaps(other), other.overlaps(&glob));
    }
    for path in paths {
        kept(path);
        let matched = glob.matches(path);
        // Each beginning walks the path again, so a path is cut in a few
        // places alone.
        for (at, _) in path.char_indices().filter(|_| matched).take(16) {
            assert!(glob.could_match(&path[..at]), "{written:?} {path:?} {at}");
        }
        captured(&glob, path, matched);
        if let Some(other) = other
            .as_ref()
            .filter(|other| matched && other.matches(path))
        {
            assert!(glob.overlaps(other), "{written:?} {other:?} {path:?}");
        }
        if glob.is_literal() {
            assert_eq!(matched, path == glob.base(), "{written:?} {path:?}");
        }
        let apart = |text: &str| !text.contains('\u{e000}');
        let small = plain
            && written.len() <= SMALL
            && path.len() <= SMALL
            && (segments || (apart(written) && apart(path)));
        if !matched {
            if small {
                let kept = !confined || stays_below(path).is_ok();
                assert!(
                    !(kept && checked(written, path, deep, segments)),
                    "{written:?} {path:?}"
                );
            }
            continue;
        }
        assert!(!confined || stays_below(path).is_ok());
        assert!(glob.literal_characters() <= path.chars().count());
        let base = glob.base();
        let below = if segments {
            base.is_empty() || path == base || path.starts_with(&format!("{base}/"))
        } else {
            path.starts_with(base)
        };
        assert!(below, "{written:?} {path:?}");
        if let Some(depth) = glob.depth() {
            assert_eq!(path.split('/').count(), depth, "{written:?} {path:?}");
        }
        if small {
            assert!(
                checked(written, path, deep, segments),
                "{written:?} {path:?}"
            );
        }
    }
});

/// Whether `path` matches `glob` as the slow matcher says: over a name,
/// as one segment, each `/` turned into a character neither holds, and
/// `**` as a run of stars.
fn checked(glob: &str, path: &str, deep: bool, segments: bool) -> bool {
    if segments {
        return reference(glob, path, deep);
    }
    let apart = |text: &str| text.replace('/', "\u{e000}");
    reference(&apart(glob), &apart(path), false)
}

/// What `path` keeps below its directory: nothing of a path that leaves as
/// it is written, segments that each name something, and, joined, a path
/// that stays below and is kept as itself.
fn kept(path: &str) {
    let Ok(kept) = kept_below(path) else {
        return;
    };
    assert!(stays_below(path).is_ok(), "{path:?}");
    for segment in &kept {
        assert!(!["", ".", ".."].contains(segment), "{path:?}");
        assert!(!segment.contains(['/', '\\']), "{path:?}");
    }
    let joined = kept.join("/");
    assert!(stays_below(&joined).is_ok(), "{path:?}");
    assert_eq!(kept_below(&joined).as_ref(), Ok(&kept), "{path:?}");
}

/// What each wildcard took of `path`: there where the glob matches it, each
/// text in its place, in order; and held to a predicate, only what it
/// accepts, of a path the glob matches.
fn captured(glob: &Glob, path: &str, matched: bool) {
    let captures = glob.captures(path);
    assert_eq!(captures.is_some(), matched, "{glob:?} {path:?}");
    if let Some(captures) = &captures {
        // Written back, the path is itself, and with each slot given the
        // path's first segment, one the glob matches or a refusal.
        assert_eq!(glob.fill(captures, &[]).as_deref(), Ok(path), "{glob:?}");
        let segment = path.split('/').next().unwrap_or_default();
        let values: Vec<(&str, &str)> = captures
            .iter()
            .filter_map(|capture| match capture.wildcard() {
                Wildcard::Slot(name) => Some((name, segment)),
                _ => None,
            })
            .collect();
        match glob.fill(captures, &values) {
            Ok(again) => assert!(glob.matches(&again), "{glob:?} {again:?}"),
            Err(error) => {
                let _ = error.to_string();
            }
        }
    }
    let mut end = 0;
    for capture in captures.iter().flat_map(|captures| captures.iter()) {
        let range = capture.range();
        assert!(range.start >= end, "{glob:?} {path:?}");
        assert_eq!(path.get(range.clone()), Some(capture.as_str()));
        end = range.end;
    }
    // Each text the predicate is asked of is where its range says, with
    // the rest of the path after it.
    let even = |candidate: Candidate<'_>| {
        let range = candidate.range();
        assert_eq!(path.get(range.clone()), Some(candidate.as_str()));
        assert_eq!(path.get(range.end..), Some(candidate.after()));
        candidate.as_str().len().is_multiple_of(2)
    };
    // A word is a slot to what is taken, and is never asked.
    let words = glob.as_str().contains(":word}");
    if let Some(held) = glob.captures_with(path, even) {
        assert!(matched, "{glob:?} {path:?}");
        for capture in held.iter() {
            if let (false, Wildcard::Slot(_)) = (words, capture.wildcard()) {
                assert!(
                    capture.as_str().len().is_multiple_of(2),
                    "{glob:?} {path:?}"
                );
            }
        }
    }
}
