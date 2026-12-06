use super::*;

fn matches(glob: &str, path: &str) -> bool {
    Glob::new(glob).unwrap().matches(path)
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
        ("org/plugin-sonarr", true),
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
            length: MOST_BYTES + 1
        })
    );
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
    ] {
        assert_eq!(Glob::new(glob).unwrap().is_literal(), literal, "{glob}");
    }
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

/// Whether `path` matches `glob`, worked out from the definition one
/// segment at a time and by trying every split: slow, and plainly right.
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
