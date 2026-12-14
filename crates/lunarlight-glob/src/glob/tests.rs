use super::class::LAST;
use super::reference::reference;
use super::*;

fn matches(glob: &str, path: &str) -> bool {
    Glob::new(glob).unwrap().matches(path)
}

fn read(glob: &str, path: &str) -> bool {
    let options = Options::new().classes(true).escapes(true);
    Glob::with(glob, options).unwrap().matches(path)
}

fn within(glob: &str, path: &str) -> bool {
    Glob::with(glob, Options::new().deep(false))
        .unwrap()
        .matches(path)
}

#[test]
fn a_glob_matches_paths_from_the_root() {
    assert!(matches("**/vendor/**", "vendor/a/b.php"));
    assert!(matches("**/vendor/**", "Modules/Tax/vendor/b.php"));
    assert!(!matches("**/vendor/**", "Modules/Tax/vendors/b.php"));
    assert!(!matches("**/vendor/**", "vendor"));
    assert!(matches("**/.*/**", ".claude/x.php"));
    assert!(matches("**/.*/**", "a/.git/x"));
    assert!(!matches("**/.*/**", "a/b.c/x"));
    assert!(matches("**/*.min.js", "public/app.min.js"));
    assert!(matches("**/*.min.js", "app.min.js"));
    assert!(!matches("*.min.js", "public/app.min.js"));
    assert!(matches("lang/??/*.php", "lang/nl/auth.php"));
    assert!(!matches("lang/??/*.php", "lang/nl/x/auth.php"));
    assert!(!matches("lang/?", "lang/"));
    assert!(matches("a/b", "a/b"));
    assert!(!matches("a/b", "a/c"));
    assert!(!matches("a/b", "a/bc"));
}

#[test]
fn a_path_spelt_exactly_matches_and_nothing_longer_or_shorter() {
    assert!(matches("phpunit.xml", "phpunit.xml"));
    assert!(!matches("phpunit.xml", "phpunit.xml.dist"));
    assert!(!matches("phpunit.xml", "app/phpunit.xml"));
    assert!(!matches("phpunit.xml", "phpunitaxml"));
    assert!(matches("docs/#notes+(draft).md", "docs/#notes+(draft).md"));
    assert!(!matches("docs/#notes+(draft).md", "docs/#notess(draft).md"));
    assert!(matches("[ab]\\{x}!", "[ab]\\{x}!"));
    assert!(!matches("[ab]", "a"));
}

#[test]
fn a_star_and_a_question_mark_stay_within_their_segment() {
    assert!(matches("config/*.php", "config/app.php"));
    assert!(matches("config/*.php", "config/.php"));
    assert!(!matches("config/*.php", "config/cache/app.php"));
    assert!(matches("?.php", "a.php"));
    assert!(!matches("?.php", "ab.php"));
    assert!(!matches("a?b", "a/b"));
    assert!(matches("?", "é"));
    assert!(!matches("??", "é"));
    assert!(matches("*", ""));
    assert!(matches("*", ".env"));
}

#[test]
fn a_deep_segment_takes_any_number_of_segments_as_gitignore_reads_it() {
    assert!(matches("bootstrap/**", "bootstrap/app.php"));
    assert!(matches("bootstrap/**", "bootstrap/cache/packages.php"));
    assert!(matches("bootstrap/**", "bootstrap/"));
    assert!(!matches("bootstrap/**", "bootstrap"));
    assert!(!matches("bootstrap/**", "routes/web.php"));
    assert!(matches("**/*.php", "Kernel.php"));
    assert!(matches("**/*.php", "app/Http/Kernel.php"));
    assert!(!matches("**/*.php", "app/Http/Kernel.phpx"));
    for path in ["a/b", "a/x/b", "a/x/y/b"] {
        assert!(matches("a/**/b", path), "{path}");
    }
    assert!(!matches("a/**/b", "a/xb"));
    assert!(!matches("a/**/b", "ab"));
    assert!(matches("**", ""));
    assert!(matches("**", "a/b/c"));
    assert!(matches("**/**/x", "x"));
    assert!(matches("a/**/**/b", "a/b"));
}

#[test]
fn stars_that_are_not_a_whole_segment_are_one_star() {
    assert!(!matches("a**", "a/b/c"));
    assert!(matches("a**", "abc"));
    assert!(matches("***", "abc"));
    assert!(!matches("***", "a/b"));
    assert!(!matches("**a", "x/a"));
}

