use super::*;
use crate::file::tests::{owners, read, skipped};
use crate::{Forge, Reason};

fn takes(pattern: &str, path: &str) -> bool {
    globs(pattern)
        .unwrap()
        .iter()
        .any(|glob| glob.matches(path))
}

#[test]
fn github_reads_its_documented_examples() {
    for path in ["a", "a/b/c.txt", ".hidden/x"] {
        assert!(takes("*", path), "{path}");
    }
    assert!(takes("*.js", "x.js"));
    assert!(takes("*.js", "a/b/x.js"));
    assert!(!takes("*.js", "x.jsx"));
    assert!(takes("/build/logs/", "build/logs/a"));
    assert!(takes("/build/logs/", "build/logs/a/b"));
    assert!(!takes("/build/logs/", "a/build/logs/x"));
    assert!(!takes("/build/logs/", "build/logs"));
    assert!(takes("docs/*", "docs/getting-started.md"));
    assert!(!takes("docs/*", "docs/build-app/troubleshooting.md"));
    assert!(!takes("docs/*", "a/docs/x"));
    assert!(takes("apps/", "apps/x"));
    assert!(takes("apps/", "a/b/apps/x/y"));
    assert!(!takes("apps/", "apps"));
    assert!(takes("/docs/", "docs/a/b"));
    for path in ["build/logs/x", "deeply/nested/logs/y", "logs/z", "logs"] {
        assert!(takes("**/logs", path), "{path}");
    }
    assert!(takes("/apps/github", "apps/github"));
    assert!(takes("/apps/github", "apps/github/x"));
    assert!(!takes("/apps/github", "apps/githubber"));
    assert!(!takes("/apps/github", "x/apps/github"));
}

#[test]
fn github_reads_double_asterisks_first_within_and_last() {
    assert!(takes("a/**/b", "a/b"));
    assert!(takes("a/**/b", "a/x/y/b"));
    assert!(!takes("a/**/b", "a/xb"));
    assert!(takes("a/**", "a/x"));
    assert!(takes("a/**", "a/x/y"));
    assert!(!takes("a/**", "a"));
    assert!(!takes("a/**", "b/a/x"));
    assert!(takes("**", "a/b"));
    assert!(takes("/**/x", "x"));
    assert!(takes("/**/x", "a/x"));
    assert!(takes("a/**/", "a/x"));
    assert!(!takes("a/**/", "a"));
}

#[test]
fn github_reads_one_character_and_case_as_written() {
    assert!(takes("docs/?.md", "docs/a.md"));
    assert!(takes("docs/?.md", "docs/é.md"));
    assert!(!takes("docs/?.md", "docs/ab.md"));
    assert!(!takes("docs/?.md", "docs//.md"));
    assert!(!takes("a.b", "axb"));
    assert!(!takes("Docs/", "docs/x"));
    assert!(takes("a]b", "a]b"));
}

#[test]
fn github_matches_paths_as_gitignore_reads_its_patterns() {
    for (pattern, path, taken) in [
        ("*", "src/Money/Price.php", true),
        ("*.js", "web/assets/app.js", true),
        ("*.js", "web/assets/app.ts", false),
        ("Makefile", "tools/Makefile", true),
        ("logs", "build/logs/today.log", true),
        ("logs", "build/logsheet.txt", false),
        ("apps/", "src/apps/web/index.php", true),
        ("apps/", "src/apps", false),
        ("/docs/", "docs/build-app/troubleshooting.md", true),
        ("/docs/", "src/docs/index.md", false),
        ("src/Money", "src/Money/Price.php", true),
        ("src/Money", "lib/src/Money/Price.php", false),
        ("src/Money.php", "src/Money.php", true),
        ("docs/*", "docs/getting-started.md", true),
        ("docs/*", "docs/build-app/troubleshooting.md", false),
        ("/*", "README.md", true),
        ("/*", "src/Money.php", false),
        ("*.d", "conf.d/app.ini", true),
        ("**/logs", "deeply/nested/logs/today.log", true),
        ("**/logs", "logs/today.log", true),
        ("src/**/Money.php", "src/Money.php", true),
        ("src/**/Money.php", "src/A/B/Money.php", true),
        ("src/**", "src/A/Money.php", true),
        ("v?.php", "v1.php", true),
        ("v?.php", "v12.php", false),
        ("src?Money.php", "src/Money.php", false),
        ("/Docs/", "docs/index.md", false),
        ("*.md", "README_md", false),
        ("/notes#", "notes#", true),
        ("/notes#", "notes", false),
    ] {
        assert_eq!(takes(pattern, path), taken, "{pattern} {path}");
    }
}

