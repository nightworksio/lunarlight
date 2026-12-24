use std::collections::HashSet;
use std::ops::Range;

use super::*;
use crate::{Limits, MOST_SLOT, Options};
use lunarlight_testkit::every_text;

fn glob(text: &str, options: Options) -> Glob {
    Glob::with(text, options).unwrap()
}

fn slots() -> Options {
    Options::new().slots(true)
}

/// What each wildcard took, each as the word for it and its text: `None`
/// where the path does not match.
fn taken(glob: &Glob, path: &str) -> Option<Vec<(String, String)>> {
    let captures = glob.captures(path)?;
    assert!(glob.matches(path), "{glob:?} {path:?}");
    Some(words(&captures))
}

fn words(captures: &Captures<'_>) -> Vec<(String, String)> {
    captures
        .iter()
        .map(|capture| (word(capture.wildcard()), capture.as_str().to_owned()))
        .collect()
}

fn word(wildcard: Wildcard<'_>) -> String {
    match wildcard {
        Wildcard::Star => "*".into(),
        Wildcard::One => "?".into(),
        Wildcard::Class => "[]".into(),
        Wildcard::Deep => "**".into(),
        Wildcard::Slot(name) => format!("{{{name}}}"),
    }
}

/// A match whose wildcards took what `pairs` say, each by its word.
fn took(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let pairs = pairs
        .iter()
        .map(|(wildcard, text)| ((*wildcard).to_owned(), (*text).to_owned()));
    pairs.collect()
}

#[test]
fn each_wildcard_says_what_it_took() {
    let rust = glob("src/**/*.rs", Options::new());
    assert_eq!(
        taken(&rust, "src/a/b/c.rs"),
        Some(took(&[("**", "a/b/"), ("*", "c")]))
    );
    assert_eq!(
        taken(&rust, "src/c.rs"),
        Some(took(&[("**", ""), ("*", "c")]))
    );
    assert_eq!(taken(&rust, "tests/c.rs"), None);
    let lang = glob("lang/??/*.php", Options::new());
    assert_eq!(
        taken(&lang, "lang/nl/auth.php"),
        Some(took(&[("?", "n"), ("?", "l"), ("*", "auth")]))
    );
    let everything = glob("**", Options::new());
    assert_eq!(taken(&everything, "a/b"), Some(took(&[("**", "a/b")])));
    let below = glob("a/**", Options::new());
    assert_eq!(taken(&below, "a/x/y"), Some(took(&[("**", "x/y")])));
    let class = glob("[a-c]?", Options::new().classes(true));
    assert_eq!(taken(&class, "bz"), Some(took(&[("[]", "b"), ("?", "z")])));
    let literal = glob("a/b", Options::new());
    let none = literal.captures("a/b").unwrap();
    assert!(none.is_empty());
    assert_eq!(none.len(), 0);
    assert_eq!(literal.captures("a/c"), None);
}

#[test]
fn a_word_takes_the_whole_run_up_to_white_space_a_slash_or_the_end() {
    let title = glob("* to {to:word}*", slots().segments(false));
    assert_eq!(
        taken(&title, "bump a to 1.2 now"),
        Some(took(&[("*", "bump a"), ("{to}", "1.2"), ("*", " now")]))
    );
    assert_eq!(
        taken(&title, "a to b to 3/4"),
        Some(took(&[("*", "a"), ("{to}", "b"), ("*", " to 3/4")]))
    );
    // Never part of a run, and never nothing.
    let tight = glob("{a:word}..{b:word}", slots().segments(false));
    assert_eq!(taken(&tight, "1..2"), None);
    assert_eq!(taken(&glob("x{w:word}", slots()), "x"), None);
    for space in ["\t", "\u{a0}", "\u{2003}"] {
        let path = format!("a{space}b");
        assert_eq!(
            taken(&glob("{w:word}*", slots()), &path),
            Some(took(&[("{w}", "a"), ("*", &path[1..])])),
            "{space:?}"
        );
    }
    // Over paths, a `/` ends it as white space does; over a name it is a
    // character like any other.
    let path = glob("{w:word}/*", slots());
    assert_eq!(
        taken(&path, "a.b/c"),
        Some(took(&[("{w}", "a.b"), ("*", "c")]))
    );
    let name = glob("{w:word}", slots().segments(false));
    assert_eq!(taken(&name, "a/b"), Some(took(&[("{w}", "a/b")])));
    assert_eq!(taken(&glob("{w:word}", slots()), "a/b"), None);
    // It is a slot to what is captured, never asked, and of any length.
    let long = "x".repeat(MOST_SLOT * 4);
    let word = glob("{w:word}", slots());
    let captured = word.captures_with(&long, |_| false).unwrap();
    assert_eq!(captured.named("w"), Some(long.as_str()));
    assert_eq!(
        captured.get(0).map(|c| c.wildcard()),
        Some(Wildcard::Slot("w"))
    );
    assert!(word.matches(&long));
    // Written otherwise, the braces stand for themselves.
    for written in ["{w:words}", "{w:word", "{:word}", "{w:Word}", "{w word}"] {
        let read = glob(written, slots());
        assert!(read.is_literal(), "{written:?}");
        assert!(read.matches(written), "{written:?}");
    }
    assert!(glob("{w:word}", Options::new()).is_literal());
}

