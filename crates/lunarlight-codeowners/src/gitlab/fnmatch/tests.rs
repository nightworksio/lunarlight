use lunarlight_glob::{Glob, Options};

use super::*;

/// Whether GitLab's normalised `pattern` matches `path`.
fn takes(pattern: &str, path: &str) -> bool {
    glob(pattern).is_some_and(|written| {
        Glob::with(&written, Options::new().classes(true).escapes(true))
            .unwrap()
            .matches(path)
    })
}

#[test]
fn gitlab_reads_its_documented_examples() {
    assert!(takes("a?c", "abc"));
    assert!(!takes("a?c", "ac"));
    for path in ["a", "a/b/.hidden"] {
        assert!(takes("/**/*", path), "{path}");
    }
    assert!(takes("/**/README.md", "README.md"));
    assert!(takes("/**/README.md", "a/README.md"));
    assert!(takes("/docs/README.md", "docs/README.md"));
    assert!(!takes("/docs/README.md", "x/docs/README.md"));
    assert!(takes("/docs/*.md", "docs/a.md"));
    assert!(!takes("/docs/*.md", "docs/a/b.md"));
    assert!(takes("/docs/**/index.md", "docs/index.md"));
    assert!(takes("/docs/**/index.md", "docs/a/b/index.md"));
    assert!(takes("/docs/**/*", "docs/a"));
    assert!(takes("/docs/**/*", "docs/a/b"));
    assert!(!takes("/docs/**/*", "docs"));
    assert!(takes("/**/docs", "docs"));
    assert!(takes("/**/docs", "a/docs"));
    assert!(!takes("/**/docs", "docs/a"));
    assert!(takes("/docs/**", "docs/a"));
    assert!(!takes("/docs/**", "docs/a/b"));
    assert!(takes("/**/**/*.rb", "config/database.rb"));
    assert!(takes(
        "/**/**/*.rb",
        "app/controllers/users/stars_controller.rb"
    ));
    assert!(takes("/**/*.md", ".x.md"));
    assert!(takes("/**/path with spaces/*.md", "path with spaces/a.md"));
    assert!(!takes("/Docs/**/*", "docs/a"));
    assert!(takes("/docs/index.*", "docs/index.html"));
    assert!(takes("/docs/*spec*", "docs/qa_specs.rb"));
    assert!(takes("/docs/*/README.md", "docs/api/README.md"));
    assert!(!takes("/docs/*/README.md", "docs/a/b/README.md"));
}

#[test]
fn gitlab_reads_classes_as_ruby_does_never_across_a_slash() {
    for (pattern, path, taken) in [
        ("/[abc].md", "a.md", true),
        ("/[abc].md", "d.md", false),
        ("/[!abc].md", "d.md", true),
        ("/[!abc].md", "a.md", false),
        ("/[^abc].md", "d.md", true),
        ("/x[!abc]y", "x/y", false),
        ("/x[/]y", "x/y", false),
        ("/x[.-0]y", "x/y", false),
        ("/x[.-0]y", "x.y", true),
        ("/[a-c]x", "bx", true),
        ("/[a-c]x", "dx", false),
        ("/[\\]]x", "]x", true),
        ("/[a-]", "-", true),
        ("/[a-]", "a", true),
        ("/[a-]", "b", false),
        ("/[é]", "é", true),
        ("/[\\a-\\c]", "b", true),
        ("/[a-\\]]", "]", true),
        ("/[a-\\]]", "a", true),
        ("/[a-\\]]", "b", false),
    ] {
        assert_eq!(takes(pattern, path), taken, "{pattern} {path}");
    }
}

#[test]
fn a_class_closes_at_its_first_bracket_as_ruby_reads_it() {
    assert_eq!(glob("/[]x]"), None);
    assert!(!takes("/[]]x", "]x"));
    assert_eq!(glob("/[!]x"), Some("?x".to_owned()));
    assert!(takes("/[!]x", "ax"));
    assert!(!takes("/[!]x", "/x"));
    assert!(takes("/[^]", "a"));
    assert_eq!(glob("/[/]"), None);
    assert_eq!(glob("/[!/]"), Some("?".to_owned()));
}

#[test]
fn a_class_that_never_closes_matches_nothing() {
    for pattern in ["/[ab", "/[\\", "/[a-\\", "/[", "/x[a-", "/x[a\\]"] {
        assert_eq!(glob(pattern), None, "{pattern}");
    }
}

#[test]
fn a_reversed_range_takes_its_two_ends() {
    for (path, taken) in [("z", true), ("a", true), ("m", false), ("-", false)] {
        assert_eq!(takes("/[z-a]", path), taken, "{path}");
    }
}

#[test]
fn a_class_runs_past_a_slash_it_never_takes() {
    assert!(takes("/x[a/b]y", "xay"));
    assert!(takes("/x[a/b]y", "xby"));
    assert!(!takes("/x[a/b]y", "x/y"));
    assert_eq!(glob("/x[a/b]y"), Some("x[\\a\\b]y".to_owned()));
}

#[test]
fn an_escape_takes_the_next_character_and_before_a_slash_is_a_slash() {
    assert!(takes("/a\\*b", "a*b"));
    assert!(!takes("/a\\*b", "axb"));
    assert!(takes("/a\\?", "a?"));
    assert!(takes("/a\\[b]", "a[b]"));
    assert!(takes("/a\\\\b", "a\\b"));
    assert!(takes("/a\\/b", "a/b"));
    assert!(takes("/a\\/**/b", "a/x/b"));
    assert!(takes("/a\\", "a"));
    assert!(!takes("/a\\", "a\\"));
    assert!(takes("/\\**/x", "*/x"));
    assert!(!takes("/\\**/x", "a/b/x"));
    assert_eq!(glob("/a]b{c}"), Some("a]b{c}".to_owned()));
}

#[test]
fn stars_are_one_star_unless_they_start_a_segment_before_a_slash() {
    assert_eq!(glob("/a/**"), Some("a/*".to_owned()));
    assert_eq!(glob("/a/***/b"), Some("a/*/b".to_owned()));
    assert_eq!(glob("/**/**/**/b"), Some("**/b".to_owned()));
    assert_eq!(glob("/a**/b"), Some("a*/b".to_owned()));
    assert!(takes("/a/***/b", "a/x/b"));
    assert!(!takes("/a/***/b", "a/x/y/b"));
    assert!(takes("/**/b", "b"));
}
