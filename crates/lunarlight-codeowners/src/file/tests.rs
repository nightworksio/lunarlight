use super::*;
use crate::Reason;

pub(crate) fn read(forge: Forge, text: &str) -> Codeowners {
    Codeowners::read(forge, text).unwrap()
}

/// The owners of `paths` together, each once, sorted.
pub(crate) fn owners(read: &Codeowners, paths: &[&str]) -> Vec<String> {
    let mut written: Vec<String> = Vec::new();
    for path in paths {
        for owner in read.owners(path).unwrap().owners() {
            if !written.contains(&owner.to_string()) {
                written.push(owner.to_string());
            }
        }
    }
    written.sort();
    written
}

/// The GitLab sections `paths` fall in, sorted, the default one left out.
fn sections(read: &Codeowners, paths: &[&str]) -> Vec<String> {
    let mut named: Vec<String> = Vec::new();
    for path in paths {
        for rule in read.owners(path).unwrap().rules() {
            let section = rule.section().and_then(|at| read.sections().get(at));
            if let Some(section) = section.filter(|section| section.name() != "codeowners")
                && !named.contains(&section.name().to_owned())
            {
                named.push(section.name().to_owned());
            }
        }
    }
    named.sort();
    named
}

pub(crate) fn skipped(read: &Codeowners) -> Vec<(usize, &'static str)> {
    read.skipped()
        .iter()
        .map(|skipped| (skipped.line(), skipped.reason().kind()))
        .collect()
}

const GITHUB: &str = "\
# The default owners.
*       @global-owner1 @global-owner2
*.js    @js-owner #This is an inline comment.
*.go docs@example.com
*.txt @octo-org/octocats
/apps/ @octocat
/apps/github
!/secret/ @nobody
";

#[test]
fn on_github_the_last_matching_line_wins() {
    let read = read(Forge::GitHub, GITHUB);
    assert_eq!(owners(&read, &["src/a.js"]), ["@js-owner"]);
    assert_eq!(
        owners(&read, &["README"]),
        ["@global-owner1", "@global-owner2"]
    );
    assert_eq!(owners(&read, &["main.go"]), ["docs@example.com"]);
    assert_eq!(owners(&read, &["apps/x.txt"]), ["@octocat"]);
    assert_eq!(owners(&read, &["apps/github/x.js"]), Vec::<String>::new());
    assert_eq!(
        owners(&read, &["a.js", "b.txt"]),
        ["@js-owner", "@octo-org/octocats"]
    );
    let team = read.owners("a.txt").unwrap();
    assert_eq!(
        team.owners(),
        [&Owner::Team("@octo-org/octocats".to_owned())]
    );
    assert_eq!(team.rules().len(), 1);
    assert_eq!(team.rules()[0].line(), 5);
    assert_eq!(sections(&read, &["a.js"]), Vec::<String>::new());
    assert_eq!(skipped(&read), [(8, "negated")]);
    assert_eq!(read.forge(), Forge::GitHub);
    assert_eq!(read.sections(), [] as [Section; 0]);
}

#[test]
fn on_github_a_line_naming_no_owner_wins_with_none() {
    let read = read(Forge::GitHub, "/apps/ @octocat\n/apps/github\n");
    let ownership = read.owners("apps/github/hook.rb").unwrap();
    assert_eq!(ownership.rules().len(), 1);
    assert_eq!(ownership.rules()[0].line(), 2);
    assert_eq!(ownership.owners(), [] as [&Owner; 0]);
    assert_eq!(
        read.owners("src/Money.php").unwrap().rules(),
        [] as [&Rule; 0]
    );
}

#[test]
fn a_skipped_line_matches_nothing_and_an_earlier_line_wins() {
    let read = read(
        Forge::GitHub,
        "* @a\nx[y] @b\n/x @c plain\n\\#x @d\nx\\y @e\n",
    );
    for path in ["x[y]", "x", "#x", "x\\y", "xy"] {
        assert_eq!(owners(&read, &[path]), ["@a"], "{path}");
    }
    assert_eq!(
        skipped(&read),
        [
            (2, "class"),
            (3, "not_an_owner"),
            (4, "escaped_comment"),
            (5, "escape")
        ]
    );
    assert_eq!(
        read.skipped()[1].reason(),
        &Reason::NotAnOwner {
            word: "plain".to_owned()
        }
    );
}

