use super::*;
use crate::{Limits, Options};
use lunarlight_testkit::every_text;

fn glob(text: &str, options: Options) -> Glob {
    Glob::with(text, options).unwrap()
}

fn slots() -> Options {
    Options::new().slots(true)
}

/// `glob` filled from its own captures of `path`, with `values`.
fn filled(glob: &Glob, path: &str, values: &[(&str, &str)]) -> Result<String, Error> {
    glob.fill(&glob.captures(path).unwrap(), values)
}

#[test]
fn a_slot_given_a_value_writes_the_path_again_with_it() {
    let docs = glob("docs/{locale}/**", slots());
    assert_eq!(
        filled(&docs, "docs/en/a/b.md", &[("locale", "nl")]),
        Ok("docs/nl/a/b.md".to_owned())
    );
    let lang = glob("lang/{locale}/{locale}.po", slots());
    assert_eq!(
        filled(&lang, "lang/en/en.po", &[("locale", "pt-BR")]),
        Ok("lang/pt-BR/pt-BR.po".to_owned())
    );
    // A value for a name the glob has no slot of is passed over, and the
    // first value for a name is the one taken.
    assert_eq!(
        filled(
            &docs,
            "docs/en/a.md",
            &[("module", "x"), ("locale", "de"), ("locale", "fr")]
        ),
        Ok("docs/de/a.md".to_owned())
    );
}

#[test]
fn without_values_a_path_is_written_back_as_it_was() {
    for (written, path, options) in [
        ("src/**/*.rs", "src/a/b/c.rs", Options::new()),
        ("src/**/*.rs", "src/c.rs", Options::new()),
        ("**", "a/b", Options::new()),
        ("lang/??/*.php", "lang/nl/auth.php", Options::new()),
        ("a\\*[b-c]{s}", "a*bxy", slots().classes(true).escapes(true)),
        ("v*", "v1/2", Options::new().segments(false)),
        ("a/b", "a/b", Options::new()),
    ] {
        let read = glob(written, options);
        assert_eq!(filled(&read, path, &[]), Ok(path.to_owned()), "{written}");
    }
}

#[test]
fn captures_of_another_glob_fill_one_with_its_wildcards_in_order() {
    let found = glob("lang/{locale}/*.php", slots());
    let captures = found.captures("lang/en/auth.php").unwrap();
    let moved = glob("resources/lang/{locale}/*.php", slots());
    assert_eq!(
        moved.fill(&captures, &[("locale", "nl")]),
        Ok("resources/lang/nl/auth.php".to_owned())
    );
    // Fewer captures than wildcards: a run takes nothing, a `?` cannot.
    let fewer = glob("a/*/*/**", slots());
    assert_eq!(fewer.fill(&captures, &[]), Ok("a/en/auth/".to_owned()));
    let literal = Glob::new("x").unwrap();
    let none = literal.captures("x").unwrap();
    assert_eq!(
        glob("*/**/{s}", slots()).fill(&none, &[]),
        Ok("/".to_owned())
    );
    let one = Glob::new("?").unwrap();
    assert_eq!(one.fill(&none, &[]), Err(Error::Unfilled));
    let class = glob("[ab]", Options::new().classes(true));
    assert_eq!(class.fill(&none, &[]), Err(Error::Unfilled));
}

#[test]
fn a_text_a_wildcard_does_not_take_is_refused() {
    let docs = glob("docs/{locale}/*.md", slots());
    assert_eq!(
        filled(&docs, "docs/en/a.md", &[("locale", "pt/BR")]),
        Err(Error::Slash)
    );
    let bounded = glob("{s}", slots().limits(Limits::new().slot(3)));
    assert_eq!(
        filled(&bounded, "abc", &[("s", "abc")]),
        Ok("abc".to_owned())
    );
    assert_eq!(
        filled(&bounded, "abc", &[("s", "abcé")]),
        Err(Error::SlotTooLong { length: 5, most: 3 })
    );
    // Over a name a `/` is a character like any other.
    let name = glob("{branch}", slots().segments(false));
    assert_eq!(
        filled(&name, "main", &[("branch", "review/1")]),
        Ok("review/1".to_owned())
    );
    // Captures of a glob whose wildcards take more than these do.
    let wide = Glob::with("*", Options::new().segments(false)).unwrap();
    let held = |path: &'static str| wide.captures(path).unwrap();
    for (written, path, refused) in [
        ("*", "a/b", Error::Slash),
        ("?", "/", Error::Slash),
        ("?", "ab", Error::Untaken),
        ("?", "", Error::Untaken),
        ("**/x", "ab", Error::Untaken),
        ("{s}", "a/b", Error::Slash),
    ] {
        let read = glob(written, slots());
        assert_eq!(
            read.fill(&held(path), &[]),
            Err(refused),
            "{written} {path}"
        );
    }
    let class = glob("[a-c]", Options::new().classes(true));
    assert_eq!(class.fill(&held("b"), &[]), Ok("b".to_owned()));
    assert_eq!(class.fill(&held("d"), &[]), Err(Error::Untaken));
    assert_eq!(class.fill(&held("/"), &[]), Err(Error::Slash));
    let deep = glob("**/x", Options::new());
    assert_eq!(deep.fill(&held("a/b/"), &[]), Ok("a/b/x".to_owned()));
    assert_eq!(deep.fill(&held(""), &[]), Ok("x".to_owned()));
    let rest = glob("x/**", Options::new());
    assert_eq!(rest.fill(&held("a/b"), &[]), Ok("x/a/b".to_owned()));
}