#[test]
fn without_deep_segments_a_path_matches_with_as_many_segments_as_the_glob() {
    for (claim, matched) in [
        ("org/x", true),
        ("org/plugin-x", true),
        ("org/", true),
        ("org/a/b", false),
        ("org-evil/x", false),
        ("Org/x", false),
        ("org", false),
        ("xorg/x", false),
        ("org/x/", false),
    ] {
        assert_eq!(within("org/*", claim), matched, "{claim}");
    }
    assert!(within("refs/heads/main", "refs/heads/main"));
    assert!(!within("refs/heads/main", "refs/heads/main2"));
    assert!(!within("refs/heads/main2", "refs/heads/main"));
    assert!(within("refs/tags/v?.*", "refs/tags/v1.2"));
    assert!(!within("refs/tags/v?.*", "refs/tags/v12.2"));
    assert!(within("*", "1234"));
    assert!(!within("*", "a/b"));
    assert!(within("*/*", "a/b"));
    assert!(within("**", "abc"));
    assert!(!within("**", "a/b"));
    assert!(!within("org/**", "org/a/b"));
}

#[test]
fn a_star_stands_for_any_run_and_a_question_mark_for_one_character() {
    for (glob, text, matched) in [
        ("*.*.*", "2.11.7", true),
        ("*.*.*", "v1.0.0-rc.1", true),
        ("*.*.*", "latest", false),
        ("*.*.*", "2.11", false),
        ("*.*.*", "..", true),
        ("v?.?", "v1.2", true),
        ("v?.?", "v10.2", false),
        ("v?.?", "v1.", false),
        ("", "", true),
        ("", "1", false),
        ("**", "", true),
        ("*a*", "aa", true),
        ("*a*", "bbb", false),
        ("*-alpine", "2.11.7-builder-alpine", true),
        ("*-alpine", "2.11.7-alpine3", false),
        ("a?c", "abc", true),
        ("a?c", "ac", false),
        ("abc", "abd", false),
        ("a*b*c", "aXXbYc", true),
        ("a*b*c", "aXXcYb", false),
    ] {
        assert_eq!(within(glob, text), matched, "{glob} {text}");
    }
}

#[test]
fn a_long_run_of_stars_is_answered_at_once() {
    let glob = "*a".repeat(1024);
    assert!(!within(&glob, &"a".repeat(1023)));
    assert!(within(&glob, &"a".repeat(1024)));
    let deep = "**/".repeat(1365);
    let deep = format!("{deep}b");
    let path = "a/".repeat(2000);
    assert!(!matches(&deep, &path));
    assert!(matches(&deep, &format!("{path}b")));
}

#[test]
fn a_glob_longer_than_is_read_is_refused() {
    let longest = "a".repeat(MOST_BYTES);
    assert!(Glob::new(&longest).is_ok());
    let longer = format!("{longest}a");
    assert_eq!(
        Glob::new(&longer),
        Err(Error::TooLong {
            length: MOST_BYTES + 1,
            most: MOST_BYTES,
        })
    );
    // A caller raises the bound for globs longer than a path, or lowers it.
    let raised = Options::new().limits(Limits::new().bytes(MOST_BYTES * 4));
    assert!(Glob::with(&longer, raised).unwrap().matches(&longer));
    let lowered = Options::new().limits(Limits::default().bytes(3));
    assert_eq!(
        Glob::with("abcd", lowered),
        Err(Error::TooLong { length: 4, most: 3 })
    );
    assert_eq!(Limits::new().most_bytes(), MOST_BYTES);
    assert_eq!(Limits::new().bytes(9).most_bytes(), 9);
}

#[test]
fn a_glob_knows_the_directory_its_paths_are_in_and_how_deep_they_go() {
    for (glob, base, depth) in [
        ("packages/*", "packages", Some(2)),
        ("src/Modules/*/Package?", "src/Modules", Some(4)),
        ("libs/money", "libs/money", Some(2)),
        ("*/packages", "", Some(2)),
        ("modules/**/composer.json", "modules", None),
        ("modules/**", "modules", None),
        ("", "", Some(1)),
        ("a/b/", "a/b/", Some(3)),
    ] {
        let read = Glob::new(glob).unwrap();
        assert_eq!((read.base(), read.depth()), (base, depth), "{glob}");
    }
    let flat = Glob::with("org/**", Options::new().deep(false)).unwrap();
    assert_eq!((flat.base(), flat.depth()), ("org", Some(2)));
    let both = Options::new().classes(true).escapes(true);
    for (glob, base, depth) in [
        ("a\\*b/c/*", "a*b/c", Some(3)),
        ("a/[bc]/d", "a", Some(3)),
        ("a/[bc/d", "a/[bc/d", Some(3)),
        ("a\\/b", "a\\/b", Some(2)),
        ("[x]", "", Some(1)),
    ] {
        let read = Glob::with(glob, both).unwrap();
        assert_eq!((read.base(), read.depth()), (base, depth), "{glob}");
    }
    let plain = Glob::new("x\\/[c]/*").unwrap();
    assert_eq!(plain.base(), "x\\/[c]");
}