/// A word costs what a `*` costs: the places a walk reaches grow with the
/// path's length times the glob's, where a slot's grow with the square of
/// the path's.
#[test]
fn a_word_is_walked_in_time_in_proportion_to_the_path() {
    let options = slots()
        .segments(false)
        .limits(Limits::new().slot(MOST_SLOT * 64));
    let words = glob("*{a:word}*{b:word}*{c:word}", options);
    let slots = glob("*{a}*{b}*{c}", options);
    for (short, long) in [("x", "x".repeat(4096)), ("x y", "x y ".repeat(1024))] {
        let one = words.steps(short).max(1);
        for path in [&long[..1024], &long[..2048], long.as_str()] {
            let steps = words.steps(path);
            let tokens = words.tokens.len().saturating_add(1);
            let bound = tokens
                .saturating_mul(path.len().saturating_add(1))
                .saturating_mul(4);
            assert!(steps >= path.len(), "{steps} {path:?}");
            assert!(
                steps <= bound,
                "{steps} past {bound} for {} bytes",
                path.len()
            );
            assert!(steps > one);
        }
    }
    // A slot, asked of where it started, keeps a place for each start.
    let path = "x".repeat(1024);
    let quadratic = path.len().saturating_mul(path.len()) / 2;
    assert!(slots.steps(&path) > quadratic, "{}", slots.steps(&path));
    assert!(words.steps(&path).saturating_mul(64) < quadratic);
}

#[test]
fn each_wildcard_takes_as_little_as_the_rest_lets_it_the_first_first() {
    let dotted = glob("*.*", Options::new());
    assert_eq!(
        taken(&dotted, "a.b.c"),
        Some(took(&[("*", "a"), ("*", "b.c")]))
    );
    let twice = glob("**/**", Options::new());
    assert_eq!(
        taken(&twice, "a/b"),
        Some(took(&[("**", ""), ("**", "a/b")]))
    );
    let runs = glob("*a*", Options::new());
    assert_eq!(taken(&runs, "bab"), Some(took(&[("*", "b"), ("*", "b")])));
    assert_eq!(taken(&runs, "aaa"), Some(took(&[("*", ""), ("*", "aa")])));
    let stars = glob("a***b", Options::new());
    assert_eq!(taken(&stars, "axyb"), Some(took(&[("*", "xy")])));
}

#[test]
fn a_deep_segment_is_a_star_where_it_is_not_deep() {
    let flat = glob("org/**", Options::new().deep(false));
    assert_eq!(taken(&flat, "org/repo"), Some(took(&[("*", "repo")])));
    assert_eq!(taken(&flat, "org/a/b"), None);
    let name = glob("v*/**", Options::new().segments(false));
    assert_eq!(
        taken(&name, "v1/a/b"),
        Some(took(&[("*", "1"), ("*", "a/b")]))
    );
}

#[test]
fn a_capture_says_where_in_the_path_it_is() {
    let accents = glob("é/*.?", Options::new());
    let captures = accents.captures("é/ça.ü").unwrap();
    let star = captures.get(0).unwrap();
    assert_eq!(star.wildcard(), Wildcard::Star);
    assert_eq!((star.as_str(), star.range()), ("ça", 3..6));
    let one = captures.get(1).unwrap();
    assert_eq!((one.as_str(), one.range()), ("ü", 7..9));
    assert_eq!(captures.get(2), None);
    assert_eq!(captures.len(), 2);
    assert!(!captures.is_empty());
}