#[test]
fn github_refuses_what_github_does_not_read() {
    for (pattern, reason) in [
        ("!x", Reason::Negated),
        ("\\#x", Reason::EscapedComment),
        ("a[bc]", Reason::Class),
        ("[", Reason::Class),
        ("a\\ [b]", Reason::Class),
        ("a\\*", Reason::Escape),
        ("a\\b", Reason::Escape),
        ("a\\\\\\", Reason::Escape),
        ("a\\\u{a0}b", Reason::Escape),
        ("/", Reason::NoPath),
        ("a//b", Reason::NoPath),
        ("//", Reason::NoPath),
        ("/a//", Reason::NoPath),
    ] {
        assert_eq!(globs(pattern).unwrap_err(), reason, "{pattern}");
    }
    assert!(globs("a#b").is_ok());
    let longest = "a".repeat(lunarlight_glob::MOST_BYTES - "/**".len());
    assert!(globs(&format!("/{longest}")).is_ok());
    assert_eq!(
        globs(&format!("/{longest}a")).unwrap_err(),
        Reason::PatternTooLong
    );
}

#[test]
fn github_reads_logins_teams_and_emails() {
    assert_eq!(owner("@u"), Some(Owner::User("@u".to_owned())));
    assert_eq!(owner("@o/t"), Some(Owner::Team("@o/t".to_owned())));
    assert_eq!(owner("a@b.c"), Some(Owner::Email("a@b.c".to_owned())));
    assert_eq!(
        owner("@owner_username"),
        Some(Owner::User("@owner_username".to_owned()))
    );
    for word in [
        "@o/t/x", "@", "u", "@a@b", "@/t", "@o/", "a@", "a@b@c", "a/b@c", "@a/",
    ] {
        assert_eq!(owner(word), None, "{word}");
    }
}

/// GitHub's own example, from "About code owners" in GitHub's
/// documentation.
const DOCUMENTED: &str = "\
# This is a comment.
# Each line is a file pattern followed by one or more owners.

# These owners will be the default owners for everything in
# the repo. Unless a later match takes precedence,
# @global-owner1 and @global-owner2 will be requested for
# review when someone opens a pull request.
*       @global-owner1 @global-owner2

# Order is important; the last matching pattern takes the most
# precedence. When someone opens a pull request that only
# modifies JS files, only @js-owner and not the global
# owner(s) will be requested for a review.
*.js    @js-owner #This is an inline comment.

# You can also use email addresses if you prefer. They'll be
# used to look up users just like we do for commit author
# emails.
*.go docs@example.com

# Teams can be specified as code owners as well. Teams should
# be identified in the format @org/team-name. Teams must have
# explicit write access to the repository. In this example,
# the octocats team in the octo-org organization owns all .txt files.
*.txt @octo-org/octocats

# In this example, @doctocat owns any files in the build/logs
# directory at the root of the repository and any of its
# subdirectories.
/build/logs/ @doctocat

# The `docs/*` pattern will match files like
# `docs/getting-started.md` but not further nested files like
# `docs/build-app/troubleshooting.md`.
docs/*  docs@example.com

# In this example, @octocat owns any file in an apps directory
# anywhere in your repository.
apps/ @octocat

# In this example, @doctocat owns any file in the `/docs`
# directory in the root of your repository and any of its
# subdirectories.
/docs/ @doctocat

# In this example, any change inside the `/scripts` directory
# will require approval from @doctocat or @octocat.
/scripts/ @doctocat @octocat

# In this example, @octocat owns any file in a `/logs` directory such as
# `/build/logs`, `/scripts/logs`, and `/deeply/nested/logs`. Any changes
# in a `/logs` directory will require approval from @octocat.
**/logs @octocat

