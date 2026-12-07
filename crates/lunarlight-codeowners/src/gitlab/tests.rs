use super::*;
use crate::file::tests::{owners, read, skipped};
use crate::{Forge, Owner};

fn heading(line: &str) -> Option<Result<Heading, Reason>> {
    headed(line, Limits::new())
}

fn defaults(line: &str) -> String {
    heading(line).unwrap().unwrap().defaults
}

#[test]
fn a_heading_names_its_section_its_approvals_and_its_default_owners() {
    assert_eq!(
        heading("[Docs]"),
        Some(Ok(Heading {
            name: "Docs".to_owned(),
            optional: false,
            approvals: 0,
            defaults: String::new(),
        }))
    );
    assert_eq!(
        heading("^[ Docs ][2] @a @g/x"),
        Some(Ok(Heading {
            name: " Docs ".to_owned(),
            optional: true,
            approvals: 2,
            defaults: "@a @g/x".to_owned(),
        }))
    );
    assert_eq!(heading("docs/"), None);
    assert_eq!(heading("^docs"), None);
    assert_eq!(heading("^ [x]"), None);
}

#[test]
fn a_heading_takes_only_digits_and_spaces_as_its_approvals() {
    for (line, approvals, owners) in [
        ("^[Name][2] @a", 2, "@a"),
        ("[Name][12]@a", 12, "@a"),
        ("[Name][ 1] @a", 1, "@a"),
        ("[Name][1 2] @a", 1, "@a"),
        ("[Name][] @a", 0, "@a"),
        ("[Name][ ] @a", 0, "@a"),
        ("[Name][99999999999] @a", u32::MAX, "@a"),
        ("[Name][@owner] @a path", 0, ""),
        ("[Name][x] @a", 0, ""),
        ("[Name][2x] @a", 0, ""),
        ("[Name]] @a", 0, ""),
        ("[Name] @a # @b", 0, "@a"),
        ("[Name] @a, @b", 0, "@a"),
        ("[Name] @a.b-c_d/e", 0, "@a.b-c_d/e"),
        ("[Name]\t@a", 0, "@a"),
        ("[Name]\u{b}@a\u{b}", 0, "@a"),
    ] {
        let read = heading(line).unwrap().unwrap();
        assert_eq!(
            (read.approvals, read.defaults.as_str()),
            (approvals, owners),
            "{line}"
        );
    }
    for line in ["[Name][@owner] path", "[Name][x]", "[Name]]", "[]", "[ ]"] {
        assert!(heading(line).unwrap().is_ok(), "{line}");
    }
    assert_eq!(heading("[a\u{7}b]").unwrap().unwrap().name, "a\u{7}b");
    assert_eq!(defaults("[a]b] @x"), "b");
    assert_eq!(heading("[]").unwrap().unwrap().name, "");
}

#[test]
fn a_heading_that_never_closes_is_skipped() {
    assert_eq!(heading("[Docs"), Some(Err(Reason::UnclosedHeading)));
    assert_eq!(heading("^[Docs"), Some(Err(Reason::UnclosedHeading)));
}

#[test]
fn an_entry_parts_at_its_first_space_no_backslash_stands_before() {
    assert_eq!(split("a @x"), ("a", "@x"));
    assert_eq!(split("a\t \t@x @y"), ("a", "@x @y"));
    assert_eq!(
        split("path\\ with\\ spaces/*.md @owner"),
        ("path\\ with\\ spaces/*.md", "@owner")
    );
    assert_eq!(split("a\\  b"), ("a\\ ", "b"));
    assert_eq!(split("a\\ "), ("a\\ ", ""));
    assert_eq!(split("a"), ("a", ""));
    assert_eq!(split("a\u{b}@x"), ("a", "@x"));
    assert_eq!(split("a\u{a0}@x"), ("a\u{a0}@x", ""));
}