const GITLAB: &str = "\
# Required for all files
* @general-approvers

[Documentation] @docs-team
docs/
README.md
*.txt

^[Database][2] @database-team
model/db/
model/db/database-setup.md @docs-team
";

#[test]
fn on_gitlab_every_section_applies_and_its_last_matching_entry_wins() {
    let read = read(Forge::GitLab, GITLAB);
    assert_eq!(
        owners(&read, &["model/db/CHANGELOG.txt"]),
        ["@database-team", "@docs-team", "@general-approvers"]
    );
    assert_eq!(
        sections(&read, &["model/db/CHANGELOG.txt"]),
        ["Database", "Documentation"]
    );
    assert_eq!(
        owners(&read, &["model/db/database-setup.md"]),
        ["@docs-team", "@general-approvers"]
    );
    assert_eq!(
        sections(&read, &["model/db/database-setup.md"]),
        ["Database"]
    );
    assert_eq!(owners(&read, &["src/main.rs"]), ["@general-approvers"]);
    assert_eq!(sections(&read, &["src/main.rs"]), Vec::<String>::new());
    assert_eq!(skipped(&read), []);
    let database = read.owners("model/db/x").unwrap();
    let rule = database.rules()[1];
    assert_eq!(
        (rule.line(), rule.optional(), rule.approvals()),
        (10, true, 2)
    );
    let names: Vec<(&str, bool)> = read
        .sections()
        .iter()
        .map(|section| (section.name(), section.optional()))
        .collect();
    assert_eq!(
        names,
        [
            ("codeowners", false),
            ("Documentation", false),
            ("Database", true)
        ]
    );
}

#[test]
fn gitlab_combines_sections_by_name_ignoring_case_keeping_the_first_case() {
    let read = read(
        Forge::GitLab,
        "[Documentation]\nREADME.md @docs\n[Database]\nREADME.md @database\n[DOCUMENTATION]\nREADME.md @docs2\n",
    );
    assert_eq!(owners(&read, &["README.md"]), ["@database", "@docs2"]);
    assert_eq!(
        sections(&read, &["README.md"]),
        ["Database", "Documentation"]
    );
    assert_eq!(skipped(&read), [(2, "replaced")]);
    assert_eq!(read.skipped()[0].reason(), &Reason::Replaced { by: 6 });
}

#[test]
fn a_gitlab_exemption_takes_a_path_out_of_its_own_section_alone() {
    let read = read(
        Forge::GitLab,
        "* @g\n[Docs]\n*.md @a\n!docs/x.md\n[Other]\n!y.md\n*.md @b\n",
    );
    assert_eq!(owners(&read, &["docs/x.md"]), ["@b", "@g"]);
    assert_eq!(sections(&read, &["docs/x.md"]), ["Other"]);
    assert_eq!(owners(&read, &["y.md"]), ["@a", "@g"]);
    assert_eq!(sections(&read, &["y.md"]), ["Docs"]);
    assert_eq!(owners(&read, &["z.md"]), ["@a", "@b", "@g"]);
    let exemption = &read.rules()[2];
    assert!(exemption.negated());
    assert_eq!(exemption.pattern(), "docs/x.md");
    assert_eq!(exemption.owners(), [] as [Owner; 0]);
}

#[test]
fn a_gitlab_heading_named_codeowners_goes_on_with_the_default_section() {
    let read = read(
        Forge::GitLab,
        "* @g\n[Docs]\n* @d\n[CodeOwners]\n* @h\n[ ]\n* @s\n[Name][@owner] @x\n* \n",
    );
    assert_eq!(owners(&read, &["x"]), ["@d", "@h", "@s"]);
    assert_eq!(sections(&read, &["x"]), [" ", "Docs", "Name"]);
    assert_eq!(skipped(&read), [(1, "replaced")]);
    let named = self::read(Forge::GitLab, "[Name][@owner] @x\nx\n");
    assert_eq!(owners(&named, &["x"]), Vec::<String>::new());
    assert_eq!(sections(&named, &["x"]), ["Name"]);
}