#[test]
fn a_confined_glob_captures_nothing_of_a_path_that_leaves() {
    let confined = glob("*/x", Options::new().confined(true));
    assert_eq!(confined.captures("../x"), None);
    assert_eq!(taken(&confined, "a/x"), Some(took(&[("*", "a")])));
}

/// The languages the predicate of these tests knows.
fn language(candidate: Candidate<'_>) -> bool {
    candidate.name() == "locale" && ["nl", "pt", "pt.BR", "zh-Hant"].contains(&candidate.as_str())
}

#[test]
fn a_slot_takes_only_what_its_predicate_accepts() {
    let lang = glob("lang/{locale}/*.php", slots());
    let found = lang.captures_with("lang/nl/auth.php", language).unwrap();
    assert_eq!(found.named("locale"), Some("nl"));
    assert_eq!(found.named("module"), None);
    assert_eq!(
        words(&found),
        [
            ("{locale}".into(), "nl".into()),
            ("*".into(), "auth".into())
        ]
    );
    assert_eq!(lang.captures_with("lang/vendor/x.php", language), None);
    // Without a predicate, a slot takes what a star would.
    let vendor = lang.captures("lang/vendor/x.php").unwrap();
    assert_eq!(vendor.named("locale"), Some("vendor"));
    assert!(lang.matches("lang/vendor/x.php"));
}

#[test]
fn a_slot_is_asked_with_what_follows_it() {
    let bump = glob("update {package} to {to}*", slots().segments(false));
    // A version is the whole run up to white space or the end.
    let version = |candidate: Candidate<'_>| {
        let after = candidate.after();
        candidate.name() != "to"
            || (!candidate.as_str().is_empty()
                && !candidate.as_str().contains(char::is_whitespace)
                && (after.is_empty() || after.starts_with(char::is_whitespace)))
    };
    let found = bump
        .captures_with("update x to v2.1 (major)", version)
        .unwrap();
    assert_eq!(found.named("to"), Some("v2.1"));
    assert_eq!(found.named("package"), Some("x"));
    assert_eq!(
        bump.captures_with("update x to v2.1", version)
            .and_then(|found| found.named("to")),
        Some("v2.1")
    );
    // Without it, the slot takes as little as it may.
    assert_eq!(
        bump.captures("update x to v2.1 (major)")
            .and_then(|found| found.named("to")),
        Some("")
    );
    let mut asked = Vec::new();
    let placed = glob("a{s}c", slots());
    let _ = placed.captures_with("abbc", |candidate| {
        let (text, after) = (candidate.as_str().to_owned(), candidate.after().to_owned());
        asked.push((text, candidate.range(), after));
        true
    });
    let asked: Vec<(&str, Range<usize>, &str)> = asked
        .iter()
        .map(|(text, range, after)| (text.as_str(), range.clone(), after.as_str()))
        .collect();
    // The walk goes on to the end of the path, and asks of each text once.
    assert_eq!(
        asked,
        [
            ("", 1..1, "bbc"),
            ("b", 1..2, "bc"),
            ("bb", 1..3, "c"),
            ("bbc", 1..4, "")
        ]
    );
}

#[test]
fn a_slot_is_tried_longer_where_a_shorter_text_is_refused() {
    let named = glob("{locale}.*", slots());
    let both = |text: &str| text == "pt.BR";
    let found = named
        .captures_with("pt.BR.json", |candidate| both(candidate.as_str()))
        .unwrap();
    assert_eq!(found.named("locale"), Some("pt.BR"));
    assert_eq!(found.get(1).map(|capture| capture.as_str()), Some("json"));
    let first = named.captures_with("pt.BR.json", language).unwrap();
    assert_eq!(first.named("locale"), Some("pt"));
    assert_eq!(named.captures_with("de.json", language), None);
}

#[test]
fn a_slot_stays_within_its_segment_over_paths_and_not_over_a_name() {
    let over_paths = glob("{locale}", slots());
    assert_eq!(over_paths.captures("pt/BR"), None);
    assert!(!over_paths.matches("pt/BR"));
    let over_a_name = glob("{branch}", slots().segments(false));
    let found = over_a_name.captures("review/1").unwrap();
    assert_eq!(found.named("branch"), Some("review/1"));
}