#[test]
fn a_glob_without_wildcards_is_literal() {
    for (glob, literal) in [
        ("a/b", true),
        ("", true),
        ("a/*", false),
        ("?", false),
        ("**", false),
        ("[a]", true),
        ("a\\*", false),
    ] {
        assert_eq!(Glob::new(glob).unwrap().is_literal(), literal, "{glob}");
    }
    let both = Options::new().classes(true).escapes(true);
    for (glob, literal) in [
        ("[a]", false),
        ("a\\*", true),
        ("a\\[b]", true),
        ("[ab", true),
    ] {
        let read = Glob::with(glob, both).unwrap();
        assert_eq!(read.is_literal(), literal, "{glob}");
    }
    let escaped = Glob::with("a\\*b\\[x]", both).unwrap();
    assert!(escaped.matches("a*b[x]"));
    assert!(!escaped.matches("a\\*b\\[x]"));
}

#[test]
fn classes_are_read_only_where_asked_for() {
    assert!(matches("[ab]", "[ab]"));
    assert!(!matches("[ab]", "a"));
    let classes = Options::new().classes(true);
    let glob = Glob::with("[ab]", classes).unwrap();
    assert!(glob.matches("a"));
    assert!(glob.matches("b"));
    assert!(!glob.matches("c"));
    assert!(!glob.matches("[ab]"));
    assert!(!glob.matches(""));
    assert!(!glob.matches("ab"));
    assert_eq!(Options::new().classes(false), Options::new());
}

#[test]
fn a_class_takes_its_members_and_ranges_or_with_a_negation_every_other() {
    let classes = |glob: &str, path: &str| {
        Glob::with(glob, Options::new().classes(true))
            .unwrap()
            .matches(path)
    };
    for (glob, taken, refused) in [
        ("x[a-c]", "xb", "xd"),
        ("x[a-c]", "xa", "x-"),
        ("x[a-c]", "xc", "x`"),
        ("x[!a-c]", "xd", "xb"),
        ("x[^a-c]", "xd", "xa"),
        ("[]a]", "]", "b"),
        ("[!]a]", "b", "]"),
        ("[^]]", "a", "]"),
        ("[a-]", "-", "b"),
        ("[-a]", "-", "b"),
        ("[.]env", ".env", "xenv"),
        ("[é-ê]", "ê", "e"),
        ("[a-a]", "a", "b"),
        ("[*?]", "*", "a"),
        ("[!!]", "a", "!"),
        ("[a!]", "!", "b"),
        ("[a^]", "^", "b"),
    ] {
        assert!(classes(glob, taken), "{glob} {taken}");
        assert!(!classes(glob, refused), "{glob} {refused}");
    }
    for path in ["a", "b", "z", "y"] {
        assert!(!classes("[z-a]", path), "{path}");
    }
    assert!(classes("[!z-a]", "q"));
}

#[test]
fn a_class_never_takes_a_slash_and_ends_within_its_segment() {
    let classes = |glob: &str, path: &str| {
        Glob::with(glob, Options::new().classes(true))
            .unwrap()
            .matches(path)
    };
    assert!(!classes("a[!b]c", "a/c"));
    assert!(!classes("a[!]c", "a/c"));
    assert!(!classes("a[!x]", "a/"));
    assert!(classes("a[/]b", "a[/]b"));
    assert!(!classes("a[/]b", "a/b"));
    assert!(classes("[ab", "[ab"));
    assert!(classes("[a/b]", "[a/b]"));
    assert!(classes("[!]", "[!]"));
    assert!(classes("[]", "[]"));
    assert!(classes("[a-", "[a-"));
    assert!(classes("**/[ab]/*", "x/a/y"));
    assert!(classes("**/[ab]/*", "b/y"));
}