#[test]
fn a_first_gitlab_heading_is_named_as_written_while_the_default_section_is_the_last() {
    let read = read(
        Forge::GitLab,
        "* @g\n[CODEOWNERS]\n* @first\n[Codeowners]\n* @again\n",
    );
    let names: Vec<&str> = read.sections().iter().map(Section::name).collect();
    assert_eq!(names, ["codeowners", "CODEOWNERS"]);
    assert_eq!(owners(&read, &["x"]), ["@again", "@first"]);
    assert_eq!(skipped(&read), [(1, "replaced")]);
}

#[test]
fn gitlab_reads_entries_after_a_broken_heading_as_the_previous_sections() {
    let read = read(
        Forge::GitLab,
        "[Docs] @d\ndocs/\n[Broken\nREADME.md\nnone/ plain\npath\\ with\\ spaces/*.md @s\n",
    );
    assert_eq!(owners(&read, &["README.md"]), ["@d"]);
    assert_eq!(sections(&read, &["README.md"]), ["Docs"]);
    assert_eq!(owners(&read, &["none/x"]), Vec::<String>::new());
    assert_eq!(owners(&read, &["path with spaces/a.md"]), ["@s"]);
    assert_eq!(skipped(&read), [(3, "unclosed_heading")]);
    let bare = self::read(Forge::GitLab, "[Docs]\ndocs/\n");
    assert_eq!(owners(&bare, &["docs/a"]), Vec::<String>::new());
    assert_eq!(sections(&bare, &["docs/a"]), ["Docs"]);
}

#[test]
fn on_forgejo_every_matching_line_applies_and_a_negative_one_to_the_rest() {
    let read = read(
        Forge::Forgejo,
        ".*\\\\.go @a # a comment\ndocs/.* org/team\n!README\\\\.md b\n(x @c\nonly\nx a/b/c\nx\\{9999} @d\n",
    );
    assert_eq!(owners(&read, &["x.go"]), ["@a", "@b"]);
    assert_eq!(owners(&read, &["README.md"]), Vec::<String>::new());
    assert_eq!(owners(&read, &["docs/x"]), ["@b", "@org/team"]);
    assert_eq!(owners(&read, &["(x", "only", "x"]), ["@b"]);
    assert_eq!(
        skipped(&read),
        [(4, "regex"), (5, "no_owner"), (6, "no_owner"), (7, "regex")]
    );
    let bare = self::read(Forge::Forgejo, " \\\n");
    assert_eq!(skipped(&bare), []);
}

#[test]
fn a_forgejo_expression_compiling_past_its_bound_is_skipped() {
    let limits = Limits::new().compiled_line(1024);
    let read = Codeowners::with(Forge::Forgejo, "a{1000} @a\nb @b\n", limits).unwrap();
    assert_eq!(skipped(&read), [(1, "compiled")]);
    assert_eq!(read.skipped()[0].reason(), &Reason::Compiled { most: 1024 });
    assert_eq!(owners(&read, &["b"]), ["@b"]);
}

#[test]
fn a_file_past_its_bounds_is_refused_whole() {
    let mut text = "* @a\n".to_owned();
    text.push_str(&"#".repeat(Limits::new().most_bytes() - text.len()));
    let read = self::read(Forge::GitHub, &text);
    assert_eq!(owners(&read, &["x"]), ["@a"]);
    text.push('#');
    assert_eq!(
        Codeowners::read(Forge::GitHub, &text).unwrap_err(),
        Error::TooLong {
            bytes: 3 * 1024 * 1024 + 1,
            most: 3 * 1024 * 1024
        }
    );

    let mut lines = "* @a\n".repeat(4000);
    let read = self::read(Forge::GitHub, &lines);
    assert_eq!(owners(&read, &["x"]), ["@a"]);
    lines.push_str("* @b\n");
    assert_eq!(
        Codeowners::read(Forge::GitHub, &lines).unwrap_err(),
        Error::TooManyLines {
            lines: 4001,
            most: 4000
        }
    );
    let small = Limits::new().bytes(4).lines(1);
    assert_eq!(
        Codeowners::with(Forge::GitLab, "* @a\n", small).unwrap_err(),
        Error::TooLong { bytes: 5, most: 4 }
    );
    assert!(Codeowners::with(Forge::GitLab, "*", small).is_ok());
    let one = Limits::new().lines(1);
    assert!(Codeowners::with(Forge::GitLab, "* @a\n", one).is_ok());
    assert_eq!(
        Codeowners::with(Forge::GitLab, "* @a\n\n", one).unwrap_err(),
        Error::TooManyLines { lines: 2, most: 1 }
    );
}