#[test]
fn a_slot_is_named_by_letters_digits_and_underscores_or_is_no_slot() {
    for written in ["{}", "{a,b}", "{a-b}", "{a", "{é}", "{a/b}"] {
        let literal = glob(written, slots());
        assert!(literal.is_literal(), "{written}");
        assert!(literal.matches(written), "{written}");
    }
    let named = glob("{Locale_2}", slots());
    assert_eq!(
        words(&named.captures("x").unwrap()),
        [("{Locale_2}".into(), "x".into())]
    );
    // Off by default, and an escaped brace opens nothing.
    assert!(glob("{a}", Options::new()).is_literal());
    let escaped = glob("\\{a}", slots().escapes(true));
    assert!(escaped.is_literal());
    assert!(escaped.matches("{a}"));
    let class = glob("[{]a}", slots().classes(true));
    assert_eq!(taken(&class, "{a}"), Some(took(&[("[]", "{")])));
}

#[test]
fn two_slots_of_one_name_are_each_asked_of() {
    let twice = glob("{locale}/{locale}.po", slots());
    let found = twice.captures_with("nl/pt.po", language).unwrap();
    assert_eq!(found.named("locale"), Some("nl"));
    assert_eq!(found.get(1).map(|capture| capture.as_str()), Some("pt"));
    assert_eq!(twice.captures_with("nl/de.po", language), None);
}

#[test]
fn a_slot_takes_no_more_than_its_bound() {
    let bounded = glob("{s}", slots().limits(Limits::new().slot(3)));
    assert_eq!(taken(&bounded, "abc"), Some(took(&[("{s}", "abc")])));
    assert_eq!(bounded.captures("abcd"), None);
    assert!(!bounded.matches("abcd"));
    // The bound is in bytes.
    assert_eq!(
        bounded.captures("aé"),
        Some(bounded.captures("aé").unwrap())
    );
    assert_eq!(bounded.captures("aéb"), None);
    let longest = glob("{s}.txt", slots());
    let name = "a".repeat(MOST_SLOT);
    assert!(longest.matches(&format!("{name}.txt")));
    assert!(!longest.matches(&format!("{name}a.txt")));
    assert_eq!(Limits::new().most_slot(), MOST_SLOT);
    let shorter = glob("a{s}", slots().limits(Limits::new().slot(0)));
    assert!(shorter.matches("a"));
    assert!(!shorter.matches("ab"));
}

#[test]
fn a_predicate_is_asked_once_of_each_text_a_slot_may_take() {
    let mut asked = Vec::new();
    let named = glob("{s}*{t}", slots());
    let found = named.captures_with("abcdef", |candidate| {
        let (name, text) = (candidate.name(), candidate.as_str());
        asked.push((name.to_owned(), text.to_owned()));
        name == "s" || text == "ef"
    });
    assert_eq!(
        found.map(|found| words(&found)),
        Some(took(&[("{s}", ""), ("*", "abcd"), ("{t}", "ef")]))
    );
    // Each text but the empty one is in one place of the path alone, and is
    // asked of once. `{s}` may take each of the 7 texts that start the
    // path, and `{t}` each of the 28 that start anywhere and end anywhere
    // after: every one of them once.
    let written: Vec<&(String, String)> =
        asked.iter().filter(|(_, text)| !text.is_empty()).collect();
    let distinct: HashSet<&&(String, String)> = written.iter().collect();
    assert_eq!(distinct.len(), written.len(), "{asked:?}");
    assert_eq!(asked.len(), 7 + 28, "{asked:?}");
    // `{s}` is asked first, of nothing, which it accepts.
    assert_eq!(asked.first(), Some(&("s".to_owned(), String::new())));
}

#[test]
fn a_glob_with_slots_is_known_by_its_wildcards() {
    let lang = glob("lang/{locale}/messages.po", slots());
    assert_eq!(lang.base(), "lang");
    assert_eq!(lang.depth(), Some(3));
    assert!(!lang.is_literal());
    assert_eq!(lang.literal_characters(), "lang//messages.po".len());
    let star = glob("lang/*/messages.po", Options::new());
    assert!(lang.overlaps(&star));
    assert!(star.overlaps(&lang));
    let other = glob("lang/{locale}/other.po", slots());
    assert!(!lang.overlaps(&other));
    let deeper = glob("lang/a/b/messages.po", Options::new());
    assert!(!lang.overlaps(&deeper));
    assert!(glob("{a}", slots()).overlaps(&glob("", Options::new())));
}