#[test]
fn an_escape_takes_the_next_character_as_itself_only_where_asked_for() {
    assert!(matches("a\\*", "a\\x"));
    assert!(!matches("a\\*", "a*"));
    let escapes = |glob: &str, path: &str| {
        Glob::with(glob, Options::new().escapes(true))
            .unwrap()
            .matches(path)
    };
    assert!(escapes("a\\*", "a*"));
    assert!(!escapes("a\\*", "ax"));
    assert!(escapes("a\\?", "a?"));
    assert!(!escapes("a\\?", "ab"));
    assert!(escapes("\\a\\b", "ab"));
    assert!(escapes("a\\\\", "a\\"));
    assert!(escapes("a\\", "a\\"));
    assert!(!escapes("a\\", "a"));
    assert!(escapes("a\\/b", "a\\/b"));
    assert!(escapes("a\\ b", "a b"));
    assert!(escapes("[ab]", "[ab]"));
    assert!(escapes("\\**", "*x"));
    assert!(!escapes("\\**", "x"));
    assert!(escapes("\\**/x", "*/x"));
    assert!(!escapes("\\**/x", "a/b/x"));
    assert_eq!(Options::new().escapes(false), Options::new());
}

#[test]
fn an_escape_inside_a_class_takes_the_next_character_as_a_member() {
    for (glob, taken, refused) in [
        ("[\\]]", "]", "\\"),
        ("[\\!a]", "!", "b"),
        ("[\\^a]", "^", "b"),
        ("[a\\-c]", "-", "b"),
        ("[\\a-\\c]", "b", "d"),
        ("[\\\\]", "\\", "a"),
        ("x[!\\]]", "xa", "x]"),
    ] {
        assert!(read(glob, taken), "{glob} {taken}");
        assert!(!read(glob, refused), "{glob} {refused}");
    }
    assert!(read("[a\\", "[a\\"));
    assert!(read("[a-\\", "[a-\\"));
    assert!(read("[\\", "[\\"));
    let classes = Glob::with("[\\]]", Options::new().classes(true)).unwrap();
    assert!(classes.matches("\\]"));
    assert!(!classes.matches("]"));
}

#[test]
fn a_glob_is_shown_and_read_as_it_is_written() {
    let glob: Glob = "src/**/*.rs".parse().unwrap();
    assert_eq!(glob.as_str(), "src/**/*.rs");
    assert_eq!(glob.to_string(), "src/**/*.rs");
    assert_eq!(format!("{glob:?}"), "Glob(\"src/**/*.rs\")");
    assert_eq!(Options::default(), Options::new());
}

#[test]
fn a_path_stays_below_its_root_unless_it_starts_at_one_or_climbs() {
    for (path, kept) in [
        ("a/b", Ok(())),
        ("", Ok(())),
        ("./a//b/", Ok(())),
        ("..a/b..", Ok(())),
        ("...", Ok(())),
        ("ab:c", Ok(())),
        ("1:b", Ok(())),
        ("a:b", Err(Error::Absolute)),
        ("/etc", Err(Error::Absolute)),
        ("\\server\\share", Err(Error::Absolute)),
        ("C:/x", Err(Error::Absolute)),
        ("c:x", Err(Error::Absolute)),
        ("a\\b", Err(Error::Backslash)),
        ("..", Err(Error::Parent)),
        ("a/../b", Err(Error::Parent)),
        ("a/..", Err(Error::Parent)),
        ("../a\\b", Err(Error::Backslash)),
    ] {
        assert_eq!(stays_below(path), kept, "{path}");
    }
}

#[test]
fn a_confined_glob_is_refused_where_it_leaves_and_matches_no_path_that_does() {
    let confined = Options::new().confined(true);
    assert_eq!(Glob::with("../x/*", confined), Err(Error::Parent));
    assert_eq!(Glob::with("/x/*", confined), Err(Error::Absolute));
    assert_eq!(Glob::with("x\\*", confined), Err(Error::Backslash));
    assert!(Glob::new("../x/*").unwrap().matches("../x/a"));
    let glob = Glob::with("*/x", confined).unwrap();
    assert!(glob.matches("a/x"));
    assert!(!glob.matches("../x"));
    assert!(Glob::new("*/x").unwrap().matches("../x"));
    let all = Glob::with("**", confined).unwrap();
    assert!(all.matches("a/b"));
    assert!(!all.matches("/etc/passwd"));
    assert!(!all.matches("a/../../b"));
}