#[test]
fn a_pattern_is_kept_and_matched_as_gitlab_writes_it() {
    for (pattern, normal) in [
        ("*", "/**/*"),
        ("README.md", "/**/README.md"),
        ("/docs/", "/docs/**/*"),
        ("docs/", "/**/docs/**/*"),
        ("\\#notes", "/**/#notes"),
        ("a\\#b", "/**/a\\#b"),
        ("path\\ with\\ spaces/", "/**/path with spaces/**/*"),
        ("a\\  b", "/**/a b"),
        ("/*", "/*"),
        ("", "/**/**/*"),
    ] {
        assert_eq!(normalized(pattern), normal, "{pattern}");
    }
}

#[test]
fn a_line_is_stripped_of_spaces_and_nuls_and_a_blank_one_is_passed() {
    assert_eq!(strip("\0 \t a b \u{b}\r\0"), "a b");
    assert_eq!(strip("\u{a0}a"), "\u{a0}a");
    let read = read(Forge::GitLab, "\u{a0}\n  # comment\n\0* @a\0\n");
    assert_eq!(skipped(&read), []);
    assert_eq!(owners(&read, &["x"]), ["@a"]);
}

#[test]
fn an_entry_naming_no_owner_takes_its_headings_and_any_other_text_is_its_owners() {
    let read = read(
        Forge::GitLab,
        "[Docs] @d\ndocs/\nnone/ plain\nboth/ plain @x\n[Docs]\nagain/\n",
    );
    assert_eq!(owners(&read, &["docs/a"]), ["@d"]);
    assert_eq!(owners(&read, &["none/a"]), Vec::<String>::new());
    assert_eq!(owners(&read, &["both/a"]), ["@x"]);
    assert_eq!(owners(&read, &["again/a"]), Vec::<String>::new());
}

#[test]
fn a_section_is_optional_only_where_every_heading_of_its_entries_is() {
    let read = read(
        Forge::GitLab,
        "^[Go]\n*.go @g\n[Ruby]\n*.rb @r\n^[Ruby]\n*.rake @r\n^[Empty]\n^[Replaced]\nx @a\n[Replaced]\n",
    );
    let optional: Vec<(&str, bool)> = read
        .sections()
        .iter()
        .map(|section| (section.name(), section.optional()))
        .collect();
    assert_eq!(
        optional,
        [
            ("codeowners", false),
            ("Go", true),
            ("Ruby", false),
            ("Empty", false),
            ("Replaced", true)
        ]
    );
    let replaced = self::read(Forge::GitLab, "^[A]\nx @a\n[A]\nx @b\n");
    assert!(!replaced.sections()[1].optional());
    assert_eq!(skipped(&replaced), [(2, "replaced")]);
}

#[test]
fn a_later_entry_of_the_same_pattern_replaces_an_exemption_and_an_exemption_an_entry() {
    let read = read(
        Forge::GitLab,
        "* @a\n!*.rb\n*.rb @b\n[S]\ndocs/ @c\n!docs/\n",
    );
    assert_eq!(skipped(&read), [(2, "replaced"), (5, "replaced")]);
    assert_eq!(owners(&read, &["x.rb"]), ["@b"]);
    assert_eq!(owners(&read, &["x.py"]), ["@a"]);
    assert_eq!(owners(&read, &["docs/x.py"]), ["@a"]);
}

/// The examples of "Syntax of `CODEOWNERS` file" in GitLab's documentation.
const DOCUMENTED: &str = "\
# Specify a default Code Owner for all files with a wildcard:
* @default-owner

# Specify multiple Code Owners to a specific file:
README.md @doc-team @tech-lead

# Specify a Code Owner to all files with a specific extension:
*.rb @ruby-owner

# Specify Code Owners with usernames or email addresses:
LICENSE @legal janedoe@gitlab.com

# Use group names to match groups and nested groups:
README @group @group/with-nested/subgroup