/// A trail as long as a glob of many wildcards, dropped where the stack is
/// small: each of its steps is dropped in turn, not within the one after it.
#[test]
fn a_long_trail_is_dropped_without_running_out_of_stack() {
    let long = 50_000;
    let text = "?".repeat(long);
    let path = "a".repeat(long);
    let thread = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let limits = Limits::new().bytes(long);
            let ones = glob(&text, Options::new().limits(limits));
            ones.captures(&path).map(|found| found.len())
        })
        .unwrap();
    assert_eq!(thread.join().unwrap(), Some(long));
}

#[test]
fn a_long_run_of_stars_is_captured_at_once() {
    let stars = format!("{}b", "*a".repeat(500));
    let star = glob(&stars, Options::new());
    let path = "a".repeat(2000);
    assert_eq!(star.captures(&path), None);
    let ended = format!("{path}b");
    let found = star.captures(&ended).unwrap();
    assert_eq!(found.len(), 500);
    assert!(
        found
            .iter()
            .take(499)
            .all(|capture| capture.as_str().is_empty())
    );
    assert_eq!(
        found.get(499).map(|capture| capture.as_str().len()),
        Some(1500)
    );
}

/// What a glob's wildcards take, worked out from the definition by trying
/// every split, the shortest first for the first wildcard first: slow, and
/// plainly right.
fn reference(
    glob: &Glob,
    path: &str,
    accepts: &dyn Fn(&str, &str, &str) -> bool,
) -> Option<Vec<(String, String)>> {
    fn walk(
        glob: &Glob,
        place: usize,
        rest: &str,
        accepts: &dyn Fn(&str, &str, &str) -> bool,
    ) -> Option<Vec<(String, String)>> {
        let Some(token) = glob.tokens.get(place) else {
            return rest.is_empty().then(Vec::new);
        };
        let within = |text: &str| !glob.segments || !text.contains('/');
        // Each text the token may take, the shortest first, with the place
        // after it.
        let ends: Vec<usize> = rest
            .char_indices()
            .map(|(at, _)| at)
            .chain([rest.len()])
            .collect();
        let one = rest.chars().next();
        let after = place.saturating_add(1);
        let (texts, past): (Vec<&str>, usize) = match *token {
            Token::Char(wanted) => {
                return (one == Some(wanted))
                    .then(|| walk(glob, after, &rest[wanted.len_utf8()..], accepts))
                    .flatten();
            }
            Token::One => (
                one.filter(|one| within(&one.to_string()))
                    .map(|one| &rest[..one.len_utf8()])
                    .into_iter()
                    .collect(),
                after,
            ),
            Token::Class(class) => (
                one.filter(|one| glob.classes[class].takes(*one, glob.segments))
                    .map(|one| &rest[..one.len_utf8()])
                    .into_iter()
                    .collect(),
                after,
            ),
            Token::Star => (
                ends.iter()
                    .map(|end| &rest[..*end])
                    .filter(|text| within(text))
                    .collect(),
                after,
            ),
            Token::Rest => (ends.iter().map(|end| &rest[..*end]).collect(), after),
            Token::Skip(past) => (
                ends.iter()
                    .map(|end| &rest[..*end])
                    .filter(|text| text.is_empty() || text.ends_with('/'))
                    .collect(),
                past,
            ),
            Token::Slot(slot) => {
                let name = &glob.slots[slot];
                (
                    ends.iter()
                        .map(|end| &rest[..*end])
                        .filter(|text| {
                            within(text)
                                && text.len() <= glob.slot
                                && accepts(name, text, &rest[text.len()..])
                        })
                        .collect(),
                    after,
                )
            }
            Token::Word(_) => {
                // The whole run of what a word takes, and no part of it.
                let end = rest
                    .char_indices()
                    .find(|(_, character)| !in_word(*character, glob.segments))
                    .map_or(rest.len(), |(at, _)| at);
                ((end > 0).then(|| &rest[..end]).into_iter().collect(), after)
            }
        };
        let name = match *token {
            Token::One => "?".to_owned(),
            Token::Class(_) => "[]".to_owned(),
            Token::Star => "*".to_owned(),
            Token::Rest | Token::Skip(_) => "**".to_owned(),
            Token::Slot(slot) | Token::Word(slot) => format!("{{{}}}", glob.slots[slot]),
            Token::Char(_) => unreachable!(),
        };
        texts.into_iter().find_map(|text| {
            let mut found = walk(glob, past, &rest[text.len()..], accepts)?;
            found.insert(0, (name.clone(), text.to_owned()));
            Some(found)
        })
    }
    if glob.confined && stays_below(path).is_err() {
        return None;
    }
    walk(glob, 0, path, accepts)
}