/// Whether `path` matches `glob` with classes and escapes read as `classes`
/// and `escapes` say, worked out from the definition by trying every
/// split, for globs without `/`.
fn reference_read(glob: &[char], text: &[char], classes: bool, escapes: bool) -> bool {
    let Some((&first, rest)) = glob.split_first() else {
        return text.is_empty();
    };
    let one = |wanted: &dyn Fn(char) -> bool, after: &[char]| {
        text.split_first().is_some_and(|(&character, others)| {
            wanted(character) && reference_read(after, others, classes, escapes)
        })
    };
    match first {
        '*' => (0..=text.len()).any(|at| reference_read(rest, &text[at..], classes, escapes)),
        '?' => one(&|character| character != '/', rest),
        '\\' if escapes => match rest.split_first() {
            Some((&taken, after)) => one(&|character| character == taken, after),
            None => one(&|character| character == '\\', rest),
        },
        '[' if classes => match reference_class(rest, escapes) {
            Some((negated, members, after)) => one(
                &|character| {
                    character != '/'
                        && members
                            .iter()
                            .any(|&(low, high)| low <= character && character <= high)
                            != negated
                },
                &rest[after..],
            ),
            None => one(&|character| character == '[', rest),
        },
        wanted => one(&|character| character == wanted, rest),
    }
}

/// A class as the reference reads it: whether it is negated, its ranges,
/// and how many characters it takes up to and with its `]`.
type ReferenceClass = (bool, Vec<(char, char)>, usize);

/// The class `rest` opens, where it closes.
fn reference_class(rest: &[char], escapes: bool) -> Option<ReferenceClass> {
    let negated = matches!(rest.first(), Some('!' | '^'));
    let start = usize::from(negated);
    let mut at = start;
    let mut members = Vec::new();
    let member = |at: usize| -> Option<(char, usize)> {
        let written = *rest.get(at)?;
        if escapes && written == '\\' {
            Some((*rest.get(at.saturating_add(1))?, 2))
        } else {
            Some((written, 1))
        }
    };
    loop {
        if *rest.get(at)? == ']' && at > start {
            return Some((negated, members, at.saturating_add(1)));
        }
        let (low, taken) = member(at)?;
        at = at.saturating_add(taken);
        let dash = at.saturating_add(1);
        if rest.get(at) == Some(&'-') && rest.get(dash).is_some_and(|end| *end != ']') {
            let (high, taken) = member(dash)?;
            at = dash.saturating_add(taken);
            members.push((low, high));
        } else {
            members.push((low, low));
        }
    }
}

#[test]
fn every_short_class_and_escape_matches_every_short_path_as_its_definition_says() {
    let globs = every(&['a', 'b', '[', ']', '-', '!', '\\'], 5);
    let paths = every(&['a', 'b', '-', ']', '\\', '/', '['], 2);
    for (classes, escapes) in [(true, true), (true, false), (false, true), (false, false)] {
        let options = Options::new().classes(classes).escapes(escapes);
        for glob in &globs {
            let read = Glob::with(glob, options).unwrap();
            let written: Vec<char> = glob.chars().collect();
            for path in &paths {
                let text: Vec<char> = path.chars().collect();
                assert_eq!(
                    read.matches(path),
                    reference_read(&written, &text, classes, escapes),
                    "{glob:?} {path:?} classes {classes} escapes {escapes}"
                );
            }
        }
    }
}

/// Every text of `alphabet` up to `longest` characters long.
fn every(alphabet: &[char], longest: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = vec![String::new()];
    for _ in 0..longest {
        last = last
            .iter()
            .flat_map(|text| alphabet.iter().map(move |c| format!("{text}{c}")))
            .collect();
        all.extend(last.iter().cloned());
    }
    all
}

#[test]
fn every_short_glob_matches_every_short_path_as_its_definition_says() {
    let globs = every(&['a', '/', '*', '?'], 5);
    let paths = every(&['a', 'b', '/'], 4);
    for deep in [true, false] {
        for glob in &globs {
            let read = Glob::with(glob, Options::new().deep(deep)).unwrap();
            for path in &paths {
                assert_eq!(
                    read.matches(path),
                    reference(glob, path, deep),
                    "{glob:?} {path:?} deep {deep}"
                );
            }
        }
    }
}

/// Whether `glob` read over a name, with classes, matches `name`.
fn named(glob: &str, name: &str) -> bool {
    let options = Options::new().segments(false).classes(true);
    Glob::with(glob, options).unwrap().matches(name)
}

