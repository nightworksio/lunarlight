//! `lunarlight_glob::Glob` reads any glob and matches any path without
//! stopping the process, within its bounds, and agrees with a matcher that
//! is worked out from the definition where both are small enough to ask.
//!
//! The first byte says how the glob is read: whether `**` crosses
//! directories, whether it is kept below its root, whether it reads classes
//! and escapes, whether it is read over a name rather than a path, and
//! whether a class written wrongly is refused. The first line after it is
//! the glob, and each line after that a path. A glob that is read is no
//! longer than it says; a path it matches is below its base, or starts with
//! it over a name, has as many segments as its depth says, and holds at
//! least its literal characters; a literal glob matches the path its
//! characters spell, its base, and nothing else; and a confined glob
//! matches no path that leaves its root. Without classes and escapes it
//! agrees with the slow matcher. The first path, read as a glob with the
//! same options, overlaps the glob wherever a path matches both, and the
//! two overlap or not either way round.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_glob::{Glob, MOST_BYTES, Options, stays_below};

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
    let plain = !classes && !escapes;
    let mut lines = text.split('\n');
    let written = lines.next().unwrap_or_default();
    let options = Options::new()
        .deep(deep)
        .confined(confined)
        .classes(classes)
        .escapes(escapes)
        .segments(segments)
        .strict(strict);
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
        let matched = glob.matches(path);
        if let Some(other) = other.as_ref().filter(|other| matched && other.matches(path)) {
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
            assert!(checked(written, path, deep, segments), "{written:?} {path:?}");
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

/// Whether `path` matches `glob`, worked out from the definition one
/// segment at a time and by trying every split.
fn reference(glob: &str, path: &str, deep: bool) -> bool {
    fn segment(glob: &[char], text: &[char]) -> bool {
        match glob.split_first() {
            None => text.is_empty(),
            Some(('*', rest)) => (0..=text.len()).any(|at| segment(rest, &text[at..])),
            Some(('?', rest)) => !text.is_empty() && segment(rest, &text[1..]),
            Some((wanted, rest)) => text.first() == Some(wanted) && segment(rest, &text[1..]),
        }
    }
    fn walk(globs: &[&str], paths: &[&str], deep: bool) -> bool {
        match globs.split_first() {
            None => paths.is_empty(),
            Some((&"**", [])) if deep => !paths.is_empty(),
            Some((&"**", rest)) if deep => {
                (0..=paths.len()).any(|at| walk(rest, &paths[at..], deep))
            }
            Some((first, rest)) => paths.split_first().is_some_and(|(path, after)| {
                let glob: Vec<char> = first.chars().collect();
                let text: Vec<char> = path.chars().collect();
                segment(&glob, &text) && walk(rest, after, deep)
            }),
        }
    }
    let globs: Vec<&str> = glob.split('/').collect();
    let paths: Vec<&str> = path.split('/').collect();
    walk(&globs, &paths, deep)
}
