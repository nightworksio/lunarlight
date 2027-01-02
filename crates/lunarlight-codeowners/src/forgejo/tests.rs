use super::*;
use crate::file::tests::{owners, read, skipped};
use crate::{Codeowners, Forge};

#[test]
fn words_split_at_unescaped_spaces_and_tabs_dropping_each_backslash() {
    assert_eq!(words("a\\ b @x # c"), ["a b", "@x"]);
    assert_eq!(words("\\#x @y"), ["#x", "@y"]);
    assert_eq!(words("a\\"), ["a"]);
    assert_eq!(words("#"), Vec::<String>::new());
    assert_eq!(words("  a\t\t@x  "), ["a", "@x"]);
    assert_eq!(words("a\\\\.go @x"), ["a\\.go", "@x"]);
    assert_eq!(words("a#b @x"), ["a"]);
    assert_eq!(words("\u{a0}a @x\u{a0}"), ["a", "@x"]);
    assert_eq!(words("a\u{b}b @x"), ["a\u{b}b", "@x"]);
    // A tab is a space before the line is walked, escaped or not.
    assert_eq!(words("a\\\tb @x"), ["a b", "@x"]);
}

#[test]
fn forgejo_reads_logins_and_teams_with_or_without_an_at() {
    assert_eq!(owner("user"), Some(Owner::User("@user".to_owned())));
    assert_eq!(owner("@user"), Some(Owner::User("@user".to_owned())));
    assert_eq!(owner("org/team"), Some(Owner::Team("@org/team".to_owned())));
    assert_eq!(
        owner("@org/team"),
        Some(Owner::Team("@org/team".to_owned()))
    );
    for word in ["a/b/c", "@", "a@b", "/t", "o/", "@@a", ""] {
        assert_eq!(owner(word), None, "{word}");
    }
}

/// The example of "Review requests and code owners" in Forgejo's
/// documentation.
const DOCUMENTED: &str = "\
# Request review from User001 whenever anything in `src` changes
src/.* @User001

# Request review from the editors team in MyOrg whenever anything
# in `docs` changes
docs/.* @MyOrg/editors

# Request review from User002 whenever anything but `README.md` changes
!README\\.md User002
";

#[test]
fn forgejo_owns_each_path_of_its_own_example_as_forgejo_reads_it() {
    let read = read(Forge::Forgejo, DOCUMENTED);
    assert_eq!(skipped(&read), []);
    assert_eq!(owners(&read, &["src/main.go"]), ["@User001", "@User002"]);
    assert_eq!(
        owners(&read, &["docs/a.md"]),
        ["@MyOrg/editors", "@User002"]
    );
    assert_eq!(owners(&read, &["README.md"]), Vec::<String>::new());
    assert_eq!(owners(&read, &["x/src/a"]), ["@User002"]);
    // The `\` before the `.` is dropped as the line is split, so the `.` is
    // any character, as Forgejo reads it.
    assert_eq!(owners(&read, &["READMExmd"]), Vec::<String>::new());
    assert_eq!(read.rules()[2].pattern(), "README.md");
    assert!(read.rules()[2].negated());
}

#[test]
fn forgejo_anchors_its_expression_ungrouped() {
    let read = read(Forge::Forgejo, "a|b @x\n");
    assert_eq!(owners(&read, &["axx"]), ["@x"]);
    assert_eq!(owners(&read, &["xxb"]), ["@x"]);
    assert_eq!(owners(&read, &["xbx"]), Vec::<String>::new());
    let escaped = self::read(Forge::Forgejo, "a\\\\ @x\n");
    assert_eq!(escaped.rules()[0].pattern(), "a\\");
    assert_eq!(owners(&escaped, &["a$"]), ["@x"]);
    assert_eq!(owners(&escaped, &["a\\"]), Vec::<String>::new());
}

#[test]
fn forgejo_stops_reading_at_a_line_of_sixty_four_kibibytes() {
    // Go's bound, written out rather than read from the crate's own.
    let most = 65_536;
    let long = "a".repeat(most);
    let text = format!(".* @a\n{long} @b\nb @c\n");
    let limits = Limits::new().line_bytes(usize::MAX);
    let read = Codeowners::with(Forge::Forgejo, &text, limits).unwrap();
    assert_eq!(skipped(&read), [(2, "ends_reading")]);
    assert_eq!(owners(&read, &["b"]), ["@a"]);
    let spaces = " ".repeat(most - 1 - "b @c".len());
    let text = format!("b{spaces} @c\n");
    let read = Codeowners::with(Forge::Forgejo, &text, limits).unwrap();
    assert_eq!(skipped(&read), []);
    assert_eq!(owners(&read, &["b"]), ["@c"]);
}

#[test]
fn expressions_compiling_past_their_bound_together_are_refused_whole() {
    let line = "\\\\w{2} @a\n";
    let few = read(Forge::Forgejo, &line.repeat(2));
    assert_eq!(owners(&few, &["ab"]), ["@a"]);
    let limits = Limits::new().compiled(4096);
    assert_eq!(
        Codeowners::with(Forge::Forgejo, &line.repeat(400), limits).unwrap_err(),
        Error::Compiled { most: 4096 }
    );
}

#[test]
fn a_regular_expression_rust_refuses_past_what_go_does_is_skipped_with_its_reason() {
    let deep = format!("{}a{} @x\n", "(".repeat(300), ")".repeat(300));
    let read = read(Forge::Forgejo, &deep);
    assert_eq!(skipped(&read), [(1, "regex")]);
}