#[test]
fn over_a_name_a_slash_is_a_character_like_any_other() {
    for (glob, name, matched) in [
        ("review/*", "review/1", true),
        ("review/*", "review/a/b", true),
        ("review/?", "review//", true),
        ("*", "a/b/c", true),
        ("a?b", "a/b", true),
        ("a[/]b", "a/b", true),
        ("a[!x]b", "a/b", true),
        ("a[!/]b", "a/b", false),
        ("**", "a/b", true),
        ("a/**/b", "a/x/y/b", true),
        ("a/**/b", "a/b", false),
        ("v1.*", "v1.2.3", true),
        ("main", "main", true),
        ("main", "main/x", false),
    ] {
        assert_eq!(named(glob, name), matched, "{glob} {name}");
    }
    let flat = Glob::with("release/v*/x", Options::new().segments(false)).unwrap();
    assert_eq!(flat.base(), "release/v");
    assert_eq!(flat.depth(), None);
    let literal = Glob::with("a/b", Options::new().segments(false)).unwrap();
    assert_eq!((literal.base(), literal.depth()), ("a/b", None));
    assert!(literal.is_literal());
    // Kept below its root, a name that leaves it is still matched by no glob.
    let kept = Options::new().segments(false).confined(true);
    assert!(!Glob::with("*", kept).unwrap().matches("../x"));
    assert_eq!(Glob::with("../*", kept), Err(Error::Parent));
}

#[test]
fn read_strictly_a_class_written_wrongly_is_refused() {
    let strict = Options::new().classes(true).strict(true);
    for (glob, error) in [
        ("a[b", Error::Unclosed),
        ("[]", Error::Unclosed),
        ("[!]", Error::Unclosed),
        ("x/[ab/c]", Error::Unclosed),
        ("[c-a]", Error::Backward),
        ("[ac-a]", Error::Backward),
        ("[!z-a]", Error::Backward),
    ] {
        assert_eq!(Glob::with(glob, strict), Err(error), "{glob}");
        assert!(Glob::with(glob, strict.strict(false)).is_ok(), "{glob}");
    }
    for glob in ["[]]", "[!]]", "[a-c]", "[a-a]", "[-]", "[a-]"] {
        assert!(Glob::with(glob, strict).is_ok(), "{glob}");
    }
    // Without classes there is no class to write wrongly.
    assert!(Glob::with("a[b", Options::new().strict(true)).is_ok());
    let over_a_name = strict.segments(false);
    assert!(Glob::with("a[b/c]", over_a_name).unwrap().matches("a/"));
    assert_eq!(Glob::with("a[b", over_a_name), Err(Error::Unclosed));
}

#[test]
fn read_strictly_a_slot_of_an_unknown_form_is_refused_where_it_is() {
    let strict = Options::new().slots(true).strict(true);
    for (glob, at) in [
        ("{to:wrod}", 0),
        ("a/b{to:Word}", 3),
        ("é/{w:words}", 3),
        ("{a}/{b:word}/{c:x1_}", 13),
    ] {
        assert_eq!(
            Glob::with(glob, strict),
            Err(Error::UnknownForm { at }),
            "{glob}"
        );
        assert_eq!(
            Glob::with(glob, strict.segments(false)),
            Err(Error::UnknownForm { at }),
            "{glob}"
        );
        // Read as `fnmatch` reads it, it stands for itself.
        let read = Glob::with(glob, strict.strict(false)).unwrap();
        assert!(read.matches(glob), "{glob}");
    }
    // Only a name and a form, closed, is a form: anything else stands for
    // itself, strict or not.
    for glob in [
        "{w:}",
        "{:word}",
        "{w:word",
        "{w:a-b}",
        "{w:word:x}",
        "{w word}",
    ] {
        let read = Glob::with(glob, strict).unwrap();
        assert!(read.is_literal(), "{glob}");
        assert!(read.matches(glob), "{glob}");
    }
    assert!(Glob::with("{w:word}", strict).is_ok());
    // Without slots there is no slot to write wrongly.
    assert!(
        Glob::with("{to:wrod}", Options::new().strict(true))
            .unwrap()
            .is_literal()
    );
}

#[test]
fn a_glob_counts_the_characters_every_path_it_matches_holds() {
    let read = |glob: &str, options: Options| Glob::with(glob, options).unwrap();
    for (glob, characters) in [
        ("src/*.rs", 7),
        ("*.rs", 3),
        ("src/lib.rs", 10),
        ("**/b", 1),
        ("a/**/b", 3),
        ("a/**", 2),
        ("**", 0),
        ("", 0),
        ("a?b", 2),
        ("[ab]c", 1),
    ] {
        let options = Options::new().classes(true);
        assert_eq!(
            read(glob, options).literal_characters(),
            characters,
            "{glob}"
        );
    }
    assert_eq!(
        read("a\\*b", Options::new().escapes(true)).literal_characters(),
        3
    );
    assert_eq!(
        read("a/**/b", Options::new().deep(false)).literal_characters(),
        4
    );
    assert_eq!(
        read("a/**/b", Options::new().segments(false)).literal_characters(),
        4
    );
}