/// Every short glob of words beside other wildcards against every short
/// path with white space in it: what the walk captures is what trying every
/// split finds first, and a word is never asked.
#[test]
fn every_short_glob_of_words_captures_what_trying_every_split_finds_first() {
    let globs = every_text(&["a", " ", "/", "*", "?", "{w:word}", "{s}"], 3);
    let paths = every_text(&["a", " ", "/"], 4);
    let mut found: usize = 0;
    for options in [Options::new(), Options::new().segments(false)] {
        let options = options.slots(true);
        for written in &globs {
            let read = glob(written, options);
            for path in &paths {
                let expected = reference(&read, path, &|_, _, _| true);
                let asked = |candidate: Candidate<'_>| {
                    assert_eq!(candidate.name(), "s", "{written:?} {path:?}");
                    true
                };
                let captured = read.captures_with(path, asked).map(|found| words(&found));
                assert_eq!(captured, expected, "{written:?} {path:?} {options:?}");
                assert_eq!(
                    read.matches(path),
                    expected.is_some(),
                    "{written:?} {path:?}"
                );
                found = found.saturating_add(usize::from(expected.is_some()));
            }
        }
    }
    assert!(found > 1_000, "{found}");
}

/// Every short glob of each wildcard against every short path: what the
/// walk captures is what trying every split finds first, and it matches
/// where it captures.
#[test]
fn every_short_glob_captures_what_trying_every_split_finds_first() {
    // `{n}` takes no `b`, and nothing that a `b` follows.
    let accepts = |name: &str, text: &str, after: &str| {
        name != "n" || (text != "b" && !after.starts_with('b'))
    };
    let globs = every_text(&["a", "/", "*", "?", "**", "{s}", "{n}", "[ab]"], 3);
    let paths = every_text(&["a", "b", "/"], 4);
    let mut found: usize = 0;
    for options in [
        Options::new(),
        Options::new().deep(false),
        Options::new().segments(false),
        Options::new().limits(Limits::new().slot(1)),
    ] {
        let options = options.slots(true).classes(true);
        for written in &globs {
            let read = glob(written, options);
            for path in &paths {
                let expected = reference(&read, path, &accepts);
                let candidate = |candidate: Candidate<'_>| {
                    assert_eq!(path.get(candidate.range()), Some(candidate.as_str()));
                    assert_eq!(path.get(candidate.range().end..), Some(candidate.after()));
                    accepts(candidate.name(), candidate.as_str(), candidate.after())
                };
                let captured = read
                    .captures_with(path, candidate)
                    .map(|found| words(&found));
                assert_eq!(captured, expected, "{written:?} {path:?} {options:?}");
                let all = reference(&read, path, &|_, _, _| true);
                assert_eq!(read.matches(path), all.is_some(), "{written:?} {path:?}");
                found = found.saturating_add(usize::from(expected.is_some()));
            }
        }
    }
    assert!(found > 2_000, "{found}");
}

#[test]
fn a_skip_past_a_deep_segment_takes_no_character_itself() {
    let deep = glob("**/a", Options::new().deep(true));
    let skip = deep
        .tokens
        .iter()
        .position(|token| matches!(token, Token::Skip(_)))
        .unwrap();
    let spans = deep.spans();
    let mut accepts = |_: Candidate<'_>| true;
    let walk = deep.walk_of("a", &spans, &mut accepts);
    assert_eq!(walk.taken(skip, &Trail::default(), 'a', 1), None);
}
