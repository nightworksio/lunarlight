use std::fmt::Write as _;

use super::*;

const SINGLE: &str = "Bump serde from 1.0.1 to 1.0.2\n\nBumps [serde](https://github.com/serde-rs/serde) from 1.0.1 to 1.0.2.\n- [Release notes](https://github.com/serde-rs/serde/releases)\n\n---\nupdated-dependencies:\n- dependency-name: serde\n  dependency-version: 1.0.2\n  dependency-type: direct:production\n  update-type: version-update:semver-patch\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>\n";

const GROUP: &str = "Bump the cargo group across 1 directory with 2 updates\n\nBumps the cargo group with 2 updates in the / directory: [serde](https://x) and [tokio](https://y).\n\nUpdates `serde` from 1.0.1 to 1.0.2\n- [Release notes](https://x)\n\nUpdates `tokio` from 1.1.0 to 1.2.0\n\n---\nupdated-dependencies:\n- dependency-name: serde\n  dependency-version: 1.0.2\n  dependency-type: direct:production\n  update-type: version-update:semver-patch\n  dependency-group: cargo\n- dependency-name: tokio\n  dependency-version: 1.2.0\n  dependency-type: direct:production\n  update-type: version-update:semver-minor\n  dependency-group: cargo\n...\n";

fn read(message: &str) -> Bumps {
    Bumps::read(message).expect("a bot's message")
}

fn packages(bumps: &Bumps) -> Vec<(&str, Option<&str>, &str, &str)> {
    bumps
        .updates
        .iter()
        .map(|update| {
            (
                update.bump.package.as_str(),
                update.bump.from.as_deref(),
                update.bump.to.as_deref().unwrap(),
                update.evidence.name(),
            )
        })
        .collect()
}

#[test]
fn a_single_update_is_its_sentence_and_its_block() {
    let bumps = read(SINGLE);
    assert_eq!(bumps.group, None);
    assert_eq!(
        packages(&bumps),
        [("serde", Some("1.0.1"), "1.0.2", "both")]
    );
    let update = &bumps.updates[0];
    assert_eq!(update.dependency_type.as_deref(), Some("direct:production"));
    assert_eq!(
        update.update_type.as_deref(),
        Some("version-update:semver-patch")
    );
    assert_eq!(update.group, None);
}

#[test]
fn a_group_is_each_of_its_lines() {
    let bumps = read(GROUP);
    assert_eq!(bumps.group.as_deref(), Some("cargo"));
    assert_eq!(bumps.declared, Some(2));
    assert_eq!(
        packages(&bumps),
        [
            ("serde", Some("1.0.1"), "1.0.2", "both"),
            ("tokio", Some("1.1.0"), "1.2.0", "both"),
        ]
    );
    assert_eq!(bumps.updates[1].group.as_deref(), Some("cargo"));
}

#[test]
fn a_message_with_no_block_holds_its_text_alone() {
    let message = GROUP.split("---\n").next().unwrap();
    let bumps = read(message);
    assert!(
        bumps
            .updates
            .iter()
            .all(|update| update.evidence == Evidence::Text)
    );
    assert_eq!(bumps.updates[0].update_type, None);
}

#[test]
fn a_message_cut_short_keeps_the_block_s_packages() {
    let message = "Bump the cargo group with 2 updates\n\n---\nupdated-dependencies:\n- dependency-name: serde\n  dependency-version: \"1.0.2\"\n- dependency-name: tokio\n- dependency-name: ''\n  dependency-version: 1\n...\n";
    let bumps = read(message);
    assert_eq!(bumps.declared, Some(2));
    assert_eq!(packages(&bumps), [("serde", None, "1.0.2", "metadata")]);
}

#[test]
fn the_text_stands_where_the_block_says_another_version() {
    let message = SINGLE.replace("dependency-version: 1.0.2", "dependency-version: 9.9.9");
    let bumps = read(&message);
    assert_eq!(
        packages(&bumps),
        [("serde", Some("1.0.1"), "1.0.2", "text_over_metadata")]
    );
    assert_eq!(
        bumps.updates[0].update_type.as_deref(),
        Some("version-update:semver-patch")
    );
}

