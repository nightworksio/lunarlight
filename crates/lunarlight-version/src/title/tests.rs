use super::*;

fn bump(package: &str, from: Option<&str>, to: &str) -> Bump {
    Bump {
        package: package.to_owned(),
        from: from.map(str::to_owned),
        to: Some(to.to_owned()),
    }
}

#[test]
fn dependabot_s_titles_are_read() {
    for (title, read) in [
        (
            "Bump serde from 1.0.1 to 1.0.2",
            Some(bump("serde", Some("1.0.1"), "1.0.2")),
        ),
        (
            "build(deps): Bump crate-ci/typos from 1.52.1 to 1.52.2 in the actions group",
            Some(bump("crate-ci/typos", Some("1.52.1"), "1.52.2")),
        ),
        (
            "chore(deps-dev): bump @types/node from 20.11.5 to 20.11.6 in /web",
            Some(bump("@types/node", Some("20.11.5"), "20.11.6")),
        ),
        (
            "[Security] Bump lodash from 4.17.15 to 4.17.19",
            Some(bump("lodash", Some("4.17.15"), "4.17.19")),
        ),
        (
            "Bump python from 3.11-slim to 3.12-slim in /docker",
            Some(bump("python", Some("3.11-slim"), "3.12-slim")),
        ),
        (
            "Bump actions/checkout from 4 to 5",
            Some(bump("actions/checkout", Some("4"), "5")),
        ),
        (
            "Update rubocop requirement from ~> 0.80 to ~> 0.81 in /web",
            Some(bump("rubocop", Some("~> 0.80"), "~> 0.81")),
        ),
        (
            "Update pytest requirement from <7,>=6 to >=6,<9",
            Some(bump("pytest", Some("<7,>=6"), ">=6,<9")),
        ),
    ] {
        assert_eq!(Bump::read(title), read, "{title}");
    }
}

#[test]
fn renovate_s_titles_are_read_without_its_topic_words() {
    for (title, read) in [
        (
            "chore(deps): update dependency left-pad to v2.0.1",
            Some(bump("left-pad", None, "2.0.1")),
        ),
        (
            "Update Rust crate jiff to 0.3",
            Some(bump("jiff", None, "0.3")),
        ),
        (
            "Update actions/checkout action to v5 (major)",
            Some(bump("actions/checkout", None, "5")),
        ),
        (
            "fix(deps): update module github.com/x/y to v1.2.3",
            Some(bump("github.com/x/y", None, "1.2.3")),
        ),
        (
            "Update node Docker tag to v20",
            Some(bump("node", None, "20")),
        ),
        (
            "Update gcr.io/distroless/static Docker digest to 7e5c6a2",
            Some(bump("gcr.io/distroless/static", None, "7e5c6a2")),
        ),
        (
            "Update actions/setup-go digest to 0c52d54",
            Some(bump("actions/setup-go", None, "0c52d54")),
        ),
        (
            "Update helm release cert-manager to v1.14.0",
            Some(bump("cert-manager", None, "1.14.0")),
        ),
        (
            "Update terraform aws to v5.31.0",
            Some(bump("aws", None, "5.31.0")),
        ),
        (
            "Update circleci/node orb to v5.2.0",
            Some(bump("circleci/node", None, "5.2.0")),
        ),
        (
            "Update dependency express to v4.19.2 [SECURITY]",
            Some(bump("express", None, "4.19.2")),
        ),
        (
            "Update dependency eslint to v9 - autoclosed",
            Some(bump("eslint", None, "9")),
        ),
        (
            "Pin dependency prettier to 3.2.5",
            Some(bump("prettier", None, "3.2.5")),
        ),
        (
            "Update dependency typescript from 5.3.3 to 5.4.2",
            Some(bump("typescript", Some("5.3.3"), "5.4.2")),
        ),
        (
            "Update dependency react to ^18.3.0",
            Some(bump("react", None, "^18.3.0")),
        ),
    ] {
        assert_eq!(Bump::read(title), read, "{title}");
    }
}

