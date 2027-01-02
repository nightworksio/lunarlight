use std::fmt::Write as _;

use super::*;

const SINGLE: &str = "Bump serde from 1.0.1 to 1.0.2\n\nBumps [serde](https://github.com/serde-rs/serde) from 1.0.1 to 1.0.2.\n- [Release notes](https://github.com/serde-rs/serde/releases)\n\n---\nupdated-dependencies:\n- dependency-name: serde\n  dependency-version: 1.0.2\n  dependency-type: direct:production\n  update-type: version-update:semver-patch\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>\n";

const GROUP: &str = "Bump the cargo group across 1 directory with 2 updates\n\nBumps the cargo group with 2 updates in the / directory: [serde](https://x) and [tokio](https://y).\n\nUpdates `serde` from 1.0.1 to 1.0.2\n- [Release notes](https://x)\n\nUpdates `tokio` from 1.1.0 to 1.2.0\n\n---\nupdated-dependencies:\n- dependency-name: serde\n  dependency-version: 1.0.2\n  dependency-type: direct:production\n  update-type: version-update:semver-patch\n  dependency-group: cargo\n- dependency-name: tokio\n  dependency-version: 1.2.0\n  dependency-type: direct:production\n  update-type: version-update:semver-minor\n  dependency-group: cargo\n...\n";

fn read(message: &str) -> Bumps {
    Bumps::read(message).expect("a bot's message")
}

/// Each update's package, versions and evidence; a version it goes to that
/// the block does not say is `-`.
fn packages(bumps: &Bumps) -> Vec<(&str, Option<&str>, &str, &str)> {
    bumps
        .updates
        .iter()
        .map(|update| {
            (
                update.bump.package.as_str(),
                update.bump.from.as_deref(),
                update.bump.to.as_deref().unwrap_or("-"),
                update.evidence.name(),
            )
        })
        .collect()
}

/// A group's message of `count` updates, `text` in its body and `entries`
/// in its block.
fn grouped(count: usize, text: &str, entries: &str) -> String {
    format!(
        "Bump the x group with {count} updates\n\n{text}\n---\nupdated-dependencies:\n{entries}...\n"
    )
}