# Specify a Code Owner to a directory and all its contents:
/docs/ @all-docs
/docs/* @root-docs
/docs/**/*.md @markdown-docs  # Match specific file types in any subdirectory
/db/**/index.md @index-docs   # Match a specific file name in any subdirectory

# Use a section to group related rules:
[Documentation]
ee/docs    @docs
docs       @docs

# Assign a role as a Code Owner:
/config/ @@maintainer
";

#[test]
fn gitlab_owns_each_path_of_its_own_examples_as_its_documentation_says() {
    let read = read(Forge::GitLab, DOCUMENTED);
    assert_eq!(skipped(&read), []);
    for (path, expected) in [
        ("app.py", vec!["@default-owner"]),
        ("README.md", vec!["@doc-team", "@tech-lead"]),
        ("lib/x.rb", vec!["@ruby-owner"]),
        ("LICENSE", vec!["@legal", "janedoe@gitlab.com"]),
        ("a/README", vec!["@group", "@group/with-nested/subgroup"]),
        ("docs/api/x.txt", vec!["@all-docs"]),
        ("docs/x.txt", vec!["@root-docs"]),
        ("docs/api/x.md", vec!["@markdown-docs"]),
        ("docs/x.md", vec!["@markdown-docs"]),
        ("db/a/b/index.md", vec!["@index-docs"]),
        ("ee/docs", vec!["@default-owner", "@docs"]),
        ("config/app.yml", vec!["@@maintainer", "@default-owner"]),
    ] {
        assert_eq!(owners(&read, &[path]), expected, "{path}");
    }
    let markdown = &read.rules()[7];
    assert_eq!(
        markdown.owners(),
        [Owner::Name("@markdown-docs".to_owned())]
    );
    let readme = &read.rules()[4];
    assert_eq!(
        readme.owners(),
        [
            Owner::Name("@group".to_owned()),
            Owner::Group("@group/with-nested/subgroup".to_owned())
        ]
    );
    assert_eq!(read.rules()[10].section(), Some(1));
}

#[test]
fn gitlab_reads_its_documented_exclusions_in_their_own_section() {
    let read = read(
        Forge::GitLab,
        "* @username\n!pom.xml\n[Ruby]\n*.rb @ruby-team\n!/config/**/*.rb\n/config/routes.rb @ops\n[Config]\n/config/ @ops-team\n",
    );
    assert_eq!(owners(&read, &["pom.xml"]), Vec::<String>::new());
    assert_eq!(owners(&read, &["app/a.rb"]), ["@ruby-team", "@username"]);
    assert_eq!(
        owners(&read, &["config/routes.rb"]),
        ["@ops-team", "@username"]
    );
    assert_eq!(
        owners(&read, &["config/x/y.rb"]),
        ["@ops-team", "@username"]
    );
}

#[test]
fn gitlab_ignores_an_unparsable_heading_as_its_documentation_says() {
    let read = read(
        Forge::GitLab,
        "* @group\n\n[Section name\ndocs/ @docs_group\n",
    );
    assert_eq!(skipped(&read), [(3, "unclosed_heading")]);
    assert_eq!(read.sections().len(), 1);
    assert_eq!(owners(&read, &["docs/a"]), ["@docs_group"]);
    let named = self::read(
        Forge::GitLab,
        "[Docs]\ndocs/**/* @group\n\n[Section name\ndocs/ @docs_group\n",
    );
    assert_eq!(owners(&named, &["docs/a"]), ["@docs_group"]);
    assert_eq!(skipped(&named), [(2, "replaced"), (4, "unclosed_heading")]);
    assert_eq!(named.rules().len(), 1);
    assert_eq!(named.rules()[0].section(), Some(1));
}

#[test]
fn gitlab_reads_malformed_and_unknown_owners_as_its_documentation_says() {
    let read = read(
        Forge::GitLab,
        "/path/* @group user_without_at_symbol @user_with_at_symbol\n",
    );
    assert_eq!(
        owners(&read, &["path/x"]),
        ["@group", "@user_with_at_symbol"]
    );
}