#[test]
fn a_block_without_a_version_says_none_and_keeps_its_other_fields() {
    for version in ["", "  dependency-version: next\n"] {
        let message = SINGLE.replace("  dependency-version: 1.0.2\n", version);
        let bumps = read(&message);
        assert_eq!(
            packages(&bumps),
            [("serde", Some("1.0.1"), "1.0.2", "text")]
        );
        assert_eq!(
            bumps.updates[0].dependency_type.as_deref(),
            Some("direct:production")
        );
    }
    // An entry that agrees is taken before one without a version, and that
    // one before an entry that says another version.
    let entry = |version: &str, kind: &str| {
        format!("- dependency-name: serde\n{version}  dependency-type: {kind}\n")
    };
    let block = |entries: &[String]| {
        format!(
            "Bump serde from 1.0.1 to 1.0.2\n\n---\nupdated-dependencies:\n{}...\n",
            entries.concat()
        )
    };
    let (agrees, none, other) = (
        entry("  dependency-version: 1.0.2\n", "agrees"),
        entry("", "none"),
        entry("  dependency-version: 9\n", "other"),
    );
    // An entry left over that says a version is the block's alone.
    let left = ("serde", None, "9", "metadata");
    for (entries, kind, evidence) in [
        (vec![other.clone(), none.clone(), agrees], "agrees", "both"),
        (vec![other.clone(), none], "none", "text"),
        (vec![other], "other", "text_over_metadata"),
    ] {
        let bumps = read(&block(&entries));
        let mut expected = vec![("serde", Some("1.0.1"), "1.0.2", evidence)];
        if evidence != "text_over_metadata" {
            expected.push(left);
        }
        assert_eq!(packages(&bumps), expected);
        assert_eq!(bumps.updates[0].dependency_type.as_deref(), Some(kind));
    }
}

#[test]
fn a_package_the_text_does_not_name_is_the_block_s_alone() {
    let message = GROUP.replace("Updates `tokio` from 1.1.0 to 1.2.0\n", "");
    assert_eq!(
        packages(&read(&message)),
        [
            ("serde", Some("1.0.1"), "1.0.2", "both"),
            ("tokio", None, "1.2.0", "metadata"),
        ]
    );
}

#[test]
fn a_title_alone_is_a_single_update() {
    let bumps = read("chore(deps): Bump serde from 1.0.1 to 1.0.2 in /web");
    assert_eq!(
        packages(&bumps),
        [("serde", Some("1.0.1"), "1.0.2", "text")]
    );
}

#[test]
fn a_requirement_is_read_from_the_resolved_version() {
    let message = "Update rubocop requirement from ~> 0.80 to ~> 0.81\n\nUpdates the requirements on [rubocop](https://x) to permit the latest version.\nUpdates `rubocop` to 0.81.0\n";
    assert_eq!(
        packages(&read(message)),
        [("rubocop", None, "0.81.0", "text")]
    );
}

#[test]
fn a_list_of_packages_is_a_subject_when_the_body_names_them() {
    let message =
        "Bump serde and tokio\n\nUpdates `serde` from 1 to 2\nUpdates `tokio` from 3 to 4\n";
    assert_eq!(read(message).updates.len(), 2);
    let message = "Bump serde, tokio and syn in /web\n\nUpdates `serde` from 1 to 2\nUpdates `tokio` from 3 to 4\n";
    assert!(Bumps::read(message).is_none());
    // Every package the subject names is one the body names.
    let message = "Bump a, b and c\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 2\n- dependency-name: c\n  dependency-version: 4\n";
    assert!(Bumps::read(message).is_none());
    // One package is no list.
    let message = "Bump serde\n\nUpdates `serde` from 1 to 2\n";
    assert!(Bumps::read(message).is_none());
}

#[test]
fn the_same_package_in_two_directories_is_two_updates_unless_alike() {
    let message = "Bump the npm group across 2 directories with 3 updates\n\nUpdates `a` from 1 to 2\nUpdates `a` from 1 to 2\nUpdates `a` from 5 to 6\n";
    assert_eq!(read(message).updates.len(), 2);
}

#[test]
fn a_message_that_is_no_bot_s_is_none() {
    for message in [
        "",
        "Fix the parser",
        "Fix the parser\n\nUpdates `serde` from 1 to 2\n",
        "Bump the cargo group with 2 updates\n\nNothing here.\n",
        "Bump the group\n\nUpdates `a` from 1 to 2\n",
        "Bump the my group with 1 update\n",
        "Bump a and b\n\nUpdates `a` from x to y\n",
        "Bump a and b\n\nUpdates `a` from 1 to 2\n",
        "Bump version\n\nUpdates `a` from 1 to 2\n",
        "Bump the x group\n\nUpdates `` from 1 to 2\nUpdates `a b` from 1 to 2\nUpdates `a` 1 to 2\n",
        "Bump the x group with 1 update\n\nMoves a from 1 to 2.\n",
    ] {
        assert_eq!(Bumps::read(message), None, "{message:?}");
    }
}

#[test]
fn the_other_sentences_of_a_bot_are_read() {
    let message = "Bump the x group with 3 updates\n\nBumps `a` from 1 to 2.\nBumps b from 3 to 4.\nBumps the c group with 1 update\nBumps [d](https://x) from 5 to 6\nbumps [e](https://x) from 7 to 8.\n";
    assert_eq!(
        packages(&read(message)),
        [
            ("a", Some("1"), "2", "text"),
            ("b", Some("3"), "4", "text"),
            ("e", Some("7"), "8", "text"),
        ]
    );
}