# In this example, @octocat owns any file in the `/apps`
# directory in the root of your repository except for the `/apps/github`
# subdirectory, as its owners are left empty. Without an owner, changes
# to `apps/github` can be made with the approval of any user who has
# write access to the repository.
/apps/ @octocat
/apps/github

# In this example, @octocat owns any file in the `/apps`
# directory in the root of your repository except for the `/apps/github`
# subdirectory, as this subdirectory has its own owner @doctocat
/apps/ @octocat
/apps/github @doctocat
";

#[test]
fn github_owns_each_path_of_its_own_example_by_the_last_line_matching_it() {
    let read = read(Forge::GitHub, DOCUMENTED);
    for (path, expected) in [
        ("README.md", vec!["@global-owner1", "@global-owner2"]),
        ("web/app.js", vec!["@js-owner"]),
        ("cmd/main.go", vec!["docs@example.com"]),
        ("notes/todo.txt", vec!["@octo-org/octocats"]),
        ("build/logs/today.log", vec!["@octocat"]),
        ("docs/build-app/troubleshooting.md", vec!["@doctocat"]),
        ("src/apps/web/index.php", vec!["@octocat"]),
        ("scripts/deploy.sh", vec!["@doctocat", "@octocat"]),
        ("deeply/nested/logs/today.log", vec!["@octocat"]),
        ("apps/github/hook.rb", vec!["@doctocat"]),
        ("apps/web/index.php", vec!["@octocat"]),
    ] {
        assert_eq!(owners(&read, &[path]), expected, "{path}");
    }
    assert_eq!(skipped(&read), []);
}

#[test]
fn github_reads_spaces_tabs_and_a_carriage_return_between_its_words() {
    let read = read(Forge::GitHub, "  src/\t @jo \t@acme/payments\r\n");
    assert_eq!(owners(&read, &["src/Money.php"]), ["@acme/payments", "@jo"]);
}

#[test]
fn github_reads_an_escape_before_what_would_mean_something_else() {
    for (pattern, path) in [
        ("my\\ file.md", "docs/my file.md"),
        ("a\\\tb", "a\tb"),
        ("/notes\\#", "notes#"),
        ("a\\[b\\]", "a[b]"),
        ("a\\\\b", "a\\b"),
        ("/my\\ docs/", "my docs/a"),
    ] {
        assert!(takes(pattern, path), "{pattern} {path}");
        assert!(!takes(pattern, pattern), "{pattern}");
    }
    for (line, parted) in [
        ("a\\ b @c", ("a\\ b", " @c")),
        ("a\\\\ b", ("a\\\\", " b")),
        ("a\\ ", ("a\\ ", "")),
        ("a", ("a", "")),
        ("", ("", "")),
    ] {
        assert_eq!(split(line), parted, "{line}");
    }
}

#[test]
fn github_reads_a_comment_after_a_pattern_as_no_owner() {
    let read = read(
        Forge::GitHub,
        "* @octocat\n/vendored/ # no owner\n*.js @js-owner #a comment @someone\n",
    );
    assert_eq!(owners(&read, &["vendored/lib.php"]), Vec::<String>::new());
    assert_eq!(owners(&read, &["web/app.js"]), ["@js-owner"]);
}

#[test]
fn github_skips_each_line_its_syntax_refuses_and_keeps_the_rest() {
    let read = read(
        Forge::GitHub,
        "* @octocat\n!vendor/ @jo\n[Bb]uild/ @jo\n[build/ @jo\n\\#notes @jo\nsrc/ octocat\n/ @jo\nlib/ @jo\nsrc/ \u{1b}[31mred\n",
    );
    assert_eq!(
        skipped(&read),
        [
            (2, "negated"),
            (3, "class"),
            (4, "class"),
            (5, "escaped_comment"),
            (6, "not_an_owner"),
            (7, "no_path"),
            (9, "not_an_owner"),
        ]
    );
    assert_eq!(owners(&read, &["vendor/lib.php"]), ["@octocat"]);
    assert_eq!(owners(&read, &["src/Money.php"]), ["@octocat"]);
    assert_eq!(owners(&read, &["lib/Money.php"]), ["@jo"]);
    let said = read.skipped()[6].to_string();
    assert!(said.contains("\\u{1b}[31mred"), "{said}");
    assert!(!said.contains('\u{1b}'), "{said}");
}