#[test]
fn a_confined_glob_writes_no_path_that_leaves_its_root() {
    let confined = glob("{dir}/x", slots().confined(true));
    assert_eq!(
        filled(&confined, "a/x", &[("dir", "..")]),
        Err(Error::Parent)
    );
    assert_eq!(
        filled(&confined, "a/x", &[("dir", "b")]),
        Ok("b/x".to_owned())
    );
    let open = glob("{dir}/x", slots());
    assert_eq!(
        filled(&open, "a/x", &[("dir", "..")]),
        Ok("../x".to_owned())
    );
}

#[test]
fn a_word_is_written_whole_with_what_ends_it_after_it() {
    let title = glob("* to {to:word}*", slots().segments(false));
    assert_eq!(
        filled(&title, "bump a to 1.2 now", &[("to", "2.0")]),
        Ok("bump a to 2.0 now".to_owned())
    );
    assert_eq!(
        filled(&title, "bump a to 1.2", &[("to", "v/2")]),
        Ok("bump a to v/2".to_owned())
    );
    for value in ["", "2 0", "2\u{a0}0"] {
        assert_eq!(
            filled(&title, "bump a to 1.2", &[("to", value)]),
            Err(Error::Untaken),
            "{value:?}"
        );
    }
    // What follows a word may not go on with it.
    let glued = glob("{a:word}x", slots());
    let spaced_out = glob("{a:word} x", slots());
    let captures = spaced_out.captures("1 x").unwrap();
    assert_eq!(glued.fill(&captures, &[]), Err(Error::Untaken));
    let spaced = glob("{a:word} {b:word}", slots());
    assert_eq!(spaced.fill(&captures, &[("b", "y")]), Ok("1 y".to_owned()));
    let ended = glob("{a:word}/x", slots());
    assert_eq!(ended.fill(&captures, &[]), Ok("1/x".to_owned()));
    // Over paths, it holds no `/`; with no text, it cannot be written.
    let path = glob("{dir:word}/x", slots());
    assert_eq!(filled(&path, "a/x", &[("dir", "a/b")]), Err(Error::Slash));
    let literal = glob("x", slots());
    let none = literal.captures("x").unwrap();
    assert_eq!(path.fill(&none, &[]), Err(Error::Unfilled));
    assert_eq!(path.fill(&none, &[("dir", "b")]), Ok("b/x".to_owned()));
    // It is of any length.
    let long = "x".repeat(4096);
    assert_eq!(
        filled(&path, "a/x", &[("dir", &long)]),
        Ok(format!("{long}/x"))
    );
}

/// Every short glob of words writes back each short path it captures, and
/// given a value for its words writes a path it matches or says why it
/// cannot.
#[test]
fn every_short_glob_of_words_writes_back_what_it_captured() {
    let globs = every_text(&["a", " ", "/", "*", "?", "{w:word}"], 3);
    let paths = every_text(&["a", " ", "/"], 4);
    for options in [Options::new(), Options::new().segments(false)] {
        for written in &globs {
            let read = glob(written, options.slots(true));
            for path in &paths {
                let Some(captures) = read.captures(path) else {
                    continue;
                };
                assert_eq!(read.fill(&captures, &[]), Ok(path.clone()), "{written:?}");
                for value in ["", "b", "a b", "a/"] {
                    match read.fill(&captures, &[("w", value)]) {
                        Ok(again) => assert!(read.matches(&again), "{written:?} {again:?}"),
                        Err(error) => assert!(
                            matches!(error, Error::Slash | Error::Untaken),
                            "{written:?} {path:?} {value:?} {error:?}"
                        ),
                    }
                }
            }
        }
    }
}

/// Every short glob writes back each short path it captures, and given a
/// value for its slots writes a path it matches or says why it cannot.
#[test]
fn every_short_glob_writes_back_what_it_captured() {
    let globs = every_text(&["a", "/", "*", "?", "**", "{s}", "[ab]"], 3);
    let paths = every_text(&["a", "b", "/"], 4);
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
                let Some(captures) = read.captures(path) else {
                    continue;
                };
                assert_eq!(read.fill(&captures, &[]), Ok(path.clone()), "{written:?}");
                for value in ["", "b", "ab", "a/"] {
                    match read.fill(&captures, &[("s", value)]) {
                        Ok(again) => assert!(read.matches(&again), "{written:?} {again:?}"),
                        Err(error) => assert!(
                            matches!(error, Error::Slash | Error::SlotTooLong { .. }),
                            "{written:?} {path:?} {value:?} {error:?}"
                        ),
                    }
                }
            }
        }
    }
}