#[test]
fn the_block_is_read_within_its_lines() {
    let message = "Bump the x group with 1 update\n\nUpdates `a` from 1 to 2\n\n---\nupdated-dependencies:\n- dependency-name: a\n  odd line\n  other-key: 1\n  dependency-version: 2\nnot yaml\n- dependency-name: z\n  dependency-version: 1\n";
    let bumps = read(message);
    assert_eq!(packages(&bumps), [("a", Some("1"), "2", "both")]);
    let long = "x".repeat(MOST_FIELD_BYTES + 1);
    let message = format!(
        "Bump the x group with 1 update\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: {long}\n  update-type: {long}\n"
    );
    assert_eq!(Bumps::read(&message), None);
    let message =
        "Bump the x group with 1 update\n\n---\nupdated-dependencies:\n  dependency-name: a\n";
    assert_eq!(Bumps::read(message), None);
    // A value of the most bytes is read.
    let name = "x".repeat(MOST_FIELD_BYTES);
    let message = format!(
        "Bump the x group with 1 update\n\n---\nupdated-dependencies:\n- dependency-name: {name}\n  dependency-version: 2\n"
    );
    assert_eq!(
        packages(&read(&message)),
        [(name.as_str(), None, "2", "metadata")]
    );
}

/// A block's name is a package's only where a title's would be: one word,
/// with no comma. Quotes let a value hold what a bare one cannot, so `" "`
/// and `','` are names of nothing.
#[test]
fn a_block_name_with_a_space_or_a_comma_names_no_package() {
    for name in ["a b", "a,b", ",", "' '", "\" \"", "','"] {
        let message = format!(
            "Bump the x group with 1 update\n\n---\nupdated-dependencies:\n- dependency-name: {name}\n  dependency-version: 2\n"
        );
        assert_eq!(Bumps::read(&message), None, "{name}");
    }
    let message = "Bump the x group with 1 update\n\nUpdates `a` from 1 to 2\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 2\n- dependency-name: b c\n  dependency-version: 3\n";
    assert_eq!(packages(&read(message)), [("a", Some("1"), "2", "both")]);
}

#[test]
fn a_message_and_its_updates_are_bounded() {
    let mut many = String::new();
    for index in 0..MOST_UPDATES + 5 {
        writeln!(many, "Updates `p{index}` from 1 to 2").unwrap();
    }
    let bumps = read(&format!("Bump the x group with 261 updates\n\n{many}"));
    assert_eq!(bumps.updates.len(), MOST_UPDATES);
    assert_eq!(bumps.declared, Some(261));
    let mut block = String::new();
    for index in 0..MOST_UPDATES + 5 {
        write!(
            block,
            "- dependency-name: q{index}\n  dependency-version: 2\n"
        )
        .unwrap();
    }
    let message = format!(
        "Bump the x group with 1 update\n\nUpdates `a` from 1 to 2\n\n---\nupdated-dependencies:\n{block}"
    );
    assert_eq!(read(&message).updates.len(), MOST_UPDATES);
    let message = format!("Bump a from 1 to 2\n\n{}", "x".repeat(MOST_MESSAGE_BYTES));
    assert_eq!(Bumps::read(&message), None);
    // One of the most bytes is read.
    let head = "Bump a from 1 to 2\n\n";
    let message = format!("{head}{}", "x".repeat(MOST_MESSAGE_BYTES - head.len()));
    assert_eq!(packages(&read(&message)), [("a", Some("1"), "2", "text")]);
}

#[test]
fn a_long_name_or_line_is_not_read() {
    let name = "n".repeat(MOST_FIELD_BYTES + 1);
    let message = format!("Bump the x group with 1 update\n\nUpdates `{name}` from 1 to 2\n");
    assert_eq!(Bumps::read(&message), None);
    // A name of the most bytes is read.
    let name = "n".repeat(MOST_FIELD_BYTES);
    let message = format!("Bump the x group with 1 update\n\nUpdates `{name}` from 1 to 2\n");
    assert_eq!(
        packages(&read(&message)),
        [(name.as_str(), Some("1"), "2", "text")]
    );
    let versions = "1".repeat(MOST_FIELD_BYTES * 2 + 1);
    let message = format!("Bump the x group with 1 update\n\nUpdates `a` from {versions} to 2\n");
    assert_eq!(Bumps::read(&message), None);
    // Versions that fill what follows the name to its most bytes are read.
    let to = "2".repeat(MOST_FIELD_BYTES * 2 - " from 1 to ".len());
    let message = format!("Bump the x group with 1 update\n\nUpdates `a` from 1 to {to}\n");
    assert_eq!(
        packages(&read(&message)),
        [("a", Some("1"), to.as_str(), "text")]
    );
}

#[test]
fn a_count_is_a_number_that_fits_a_u32() {
    for (count, declared) in [
        ("4294967295", Some(u32::MAX)),
        ("4294967296", None),
        ("+3", Some(3)),
        ("-3", None),
        ("x", None),
    ] {
        let message = format!("Bump the x group with {count} updates\n\nUpdates `a` from 1 to 2\n");
        assert_eq!(read(&message).declared, declared, "{count}");
    }
}