#[test]
fn a_line_is_read_up_to_its_most_bytes_on_every_forge() {
    let limits = Limits::new().line_bytes(8);
    for (forge, most, past) in [
        (Forge::GitHub, "*.rs  @a", "*.rs   @b"),
        (Forge::GitLab, "*.rs  @a", "*.rs   @b"),
        (Forge::Forgejo, "x.rs  @a", "x.rs   @b"),
    ] {
        let read = Codeowners::with(forge, &format!("{most}\n{past}\n"), limits).unwrap();
        assert_eq!(skipped(&read), [(2, "too_long")], "{forge}");
        assert_eq!(read.skipped()[0].reason(), &Reason::TooLong { bytes: 9 });
        assert_eq!(read.rules().len(), 1, "{forge}");
    }
}

#[test]
fn a_pattern_is_read_up_to_its_most_bytes_on_every_forge() {
    let limits = Limits::new().pattern_bytes(4);
    assert_eq!(Limits::new().most_pattern_bytes(), 4096);
    assert_eq!(limits.most_pattern_bytes(), 4);
    for (forge, text) in [
        (Forge::GitHub, "*.rs @a\n*.rst @b\n"),
        (Forge::GitLab, "!*.rs\n!*.rst\n"),
        // The `\` a word drops is not counted, nor the `!` that negates.
        (Forge::Forgejo, "!a\\.rs @a\nab\\.rs @b\n"),
    ] {
        let read = Codeowners::with(forge, text, limits).unwrap();
        assert_eq!(skipped(&read), [(2, "pattern_too_long")], "{forge}");
        assert_eq!(read.rules().len(), 1, "{forge}");
    }
}

#[test]
fn a_file_written_again_reads_back_as_it_was_read() {
    for (forge, text, written) in [
        (
            Forge::GitHub,
            "# owners\n*   @a  @o/t # x\n/docs/\n!x @b\ndocs/* d@example.com\n",
            "* @a @o/t\n/docs/\ndocs/* d@example.com\n",
        ),
        (
            Forge::Forgejo,
            "docs/.* @a o/t # x\n!READ\\\\.md b\na\\ b\\#c @c\\  # owner\n",
            "docs/.* @a @o/t\n!READ\\\\.md @b\na\\ b\\#c @c\\  #\n",
        ),
        (
            Forge::GitLab,
            "x @a\n[CODEOWNERS][2]\ny @b\n^[Docs] @d\nz\n[docs]\nv\\\ntrail\\  q\nnul\0 q\n[Empty]\n",
            "x @a\n[CODEOWNERS][2]\ny @b\n^[Docs]\nz @d\n[Docs]\nv\\\ntrail\\  #\nnul\0 #\n[Empty]\n",
        ),
        (
            Forge::GitLab,
            "[Src] @lead\nends\\\n!gone\nkept @k\n",
            "[Src] @lead\nends\\\n[Src]\n!gone\nkept @k\n",
        ),
        // A section with no rule before one with rules keeps its heading.
        (
            Forge::GitLab,
            "[Empty]\n[Src]\nx @a\n",
            "[Empty]\n[Src]\nx @a\n",
        ),
    ] {
        let read = Codeowners::read(forge, text).unwrap();
        assert_eq!(read.write(), written, "{forge}");
        let again = Codeowners::read(forge, written).unwrap();
        assert_eq!(skipped(&again), [], "{forge}");
        assert_eq!(again.sections(), read.sections(), "{forge}");
        let rules = |file: &Codeowners| -> Vec<Rule> {
            file.rules()
                .iter()
                .map(|rule| Rule {
                    line: 0,
                    ..rule.clone()
                })
                .collect()
        };
        assert_eq!(rules(&again), rules(&read), "{forge}");
        assert_eq!(again.write(), written, "{forge}");
    }
}