/// Whether the two globs overlap, read with `options`, either way round.
fn overlap(one: &str, other: &str, options: Options) -> bool {
    let (one, other) = (
        Glob::with(one, options).unwrap(),
        Glob::with(other, options).unwrap(),
    );
    let both = one.overlaps(&other);
    assert_eq!(both, other.overlaps(&one), "{one} {other}");
    both
}

#[test]
fn two_globs_overlap_where_one_path_matches_both() {
    let paths = Options::new().classes(true);
    for (one, other, shared) in [
        ("src/*.rs", "src/lib.*", true),
        ("src/*.rs", "tests/*.rs", false),
        ("src/**", "src/a/b/c.rs", true),
        ("**/b", "b", true),
        ("**/b", "a/c", false),
        ("a/*", "a/b/c", false),
        ("a/**/c", "a/b/c", true),
        ("*", "a/b", false),
        ("[a-c]x", "[c-e]x", true),
        ("[a-b]x", "[c-e]x", false),
        ("[!a]", "a", false),
        ("[!a]", "[ab]", true),
        ("[!a]", "/", false),
        ("?", "/", false),
        ("a?c", "a/c", false),
        ("", "", true),
        ("", "*", true),
        ("", "?", false),
        ("x*y*z", "*q*", true),
        ("a", "b", false),
    ] {
        assert_eq!(overlap(one, other, paths), shared, "{one} {other}");
    }
    let names = Options::new().segments(false).classes(true);
    for (one, other, shared) in [
        ("*", "a/b", true),
        ("a?c", "a/c", true),
        ("[!a]", "/", true),
        ("review/*", "*/1", true),
        ("review/*", "main", false),
    ] {
        assert_eq!(overlap(one, other, names), shared, "{one} {other}");
    }
}

#[test]
fn two_globs_overlap_exactly_where_some_short_path_matches_both() {
    let alphabet = ['a', 'b', '/'];
    let wildcards = ['a', '*', '?', '/'];
    for options in [
        Options::new(),
        Options::new().deep(false),
        Options::new().segments(false),
    ] {
        let read = |globs: Vec<String>| -> Vec<Glob> {
            globs
                .iter()
                .filter_map(|glob| Glob::with(glob, options).ok())
                .collect()
        };
        // A shortest path both match takes a character of one glob or the
        // other at each step, so globs of two characters that share a path
        // share one of four at most, and the answer is exact.
        let (short, paths) = (read(every(&wildcards, 2)), every(&alphabet, 4));
        for one in &short {
            for other in &short {
                let shared = paths
                    .iter()
                    .any(|path| one.matches(path) && other.matches(path));
                assert_eq!(one.overlaps(other), shared, "{one} {other}");
            }
        }
        // Longer globs that share a short path overlap.
        let (longer, paths) = (read(every(&wildcards, 3)), every(&alphabet, 3));
        for one in &longer {
            for other in &longer {
                if paths
                    .iter()
                    .any(|path| one.matches(path) && other.matches(path))
                {
                    assert!(one.overlaps(other), "{one} {other}");
                }
            }
        }
    }
}

#[test]
fn no_path_holds_a_surrogate_so_no_two_globs_meet_on_one() {
    let classes = Options::new().classes(true);
    // Each takes U+D7FF and U+E000 alone of the code points either side of
    // the surrogates, which the other leaves out.
    for (one, other, shared) in [
        ("[\u{D7FF}-\u{E000}]", "[!\u{D7FF}\u{E000}]", false),
        ("[\u{D7FF}-\u{E000}]", "[!\u{D7FF}]", true),
        ("[\u{D7FF}-\u{E000}]", "?", true),
        ("[!\u{D7FF}\u{E000}]", "*", true),
    ] {
        assert_eq!(overlap(one, other, classes), shared, "{one} {other}");
    }
    let names = classes.segments(false);
    assert!(!overlap(
        "[\u{D7FF}-\u{E000}]",
        "[!\u{D7FF}\u{E000}]",
        names
    ));
    for path in ["\u{D7FF}", "\u{E000}"] {
        assert!(read("[\u{D7FF}-\u{E000}]", path));
        assert!(!read("[!\u{D7FF}\u{E000}]", path));
    }
}

