use super::*;
use crate::{Error, Options};

/// Every text of at most `most` of the characters `alphabet`.
fn texts(alphabet: &[char], most: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = all.clone();
    for _ in 0..most {
        last = last
            .iter()
            .flat_map(|text| alphabet.iter().map(move |next| format!("{text}{next}")))
            .collect();
        all.extend(last.iter().cloned());
    }
    all
}

#[test]
fn a_beginning_could_match_exactly_where_some_short_path_that_begins_so_matches() {
    let ends = texts(&['a', 'b', '/'], 4);
    let beginnings = texts(&['a', 'b', '/'], 2);
    for options in [
        Options::new(),
        Options::new().deep(false),
        Options::new().segments(false),
    ] {
        for written in texts(&['a', '*', '?', '/'], 4) {
            let glob = Glob::with(&written, options).unwrap();
            for beginning in &beginnings {
                let some = ends
                    .iter()
                    .any(|end| glob.matches(&format!("{beginning}{end}")));
                assert_eq!(glob.could_match(beginning), some, "{written} {beginning}");
            }
        }
    }
}

#[test]
fn a_class_that_takes_nothing_is_passed_by_no_path() {
    let classes = Options::new().classes(true);
    let could = |glob: &str, options: Options, beginning: &str| {
        Glob::with(glob, options).unwrap().could_match(beginning)
    };
    assert!(!could("a*[z-a]b*", classes, ""));
    assert!(!could("a*[z-a]b*", classes, "ab"));
    assert!(could("a[b-c]", classes, "a"));
    // A class that takes a `/` alone takes nothing over paths.
    let slash = "a[!\0-.0-\u{10ffff}]";
    assert!(!could(slash, classes, "a"));
    assert!(could(slash, classes.segments(false), "a"));
}

#[test]
fn a_question_is_itself_where_it_is_no_wildcard() {
    let itself = Glob::with("a?c", Options::new().questions(false)).unwrap();
    assert!(itself.is_literal());
    assert!(itself.matches("a?c") && !itself.matches("abc"));
    assert!(Glob::new("a?c").unwrap().matches("abc"));
    let kept = Options::new().questions(false).questions(true);
    assert_eq!(kept, Options::new());
}

#[test]
fn a_confined_glob_matches_nothing_that_begins_outside_its_root() -> Result<(), Error> {
    let confined = Glob::with("**", Options::new().confined(true))?;
    for inside in ["", "a/", "..", "a/..", "a/...", "a..", "..a/"] {
        assert!(confined.could_match(inside), "{inside}");
    }
    for outside in ["/", "../", "a/../", "a/../..", "\\", "a\\..", "C:", "c:.."] {
        assert!(!confined.could_match(outside), "{outside}");
        assert!(Glob::new("**")?.could_match(outside), "{outside}");
    }
    Ok(())
}