#[test]
fn the_other_bots_titles_are_read() {
    for (title, read) in [
        (
            "[Snyk] Upgrade axios from 0.21.1 to 0.21.4",
            Some(bump("axios", Some("0.21.1"), "0.21.4")),
        ),
        (
            "[Snyk] Security upgrade django from 3.2 to 3.2.19",
            Some(bump("django", Some("3.2"), "3.2.19")),
        ),
        (
            "chore(deps): [Snyk] Upgrade axios from 0.21.1 to 0.21.4",
            Some(bump("axios", Some("0.21.1"), "0.21.4")),
        ),
        (
            "Update django from 1.11.2 to 1.11.3",
            Some(bump("django", Some("1.11.2"), "1.11.3")),
        ),
        (
            "Pin pytest to latest version 7.0.0",
            Some(bump("pytest", None, "7.0.0")),
        ),
        ("Update sbt to 1.9.7", Some(bump("sbt", None, "1.9.7"))),
        (
            "Update scalafmt-core from 3.7.14 to 3.7.15",
            Some(bump("scalafmt-core", Some("3.7.14"), "3.7.15")),
        ),
        (
            "Update rubocop to version 1.50.0",
            Some(bump("rubocop", None, "1.50.0")),
        ),
        (
            ":arrow_up: Bump serde from 1 to 2",
            Some(bump("serde", Some("1"), "2")),
        ),
        (
            "\u{2b06}\u{fe0f} Bump serde from 1 to 2",
            Some(bump("serde", Some("1"), "2")),
        ),
    ] {
        assert_eq!(Bump::read(title), read, "{title}");
    }
}

#[test]
fn a_keyword_is_read_in_either_case_and_white_space_as_one_space() {
    assert_eq!(
        Bump::read("  BUMP Serde  FROM v1.0.1\tTO V1.0.2 "),
        Some(bump("Serde", Some("1.0.1"), "1.0.2"))
    );
    assert_eq!(
        Bump::read("UPDATE RUST CRATE Jiff TO 0.3"),
        Some(bump("Jiff", None, "0.3"))
    );
}

#[test]
fn a_title_that_is_no_bot_s_is_none() {
    for title in [
        "",
        "Add a queue",
        "Fix a typo",
        "Bump the actions group with 2 updates",
        "Bump the npm_and_yarn group across 1 directory with 5 updates",
        "Bump serde and serde_json",
        "Bump serde from 1.0.1",
        "Bump serde to 1.0.2",
        "Pin serde from 1 to 2",
        "Update all non-major dependencies",
        "Update babel monorepo to v7.24.0",
        "Update cats-core, cats-free to 2.7.0",
        "Update README to v2 format",
        "Update docs to latest",
        "Update eslint to the latest version",
        "Lock file maintenance",
        "Revert \"Bump serde from 1.0.1 to 1.0.2\"",
        "Bump serde from 1.0.1 to 1.0.2 and more",
        "Bump  from 1 to 2",
        "Bump serde from latest to 2",
        "[WIP Bump serde from 1 to 2",
        "chore(deps: bump serde from 1 to 2",
        "(deps): bump serde from 1 to 2",
    ] {
        assert_eq!(Bump::read(title), None, "{title}");
    }
}

#[test]
fn a_leading_v_is_dropped_only_before_a_digit() {
    assert_eq!(version("v2.0", false).as_deref(), Some("2.0"));
    assert_eq!(version("V2", false).as_deref(), Some("2"));
    assert_eq!(version("2.0", false).as_deref(), Some("2.0"));
    assert_eq!(version("vnext1", false).as_deref(), Some("vnext1"));
    assert_eq!(version("v", false), None);
    assert_eq!(version("1 2", false), None);
    assert_eq!(version("~> 1", true).as_deref(), Some("~> 1"));
}

#[test]
fn a_title_is_read_only_up_to_its_most_bytes() {
    let padded = |length: usize| {
        let title = "Bump serde from 1 to 2 in ";
        format!("{title}{}", "x".repeat(length - title.len()))
    };
    assert_eq!(
        Bump::read(&padded(MOST_TITLE_BYTES)),
        Some(bump("serde", Some("1"), "2"))
    );
    assert_eq!(Bump::read(&padded(MOST_TITLE_BYTES + 1)), None);
}

#[test]
fn a_bump_s_step_is_read_in_the_scheme_asked() {
    let step = |title: &str, scheme| Bump::read(title)?.step(scheme, &Limits::default());
    assert_eq!(
        step("Bump serde from v1.0.1 to 1.1.0", Scheme::SemVer),
        Some(Step::Minor)
    );
    assert_eq!(
        step("Bump django from 3.2 to 3.2.19", Scheme::Pep440),
        Some(Step::Patch)
    );
    assert_eq!(
        step("Bump node from 18 to 20", Scheme::Tag),
        Some(Step::Major)
    );
    assert_eq!(step("Update dependency x to v2", Scheme::SemVer), None);
    assert_eq!(
        step("Update x requirement from ~> 1 to ~> 2", Scheme::SemVer),
        None
    );
    assert_eq!(step("Bump x from 1.0.0 to 1.0.0-x!", Scheme::SemVer), None);
}