#[test]
fn a_single_update_is_its_sentence_and_its_block() {
    let bumps = read(SINGLE);
    assert_eq!(bumps.group, None);
    assert_eq!(bumps.left_out, 0);
    assert!(bumps.complete());
    assert_eq!(
        packages(&bumps),
        [("serde", Some("1.0.1"), "1.0.2", "both")]
    );
    let update = &bumps.updates[0];
    assert_eq!(update.dependency_type.as_deref(), Some("direct:production"));
    assert_eq!(
        update.step_type.as_deref(),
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
    assert!(bumps.complete());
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
    assert_eq!(bumps.updates[0].step_type, None);
}

#[test]
fn a_message_cut_short_keeps_the_block_s_packages() {
    let message = "Bump the cargo group with 2 updates\n\n---\nupdated-dependencies:\n- dependency-name: serde\n  dependency-version: \"1.0.2\"\n- dependency-name: tokio\n- dependency-name: ''\n  dependency-version: 1\n...\n";
    let bumps = read(message);
    assert_eq!(bumps.declared, Some(2));
    assert_eq!(
        packages(&bumps),
        [
            ("serde", None, "1.0.2", "metadata"),
            ("tokio", None, "-", "metadata"),
        ]
    );
    assert_eq!(bumps.left_out, 1);
    assert!(!bumps.complete());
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
        bumps.updates[0].step_type.as_deref(),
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
    // An entry left over is the block's alone, with or without a version.
    let (left, unsaid) = (
        ("serde", None, "9", "metadata"),
        ("serde", None, "-", "metadata"),
    );
    for (entries, kind, evidence, rest) in [
        (
            vec![other.clone(), none.clone(), agrees],
            "agrees",
            "both",
            vec![left, unsaid],
        ),
        (vec![other.clone(), none], "none", "text", vec![left]),
        (vec![other], "other", "text_over_metadata", vec![]),
    ] {
        let bumps = read(&block(&entries));
        let mut expected = vec![("serde", Some("1.0.1"), "1.0.2", evidence)];
        expected.extend(rest);
        assert_eq!(packages(&bumps), expected);
        assert_eq!(bumps.updates[0].dependency_type.as_deref(), Some(kind));
        assert!(bumps.complete());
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
fn a_requirement_is_read_from_the_resolved_version_and_the_title() {
    // The title's requirement is no version the body says, so it is kept
    // beside the version the body resolves it to.
    let message = "Update rubocop requirement from ~> 0.80 to ~> 0.81\n\nUpdates the requirements on [rubocop](https://x) to permit the latest version.\nUpdates `rubocop` to 0.81.0\n";
    assert_eq!(
        packages(&read(message)),
        [
            ("rubocop", None, "0.81.0", "text"),
            ("rubocop", Some("~> 0.80"), "~> 0.81", "text")
        ]
    );
}

/// A title the body does not say is an update of its own, so that a
/// title's major is never judged by the body's patch or by another
/// package alone.
#[test]
fn a_title_the_text_does_not_say_is_kept_beside_it() {
    let title = "Bump a from 1.0.0 to 2.0.0\n\n";
    for (body, expected) in [
        (
            "Bumps [b](https://x) from 1.0.0 to 1.0.1.\n",
            vec![
                ("b", Some("1.0.0"), "1.0.1", "text"),
                ("a", Some("1.0.0"), "2.0.0", "text"),
            ],
        ),
        (
            "Bumps [a](https://x) from 1.0.0 to 1.0.1.\n",
            vec![
                ("a", Some("1.0.0"), "1.0.1", "text"),
                ("a", Some("1.0.0"), "2.0.0", "text"),
            ],
        ),
        (
            "Bumps [a](https://x) from 0.9.0 to 2.0.0.\n",
            vec![
                ("a", Some("0.9.0"), "2.0.0", "text"),
                ("a", Some("1.0.0"), "2.0.0", "text"),
            ],
        ),
        // The body that says the title's move, or says it with no version
        // it goes from, is the title's.
        (
            "Bumps [a](https://x) from 1.0.0 to 2.0.0.\n",
            vec![("a", Some("1.0.0"), "2.0.0", "text")],
        ),
        ("Updates `a` to 2.0.0\n", vec![("a", None, "2.0.0", "text")]),
    ] {
        let bumps = read(&format!("{title}{body}"));
        assert_eq!(packages(&bumps), expected, "{body}");
        assert!(bumps.complete(), "{body}");
    }
    // A title with no version it goes from is said by a body that agrees on
    // where it goes.
    let message = "Update dependency a to v2.0.0\n\nBumps [a](https://x) from 1.0.0 to 2.0.0.\n";
    assert_eq!(
        packages(&read(message)),
        [("a", Some("1.0.0"), "2.0.0", "text")]
    );
    // The block's entry goes to the body's update first, and the title's
    // takes what is left.
    let message = "Bump a from 1.0.0 to 2.0.0\n\nBumps [a](https://x) from 1.0.0 to 1.0.1.\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 1.0.1\n...\n";
    assert_eq!(
        packages(&read(message)),
        [
            ("a", Some("1.0.0"), "1.0.1", "both"),
            ("a", Some("1.0.0"), "2.0.0", "text")
        ]
    );
    // Past the most updates, the title is counted.
    let mut many = String::new();
    for index in 0..MOST_UPDATES {
        writeln!(many, "Updates `p{index}` from 1 to 2").unwrap();
    }
    let bumps = read(&format!("{title}{many}"));
    assert_eq!(bumps.updates.len(), MOST_UPDATES);
    assert_eq!(bumps.left_out, 1);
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
    // A package whose sentence does not read is named all the same.
    let message = "Bump a and b\n\nUpdates `a` from 1 to 2\nUpdates `b` from 1 to 2\nUpdates `c` from x to y\n";
    assert!(Bumps::read(message).is_none());
}

/// `Bump actions/setup-node`, as Dependabot titles a group of one update,
/// is read where the text and the block name that package and no other.
#[test]
fn a_subject_of_one_package_is_read_where_the_text_and_the_block_name_it_alone() {
    let text = "Updates `a` from 1.0.0 to 1.1.0\n";
    let block = "\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 1.1.0\n";
    let bumps = read(&format!("build(deps): Bump a\n\n{text}{block}...\n"));
    assert_eq!(packages(&bumps), [("a", Some("1.0.0"), "1.1.0", "both")]);
    assert!(bumps.complete());
    let other = "- dependency-name: b\n  dependency-version: 2\n";
    for body in [
        text.to_owned(),
        block.to_owned(),
        format!("{text}Updates `b` from 1 to 2\n{block}"),
        format!("{text}Updates `b` from x to y\n{block}"),
        format!("{text}{block}{other}"),
        format!("Updates `a` from x to y\n{block}"),
    ] {
        let message = format!("Bump a\n\n{body}");
        assert_eq!(Bumps::read(&message), None, "{body:?}");
    }
}

/// The body's own count is held to as the title's is, so that a list cut
/// short is not taken for the whole of it.
#[test]
fn a_group_s_line_of_the_body_declares_its_updates() {
    let read = |subject: &str, line: &str| {
        let message = format!(
            "{subject}\n\n{line}\n\nUpdates `a` from 1 to 2\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 2\n...\n"
        );
        let bumps = Bumps::read(&message).unwrap();
        (bumps.declared, bumps.complete())
    };
    let one = "Bumps the x group with 1 update: [a](https://a.example).";
    let two = "Bumps the x group in /web with 2 updates: [a](https://a.example) and b.";
    assert_eq!(read("Bump a", one), (Some(1), true));
    assert_eq!(read("Bump a", two), (Some(2), false));
    assert_eq!(
        read("Bump a from 1 to 2 in the x group", two),
        (Some(2), false)
    );
    assert_eq!(read("Bump the x group", two), (Some(2), false));
    assert_eq!(
        read("Bump the x group with 3 updates", two),
        (Some(3), false)
    );
    assert_eq!(
        read("Bump the x group with 1 update", two),
        (Some(2), false)
    );
    assert_eq!(read("Bump a", &format!("{two}\n{one}")), (Some(2), false));
    // Whatever the group is called, a count the title of a message would
    // refuse it for is one all the same.
    let big = "Bumps the big x group with 2 updates";
    assert_eq!(read("Bump a", big), (Some(2), false));
    for none in [
        "The x group with 2 updates",
        "Bumps the x with 2 updates",
        "Bumps the x group",
    ] {
        assert_eq!(read("Bump a", none), (None, true), "{none}");
    }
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
        "Bump the x group\n\nUpdates `` from 1 to 2\nUpdates `a b` from 1 to 2\n",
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
    let bumps = read(&message);
    assert_eq!(packages(&bumps), [("a", None, "-", "metadata")]);
    assert_eq!(bumps.updates[0].step_type, None);
    assert!(bumps.complete());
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
    let version = "2".repeat(MOST_FIELD_BYTES);
    let message = format!(
        "Bump the x group with 1 update\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: {version}\n"
    );
    assert_eq!(
        packages(&read(&message)),
        [("a", None, version.as_str(), "metadata")]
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
    let bumps = read(message);
    assert_eq!(packages(&bumps), [("a", Some("1"), "2", "both")]);
    assert_eq!(bumps.left_out, 1);
    assert!(!bumps.complete());
}

/// Every way an entry of the block can name no package it keeps is counted,
/// so that a caller judging every package refuses the message rather than
/// judge it by the rest.
#[test]
fn an_entry_that_names_no_package_is_left_out_and_counted() {
    let long = "n".repeat(MOST_FIELD_BYTES + 1);
    for entry in [
        "- dependency-version: 3\n".to_owned(),
        "- dependency-name:\n  dependency-version: 3\n".to_owned(),
        "- dependency-name: ''\n".to_owned(),
        "- dependency-name: b c\n".to_owned(),
        "- dependency-name: b,c\n".to_owned(),
        "- dependency-name: \" \"\n".to_owned(),
        format!("- dependency-name: {long}\n  dependency-version: 3\n"),
        "- odd line\n".to_owned(),
    ] {
        let message = grouped(
            2,
            "Updates `a` from 1 to 2\n",
            &format!("- dependency-name: a\n  dependency-version: 2\n{entry}"),
        );
        let bumps = read(&message);
        assert_eq!(packages(&bumps), [("a", Some("1"), "2", "both")], "{entry}");
        assert_eq!(bumps.left_out, 1, "{entry}");
        assert!(!bumps.complete(), "{entry}");
    }
}

/// An entry whose version the block does not say, or says as no version,
/// is kept with its kind of update, so that a rule on the kind still sees
/// it and one on the size sees it has none.
#[test]
fn an_entry_with_no_version_is_kept_with_none() {
    for version in [
        "",
        "  dependency-version: next\n",
        "  dependency-version:\n",
    ] {
        let message = grouped(
            2,
            "Updates `a` from 1 to 2\n",
            &format!(
                "- dependency-name: a\n  dependency-version: 2\n- dependency-name: b\n{version}  update-type: version-update:semver-major\n"
            ),
        );
        let bumps = read(&message);
        assert_eq!(
            packages(&bumps),
            [("a", Some("1"), "2", "both"), ("b", None, "-", "metadata")],
            "{version:?}"
        );
        assert_eq!(
            bumps.updates[1].step_type.as_deref(),
            Some("version-update:semver-major")
        );
        assert!(bumps.complete());
    }
}

#[test]
fn every_block_of_a_message_is_read() {
    let block = |name: &str| {
        format!(
            "---\nupdated-dependencies:\n- dependency-name: {name}\n  dependency-version: 2\n...\n"
        )
    };
    let message = format!(
        "Bump the x group with 2 updates\n\n{}\n{}",
        block("a"),
        block("b")
    );
    let bumps = read(&message);
    assert_eq!(
        packages(&bumps),
        [("a", None, "2", "metadata"), ("b", None, "2", "metadata")]
    );
    assert!(bumps.complete());
    // A field before the first entry of a later block is no earlier entry's.
    let message = format!(
        "Bump the x group with 1 update\n\n{}---\nupdated-dependencies:\n  dependency-version: 9\n",
        block("a")
    );
    assert_eq!(packages(&read(&message)), [("a", None, "2", "metadata")]);
}

#[test]
fn a_group_that_declares_more_than_it_keeps_is_not_complete() {
    let bumps = read("Bump the x group with 3 updates\n\nUpdates `a` from 1 to 2\n");
    assert_eq!(bumps.left_out, 0);
    assert!(!bumps.complete());
    for count in [0, 1] {
        let message = format!("Bump the x group with {count} updates\n\nUpdates `a` from 1 to 2\n");
        assert!(read(&message).complete(), "{count}");
    }
    // A title that declares no count, and a list's, are complete as read.
    assert!(read("Bump the x group\n\nUpdates `a` from 1 to 2\n").complete());
    assert!(read("Bump a and b\n\nUpdates `a` from 1 to 2\nUpdates `b` from 3 to 4\n").complete());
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
    // A sentence past the bound that repeats one kept is no package more.
    assert_eq!(bumps.left_out, 5);
    let again = read(&format!(
        "Bump the x group with 256 updates\n\n{many}Updates `p0` from 1 to 2\n"
    ));
    assert_eq!(again.left_out, 5);
    assert!(!bumps.complete());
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
    let bumps = read(&message);
    assert_eq!(bumps.updates.len(), MOST_UPDATES);
    // The block keeps its first 256 entries and leaves 5 out, and `a`'s
    // line leaves room for 255 of those it keeps.
    assert_eq!(bumps.left_out, 6);
    assert_eq!(bumps.updates[MOST_UPDATES - 1].bump.package, "q254");
    assert!(!bumps.complete());
    // An entry past the bound is read to its end, not as the text.
    let message = format!(
        "Bump the x group with 1 update\n\n---\nupdated-dependencies:\n{block}- dependency-name: z\n  Updates `z` from 1 to 2\n"
    );
    let bumps = read(&message);
    assert_eq!(bumps.left_out, 6);
    assert!(
        bumps
            .updates
            .iter()
            .all(|update| update.bump.package != "z")
    );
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
    let message = format!(
        "Bump the x group with 1 update\n\nUpdates `a` from 1 to 2\nUpdates `{name}` from 1 to 2\n"
    );
    assert_eq!(read(&message).left_out, 1);
    // A name of the most bytes is read.
    let name = "n".repeat(MOST_FIELD_BYTES);
    let message = format!("Bump the x group with 1 update\n\nUpdates `{name}` from 1 to 2\n");
    assert_eq!(
        packages(&read(&message)),
        [(name.as_str(), Some("1"), "2", "text")]
    );
    // Versions past the bytes are none, and the package is kept with none.
    let versions = "1".repeat(MOST_FIELD_BYTES * 2 + 1);
    let message = format!("Bump the x group with 1 update\n\nUpdates `a` from {versions} to 2\n");
    assert_eq!(packages(&read(&message)), [("a", None, "-", "text")]);
    // Versions that fill what follows the name to its most bytes are read.
    let to = "2".repeat(MOST_FIELD_BYTES * 2 - " from 1 to ".len());
    let message = format!("Bump the x group with 1 update\n\nUpdates `a` from 1 to {to}\n");
    assert_eq!(
        packages(&read(&message)),
        [("a", Some("1"), to.as_str(), "text")]
    );
}

#[test]
fn a_count_is_a_number_held_to_a_u32() {
    for (count, declared) in [
        ("4294967295", Some(u32::MAX)),
        ("4294967296", Some(u32::MAX)),
        ("99999999999999999999999", Some(u32::MAX)),
        ("+3", Some(3)),
        ("0", Some(0)),
        ("+", None),
        ("++3", None),
        ("-3", None),
        ("3x", None),
        ("x", None),
    ] {
        let message = format!("Bump the x group with {count} updates\n\nUpdates `a` from 1 to 2\n");
        assert_eq!(read(&message).declared, declared, "{count}");
    }
}

#[test]
fn an_update_type_names_its_step() {
    let message = |kind: &str| {
        grouped(
            1,
            "",
            &format!("- dependency-name: a\n  dependency-version: 2\n{kind}"),
        )
    };
    for (kind, step) in [
        (
            "  update-type: version-update:semver-major\n",
            Some(Step::Major),
        ),
        (
            "  update-type: version-update:semver-minor\n",
            Some(Step::Minor),
        ),
        (
            "  update-type: 'version-update:semver-patch'\n",
            Some(Step::Patch),
        ),
        ("  update-type: version-update:semver-Patch\n", None),
        (
            "  update-type: version-update:semver-patch \n",
            Some(Step::Patch),
        ),
        ("  update-type: version-update:semver-build\n", None),
        ("  update-type: semver-major\n", None),
        ("", None),
    ] {
        assert_eq!(
            read(&message(kind)).updates[0].semver_step(),
            step,
            "{kind:?}"
        );
    }
}

/// A line in a sentence's form that does not read is not passed over: its
/// package is kept with no version where its name is one, and counted
/// where it is not, so that a caller judging every package sees it.
#[test]
fn a_sentence_that_does_not_read_keeps_its_package_or_is_counted() {
    let kept = |line: &str| {
        let bumps = read(&format!(
            "Bump the x group with 2 updates\n\nUpdates `a` from 1 to 2\n{line}\n"
        ));
        assert_eq!(bumps.left_out, 0, "{line}");
        assert!(bumps.complete(), "{line}");
        bumps
    };
    let b = [("a", Some("1"), "2", "text"), ("b", None, "-", "text")];
    for line in [
        "Updates `b` from x to 2",
        "Updates `b` from 1 to y",
        "Updates `b` from 1",
        "Updates `b` 1 to 2",
        "Updates `b` from 1 2 to 3",
        "Bumps [b](https://x) from 1 to next.",
        "Bumps `b` to v.",
        "Bumps b from x to y.",
    ] {
        assert_eq!(packages(&kept(line)), b, "{line}");
    }
    let long = "1".repeat(MOST_FIELD_BYTES * 2 + 1);
    let bumps = kept(&format!("Updates `b` from {long} to 2"));
    assert_eq!(packages(&bumps), b);
    // A name that is no package's is counted, each line of it.
    let name = "n".repeat(MOST_FIELD_BYTES + 1);
    for line in [
        "Updates `` from 1 to 2".to_owned(),
        "Updates `b c` from 1 to 2".to_owned(),
        "Updates `b,c` from 1 to 2".to_owned(),
        "Bumps [b c](https://x) from 1 to 2.".to_owned(),
        "Bumps  from 1 to 2.".to_owned(),
        format!("Updates `{name}` from 1 to 2"),
    ] {
        let bumps = read(&format!(
            "Bump the x group with 1 update\n\nUpdates `a` from 1 to 2\n{line}\n"
        ));
        assert_eq!(packages(&bumps), [("a", Some("1"), "2", "text")], "{line}");
        assert_eq!(bumps.left_out, 1, "{line}");
        assert!(!bumps.complete(), "{line}");
    }
    let twice = "Bump the x group\n\nUpdates `a` from 1 to 2\nUpdates `b c` from 1 to 2\nUpdates `b c` from 1 to 2\n";
    assert_eq!(read(twice).left_out, 2);
    // A line in neither form counts the package it names, and says nothing
    // where it names none.
    for (line, left_out) in [
        ("Updates `b from 1 to 2", 1),
        ("Bumps b from 1 to 2", 1),
        ("Bumps [b from 1 to 2.", 1),
        (
            "Updates the requirements on [b](https://x) to permit the latest version.",
            1,
        ),
        ("Bumps the b group with 1 update.", 0),
        ("Bumps along", 0),
        ("Updates to [b](https://x)", 0),
    ] {
        let bumps = read(&format!(
            "Bump the x group with 1 update\n\nUpdates `a` from 1 to 2\n{line}\n"
        ));
        assert_eq!(bumps.updates.len(), 1, "{line}");
        assert_eq!(bumps.left_out, left_out, "{line}");
    }
}

/// A package a sentence that does not read names is kept beside what else
/// names it, a sentence that reads, the block, or the title, as it may be
/// the same package in another directory.
#[test]
fn a_sentence_that_does_not_read_is_kept_beside_what_says_its_package() {
    let message = "Bump the x group with 1 update\n\nUpdates `a` from 1.0.0 to 1.0.1\nUpdates `a` from main to next\n";
    let bumps = read(message);
    assert_eq!(
        packages(&bumps),
        [
            ("a", Some("1.0.0"), "1.0.1", "text"),
            ("a", None, "-", "text")
        ]
    );
    assert!(bumps.complete());
    let message = grouped(
        1,
        "Updates `a` from x to y\n",
        "- dependency-name: a\n  dependency-version: 2\n",
    );
    assert_eq!(
        packages(&read(&message)),
        [("a", None, "2", "metadata"), ("a", None, "-", "text")]
    );
    let message = "Bump a from 1 to 2\n\nBumps [a](https://x) from 1 to next.\n";
    assert_eq!(
        packages(&read(message)),
        [("a", Some("1"), "2", "text"), ("a", None, "-", "text")]
    );
    // Repeated, it is kept once.
    let message = "Bump the x group\n\nUpdates `b` 1 to 2\nUpdates `b` 1 to 2\n";
    assert_eq!(packages(&read(message)), [("b", None, "-", "text")]);
}

#[test]
fn sentences_that_do_not_read_are_held_to_the_most_updates() {
    let mut lines = String::new();
    for index in 0..MOST_UPDATES + 3 {
        writeln!(lines, "Updates `u{index}` from x to y").unwrap();
    }
    let bumps = read(&format!("Bump the x group\n\n{lines}"));
    assert_eq!(bumps.updates.len(), MOST_UPDATES);
    assert_eq!(bumps.left_out, 3);
    // Those kept give way to the room the text's own leave.
    let bumps = read(&format!(
        "Bump the x group\n\nUpdates `t` from 1 to 2\n{lines}"
    ));
    assert_eq!(bumps.updates.len(), MOST_UPDATES);
    assert_eq!(bumps.left_out, 4);
    assert_eq!(bumps.updates[MOST_UPDATES - 1].bump.package, "u254");
}

/// A block that no `...` closes ends at the first line that is none of
/// its, which is read as the text, so that a sentence after it is not lost.
#[test]
fn the_line_that_ends_a_block_is_read_as_text() {
    let message = "Bump the x group with 2 updates\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 2\nBumps [b](https://x) from 1.0.0 to 2.0.0.\n";
    let bumps = read(message);
    assert_eq!(
        packages(&bumps),
        [
            ("b", Some("1.0.0"), "2.0.0", "text"),
            ("a", None, "2", "metadata")
        ]
    );
    assert!(bumps.complete());
    // A block that runs into another is two blocks.
    let message = "Bump the x group with 2 updates\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 2\n---\nupdated-dependencies:\n- dependency-name: b\n  dependency-version: 3\n";
    assert_eq!(
        packages(&read(message)),
        [("a", None, "2", "metadata"), ("b", None, "3", "metadata")]
    );
    // Its `...` is its own, and not read again.
    let message = "Bump the x group with 1 update\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 2\n...  \nUpdates `b` from 1 to 2\n";
    assert_eq!(read(message).updates.len(), 2);
}

/// YAML writes a list indented as well as at the line's start, and the
/// block is read either way.
#[test]
fn an_indented_list_is_read_as_entries() {
    let message = "Bump the x group with 2 updates\n\n---\nupdated-dependencies:\n  - dependency-name: a\n    dependency-version: 2.0.0\n    update-type: version-update:semver-major\n  - dependency-name: b\n    dependency-version: 3\n...\n";
    let bumps = read(message);
    assert_eq!(
        packages(&bumps),
        [
            ("a", None, "2.0.0", "metadata"),
            ("b", None, "3", "metadata")
        ]
    );
    assert_eq!(bumps.updates[0].semver_step(), Some(Step::Major));
    assert!(bumps.complete());
}

/// A second name in one entry, or a name before every entry, is a package
/// no entry holds, and is counted.
#[test]
fn a_name_no_entry_holds_is_counted() {
    let long = "n".repeat(MOST_FIELD_BYTES + 1);
    for (entries, kept) in [
        (
            "- dependency-name: a\n  dependency-name: b\n  dependency-version: 2\n".to_owned(),
            vec![("a", None, "2", "metadata")],
        ),
        (
            format!("- dependency-name: a\n  dependency-name: {long}\n  dependency-version: 2\n"),
            vec![("a", None, "2", "metadata")],
        ),
        (
            "  dependency-name: b\n- dependency-name: a\n  dependency-version: 2\n".to_owned(),
            vec![("a", None, "2", "metadata")],
        ),
    ] {
        let bumps = read(&grouped(1, "", &entries));
        assert_eq!(packages(&bumps), kept, "{entries}");
        assert_eq!(bumps.left_out, 1, "{entries}");
        assert!(!bumps.complete(), "{entries}");
    }
    // A first name past the bytes leaves its entry out, once.
    let bumps = read(&grouped(
        1,
        "Updates `a` from 1 to 2\n",
        &format!("- dependency-name: {long}\n  dependency-version: 2\n"),
    ));
    assert_eq!(bumps.left_out, 1);
    // A field before every entry that is no name says nothing.
    let bumps = read(&grouped(
        1,
        "",
        "  dependency-version: 9\n- dependency-name: a\n  dependency-version: 2\n",
    ));
    assert_eq!(bumps.left_out, 0);
}

/// Dependabot counts a group's updates by the packages' names, so a
/// package in two directories is one of them, and two updates of one
/// package do not make up for another that is missing.
#[test]
fn a_group_s_count_is_held_to_the_packages_kept() {
    let block = "- dependency-name: a\n  dependency-version: 2\n- dependency-name: a\n  dependency-version: 2\n";
    let bumps = read(&grouped(2, "", block));
    assert_eq!(bumps.updates.len(), 2);
    assert!(!bumps.complete());
    let bumps = read(&grouped(1, "", block));
    assert!(bumps.complete());
    let message = "Bump the x group across 2 directories with 2 updates\n\nUpdates `a` from 1 to 2\nUpdates `a` from 3 to 4\nUpdates `b` from 1 to 2\n";
    assert!(read(message).complete());
}

/// A block that a line ends early, a blank, a comment, a tab or a lone
/// `-`, leaves the names after it outside every block, and each is counted
/// rather than lost.
#[test]
fn a_name_after_a_block_ends_early_is_counted() {
    let head = "Bump a from 1.0.0 to 1.0.1\n\nBumps [a](https://x) from 1.0.0 to 1.0.1.\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 1.0.1\n";
    for tail in [
        "\n- dependency-name: b\n  update-type: version-update:semver-major\n...\n",
        "-\n  dependency-name: b\n...\n",
        "# a comment\n- dependency-name: b\n...\n",
        "\t- dependency-name: b\n...\n",
        "  -\tdependency-name: b\n",
        "\n\"dependency-name\" : b\n",
        "\nDependency-Name: b\n",
    ] {
        let bumps = read(&format!("{head}{tail}"));
        assert_eq!(
            packages(&bumps),
            [("a", Some("1.0.0"), "1.0.1", "both")],
            "{tail:?}"
        );
        assert_eq!(bumps.left_out, 1, "{tail:?}");
        assert!(!bumps.complete(), "{tail:?}");
    }
    // A line that only speaks of a name is none.
    for tail in ["\nThe dependency-name field.\n", "\ndependency-names: b\n"] {
        assert!(read(&format!("{head}{tail}")).complete(), "{tail:?}");
    }
}

/// A `---` with white space after it opens a block all the same.
#[test]
fn a_block_s_opener_is_read_with_white_space_after_it() {
    let message = "Bump a from 1.0.0 to 1.0.1\n\nBumps [a](https://x) from 1.0.0 to 1.0.1.\n\n---  \nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 1.0.1\n- dependency-name: b\n  dependency-version: 2.0.0\n...\n";
    assert_eq!(
        packages(&read(message)),
        [
            ("a", Some("1.0.0"), "1.0.1", "both"),
            ("b", None, "2.0.0", "metadata")
        ]
    );
}

/// Two spellings of one name count once against a group's count, as a
/// registry that folds case, and `PyPI` that folds `-`, `_` and `.`, read
/// them as one package.
#[test]
fn spellings_of_one_name_count_once() {
    for (text, block) in [
        ("Serde", "serde"),
        ("Foo_Bar", "foo-bar"),
        ("foo..bar", "FOO-bar"),
    ] {
        let message = grouped(
            2,
            &format!("Updates `{text}` from 1 to 2\n"),
            &format!("- dependency-name: {block}\n  dependency-version: 3\n"),
        );
        let bumps = read(&message);
        assert_eq!(bumps.updates.len(), 2, "{text}");
        assert!(!bumps.complete(), "{text}");
    }
    let message = grouped(
        2,
        "Updates `a` from 1 to 2\n",
        "- dependency-name: b\n  dependency-version: 3\n",
    );
    assert!(read(&message).complete());
    assert_eq!(folded("A-._B"), "a-b");
    assert_eq!(folded("ÀB"), "àb");
}

/// A name's key is read as YAML may write it, inside a block as outside.
#[test]
fn a_name_s_key_is_read_quoted_spaced_or_in_another_case() {
    for key in [
        "dependency-name",
        "\"dependency-name\"",
        "'dependency-name' ",
        "Dependency-Name",
    ] {
        let message = grouped(1, "", &format!("- {key}: a\n  dependency-version: 2\n"));
        assert_eq!(
            packages(&read(&message)),
            [("a", None, "2", "metadata")],
            "{key}"
        );
    }
}

#[test]
fn what_says_a_package_moves_is_read_back_by_its_name() {
    for evidence in Evidence::ALL {
        assert_eq!(Evidence::named(evidence.name()), Some(evidence));
    }
    assert_eq!(Evidence::named("Text"), None);
    assert_eq!(Evidence::nearest("metadata_"), Some(Evidence::Metadata));
}
