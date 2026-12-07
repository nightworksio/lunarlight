//! `lunarlight_glob::Glob` reads any glob and matches any path without
//! stopping the process, within its bounds, and agrees with a matcher that
//! is worked out from the definition where both are small enough to ask.
//!
//! The first byte says how the glob is read: whether `**` crosses
//! directories, whether it is kept below its root, and whether it reads
//! classes and escapes. The first line after it is the glob, and each line
//! after that a path. A glob that is read is no longer than it says; a path
//! it matches is below its base and has as many segments as its depth says;
//! a literal glob matches the path its characters spell, its base, and
//! nothing else; and a confined glob matches no path that leaves its root.
//! Without classes and escapes it agrees with the slow matcher.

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
    let plain = !classes && !escapes;
    let mut lines = text.split('\n');
    let written = lines.next().unwrap_or_default();
    let options = Options::new()
        .deep(deep)
        .confined(confined)
        .classes(classes)
        .escapes(escapes);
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
    for path in lines {
        let matched = glob.matches(path);
        if glob.is_literal() {
            assert_eq!(matched, path == glob.base(), "{written:?} {path:?}");
        }
        if !matched {
            if plain && written.len() <= SMALL && path.len() <= SMALL {
                let kept = !confined || stays_below(path).is_ok();
                assert!(
                    !(kept && reference(written, path, deep)),
                    "{written:?} {path:?}"
                );
            }
            continue;
        }
        assert!(!confined || stays_below(path).is_ok());
        let base = glob.base();
        assert!(
            base.is_empty() || path == base || path.starts_with(&format!("{base}/")),
            "{written:?} {path:?}"
        );
        if let Some(depth) = glob.depth() {
            assert_eq!(path.split('/').count(), depth, "{written:?} {path:?}");
        }
        if plain && written.len() <= SMALL && path.len() <= SMALL {
            assert!(reference(written, path, deep), "{written:?} {path:?}");
        }
    }
});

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
