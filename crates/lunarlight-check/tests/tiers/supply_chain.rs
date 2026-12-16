//! `lunarlight-check supply-chain`.

use lunarlight_check::{KIT, Manifest};

use crate::project::Project;

/// The fixture with a lockfile git tracks, and a cargo whose deny and audit
/// are the versions the kit pins, the first of `bans` and `advisories`
/// ending the check of bans, licences and sources, and the second the
/// reading of the advisories.
fn supplied(name: &str, bans: u8, advisories: u8) -> Project {
    let project = Project::new(name);
    project.write("Cargo.lock", "version = 4\n");
    project.commit("the lockfile");
    let kit = Manifest::parse(KIT).unwrap();
    let deny = kit.pin("cargo-deny").unwrap().version();
    let audit = kit.pin("cargo-audit").unwrap().version();
    project.tool("cargo-deny", "exit 0");
    project.tool("cargo-audit", "exit 0");
    project.tool(
        "cargo",
        &format!(
            r#"case "$*" in
  "deny --version") echo "cargo-deny {deny}" ;;
  "audit --version") echo "cargo-audit-audit {audit}" ;;
  "deny --locked check bans licenses sources") echo "bans, licences and sources"; exit {bans} ;;
  "deny --locked --manifest-path ./Cargo.toml check advisories") exit {advisories} ;;
  "audit --deny warnings --file Cargo.lock") echo "no advisory" ;;
  *) echo "handed $*"; exit 9 ;;
esac"#
        ),
    );
    project
}

#[test]
fn a_project_whose_dependencies_are_all_allowed_and_sound_passes() {
    let project = supplied("supply-sound", 0, 0);
    let answer = project.run(&["supply-chain"], &[]);
    assert_eq!(
        (answer.code, answer.err.as_str()),
        (0, ""),
        "{}",
        answer.out
    );
    for found in [
        "cargo deny finds every dependency allowed by its ban, licence and source",
        "no lockfile git tracks names a dependency with an advisory, or one that is yanked",
    ] {
        assert!(answer.out.contains(found), "{found} in {}", answer.out);
    }
    let ran = project.ran("cargo");
    assert!(
        ran.contains(&"deny --locked --manifest-path ./Cargo.toml check advisories".to_owned()),
        "{ran:?}"
    );
    assert!(
        ran.contains(&"audit --deny warnings --file Cargo.lock".to_owned()),
        "{ran:?}"
    );
}

#[test]
fn a_ban_and_an_advisory_each_fail_the_run_and_both_are_read() {
    let project = supplied("supply-both", 1, 1);
    let answer = project.run(&["supply-chain"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    for found in [
        "cargo deny finds a dependency its configuration does not allow",
        "a lockfile names a dependency with an advisory, or one that is yanked",
        "advisories (shipped): Cargo.lock names a dependency with an advisory",
    ] {
        assert!(answer.out.contains(found), "{found} in {}", answer.out);
    }
}

#[test]
fn a_lockfile_no_reader_knows_fails_the_advisories() {
    let project = supplied("supply-unknown", 0, 0);
    project.write("bun.lockb", "");
    project.commit("a lockfile of another kind");
    let answer = project.run(&["supply-chain"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("no reader here knows bun.lockb"),
        "{}",
        answer.out
    );
}

#[test]
fn a_cargo_deny_off_its_pin_runs_neither_check() {
    let project = supplied("supply-unpinned", 0, 0);
    project.tool("cargo", r#"echo "cargo-deny 0.0.1""#);
    let answer = project.run(&["supply-chain"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert_eq!(
        answer
            .out
            .matches("the cargo-deny on the PATH says it is another version")
            .count(),
        2,
        "{}",
        answer.out
    );
    assert_eq!(project.ran("cargo"), ["deny --version", "deny --version"]);
}