#[test]
fn a_file_with_no_rule_is_written_as_nothing() {
    for forge in [Forge::GitHub, Forge::GitLab, Forge::Forgejo] {
        assert_eq!(read(forge, "# nothing\n\n").write(), "", "{forge}");
    }
}

#[test]
fn a_line_names_at_most_its_owners_on_every_forge() {
    let limits = Limits::new().owners(2);
    for (forge, pattern) in [
        (Forge::GitHub, "*"),
        (Forge::GitLab, "*"),
        (Forge::Forgejo, ".*"),
    ] {
        let text = format!("{pattern} @a @b\n{pattern} @a @b @c\n");
        let read = Codeowners::with(forge, &text, limits).unwrap();
        assert_eq!(skipped(&read), [(2, "too_many_owners")], "{forge}");
        assert_eq!(
            read.skipped()[0].reason(),
            &Reason::TooManyOwners { owners: 3 }
        );
        assert_eq!(owners(&read, &["x"]), ["@a", "@b"], "{forge}");
    }
    let commented = Codeowners::with(Forge::GitHub, "* @a @b # @c @d\n", limits).unwrap();
    assert_eq!(skipped(&commented), []);
    let heading = Codeowners::with(Forge::GitLab, "[A] @a @b @c\n* \n", limits).unwrap();
    assert_eq!(skipped(&heading), [(1, "too_many_owners")]);
    let full = Codeowners::with(Forge::GitLab, "[A] @a @b\n* \n", limits).unwrap();
    assert_eq!(skipped(&full), []);
    assert_eq!(owners(&full, &["x"]), ["@a", "@b"]);
    assert_eq!(owners(&heading, &["x"]), Vec::<String>::new());
    // GitLab finds owners anywhere, so they are counted as found: one word
    // may name several, and a name written twice is one owner.
    let worded = Codeowners::with(Forge::GitLab, "* @a/@b\n* @a @a @a\n", limits).unwrap();
    assert_eq!(skipped(&worded), [(1, "too_many_owners")]);
    assert_eq!(
        worded.skipped()[0].reason(),
        &Reason::TooManyOwners { owners: 3 }
    );
    assert_eq!(owners(&worded, &["x"]), ["@a"]);
    let one_word = Codeowners::with(Forge::GitLab, "[A] @a/@b\n* \n", limits).unwrap();
    assert_eq!(skipped(&one_word), [(1, "too_many_owners")]);
}

#[test]
fn a_path_past_its_most_bytes_is_not_asked_about() {
    let read = read(Forge::GitHub, "* @a\n");
    let most = Limits::new().most_path_bytes();
    assert_eq!(owners(&read, &[&"x".repeat(most)]), ["@a"]);
    assert_eq!(
        read.owners(&"x".repeat(most + 1)).unwrap_err(),
        Error::PathTooLong {
            bytes: most + 1,
            most
        }
    );
    let empty = self::read(Forge::GitHub, "# nothing\n\n");
    assert_eq!(empty.owners("x").unwrap().rules(), [] as [&Rule; 0]);
    assert_eq!(empty.rules(), [] as [Rule; 0]);
    let none = self::read(Forge::Forgejo, "");
    assert_eq!(none.owners("x").unwrap().rules(), [] as [&Rule; 0]);
}

#[test]
fn an_ownership_names_each_owner_once_in_the_order_its_rules_name_them() {
    let read = read(Forge::Forgejo, "a.* @x @y\n.*b @y @z @x\n");
    let ownership = read.owners("ab").unwrap();
    let written: Vec<&str> = ownership
        .owners()
        .iter()
        .map(|owner| owner.as_str())
        .collect();
    assert_eq!(written, ["@x", "@y", "@z"]);
    let lines: Vec<usize> = ownership.rules().iter().map(|rule| rule.line()).collect();
    assert_eq!(lines, [1, 2]);
}