#[test]
fn a_class_as_a_set_is_its_ranges_in_order_none_touching_and_takes_what_it_takes() {
    // Ranges that touch, that overlap, that are written out of order or
    // backward, that begin at the first scalar value or end beside the
    // surrogates, and a `/`, each negated too.
    for written in [
        "a-cx-z]",
        "a-cd-f]",
        "x-za-c]",
        "a-mc-f]",
        "z-a]",
        "\0-a]",
        "\0-\u{D7FE}]",
        "a-ce-gx-z]",
        "/]",
        ".-0]",
        "\u{D7FF}-\u{E000}]",
        "\u{E000}-\u{10FFFF}]",
    ] {
        for negated in [false, true] {
            let text = if negated {
                format!("!{written}")
            } else {
                written.to_owned()
            };
            let (class, _) = Class::read(text.chars(), false).unwrap();
            for segments in [false, true] {
                let set = class.set(segments);
                for pair in set.windows(2) {
                    assert!(pair[0].1.saturating_add(1) < pair[1].0, "{text}: {set:?}");
                }
                assert!(set.iter().all(|(low, high)| low <= high), "{text}: {set:?}");
                // Each range of these classes begins and ends in one of
                // these windows, so a value between them is held as its
                // neighbours are.
                let edges = (0..=0x200).chain(0xD700..=0xE100).chain(0x0010_FF00..=LAST);
                for value in edges {
                    let held = set.iter().any(|&(low, high)| (low..=high).contains(&value));
                    let taken = char::from_u32(value).is_some_and(|ch| class.takes(ch, segments));
                    assert_eq!(held, taken, "{text} {segments} {value:#X}");
                }
            }
        }
    }
}

#[test]
fn two_globs_of_the_longest_are_compared_exactly() {
    // Each run of `*a` meets each of `*b`, so nearly every pair of places
    // is reached before the last characters part the two.
    let half = MOST_BYTES / 2 - 1;
    let one = Glob::new(&format!("{}x", "*a".repeat(half))).unwrap();
    let other = Glob::new(&format!("{}y", "*b".repeat(half))).unwrap();
    assert!(!one.overlaps(&other));
    let ended = Glob::new(&format!("{}*x", "*b".repeat(half))).unwrap();
    assert!(one.overlaps(&ended));
    assert_eq!(MOST_PRODUCT, (MOST_BYTES + 1) * (MOST_BYTES + 1));
    let longest = Glob::new(&"a".repeat(MOST_BYTES)).unwrap();
    assert!(!longest.overlaps(&Glob::new(&"b".repeat(MOST_BYTES)).unwrap()));
}

#[test]
fn past_their_bound_two_globs_are_said_to_overlap() {
    let lowered = |product| Options::new().limits(Limits::new().product(product));
    let (a, b) = (
        Glob::with("a", lowered(4)).unwrap(),
        Glob::with("b", lowered(4)).unwrap(),
    );
    assert!(!a.overlaps(&b));
    let (a, b) = (
        Glob::with("a", lowered(3)).unwrap(),
        Glob::with("b", Options::new()).unwrap(),
    );
    // The lower bound of the two holds, either way round.
    assert!(a.overlaps(&b) && b.overlaps(&a));
    assert_eq!(Limits::new().most_product(), MOST_PRODUCT);
    assert_eq!(Limits::new().product(9).most_product(), 9);
    assert_eq!(Limits::new().bytes(7).product(9).most_bytes(), 7);
    // A glob as long as memory takes is read, and compared without
    // holding a place for every pair: its rows are kept, not its pairs.
    let unbounded = Limits::new().bytes(usize::MAX);
    let long = 1 << 20;
    let (one, other) = (
        Glob::with(&"a".repeat(long), Options::new().limits(unbounded)).unwrap(),
        Glob::with(&"b".repeat(long), Options::new().limits(unbounded)).unwrap(),
    );
    assert!(one.overlaps(&other));
    let lifted = Options::new().limits(unbounded.product(usize::MAX));
    let (one, other) = (
        Glob::with(&"a".repeat(long), lifted).unwrap(),
        Glob::with(&"b".repeat(long), lifted).unwrap(),
    );
    assert!(!one.overlaps(&other));
    assert!(one.overlaps(&Glob::with(&"a".repeat(long), lifted).unwrap()));
}

#[test]
fn a_deep_segment_leaps_rows_ahead_when_two_globs_are_compared() {
    for (one, other, shared) in [
        ("**/**/**/b", "b", true),
        ("**/**/b", "a/c/d/b", true),
        ("a/**/b/**/c", "a/b/c", true),
        ("a/**/b/**/c", "a/c", false),
        ("**/x/**", "x", false),
        ("**/x/**", "*/*/x/*", true),
    ] {
        assert_eq!(overlap(one, other, Options::new()), shared, "{one} {other}");
    }
}
