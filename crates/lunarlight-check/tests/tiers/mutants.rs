//! `lunarlight-check mutants`.

use lunarlight_check::{KIT, Manifest};

use crate::project::Project;

/// The fixture with a cargo whose mutants is the version the kit pins, and
/// which keeps the diff it is handed and then runs `then`.
fn mutated(name: &str, then: &str) -> Project {
    let project = Project::new(name);
    let kit = Manifest::parse(KIT).unwrap();
    let version = kit.pin("cargo-mutants").unwrap().version();
    project.tool("cargo-mutants", "exit 0");
    project.tool(
        "cargo",
        &format!(
            r#"[ "$1" = mutants ] || exit 9
if [ "$2" = --version ]; then echo "cargo-mutants {version}"; exit 0; fi
for last; do :; done
if [ -f "$last" ]; then cp "$last" .tmp/change.diff; fi
{then}"#
        ),
    );
    project
}

#[test]
fn the_mutants_of_the_change_since_the_base_are_taken() {
    let project = mutated("mutants-change", "exit 0");
    let base = project.git(&["rev-parse", "HEAD"]);
    project.write(
        "src/lib.rs",
        &project.read("src/lib.rs").replace("a + b", "b + a"),
    );
    project.commit("the change");
    let answer = project.run(&["mutants", "--base", &base], &[]);
    assert_eq!(
        (answer.code, answer.err.as_str()),
        (0, ""),
        "{}",
        answer.out
    );
    assert!(
        answer.out.contains("the tests catch every mutant taken"),
        "{}",
        answer.out
    );
    let ran = project.ran("cargo");
    assert!(
        ran[1].starts_with("mutants --workspace --no-shuffle --in-place --in-diff "),
        "{ran:?}"
    );
    let change = project.read(".tmp/change.diff");
    assert!(change.contains("+++ b/src/lib.rs"), "{change}");
    assert!(change.contains("+    b + a"), "{change}");
}

#[test]
fn every_mutant_is_taken_where_no_base_is_named() {
    let project = mutated("mutants-every", "exit 0");
    let answer = project.run(
        &["mutants", "--", "cargo", "mutants", "--package", "add"],
        &[],
    );
    assert_eq!(answer.code, 0, "{}", answer.out);
    assert_eq!(
        project.ran("cargo"),
        ["mutants --version", "mutants --package add"]
    );
}

#[test]
fn a_mutant_the_tests_miss_fails_the_run_and_is_named() {
    let project = mutated(
        "mutants-missed",
        r#"mkdir -p mutants.out
echo "src/lib.rs:5:7: replace + with - in add" > mutants.out/missed.txt
: > mutants.out/timeout.txt
echo "1 mutant missed"
exit 2"#,
    );
    let answer = project.run(&["mutants"], &[("GITHUB_ACTIONS", "true")]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("a mutant the tests do not catch survives"),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("src/lib.rs:5:7: replace + with - in add"),
        "{}",
        answer.out
    );
    assert!(answer.out.contains("1 mutant missed"), "{}", answer.out);
    assert!(!answer.out.contains("timeout"), "{}", answer.out);
}

#[test]
fn a_base_that_is_no_commit_fails_the_run() {
    let project = mutated("mutants-no-base", "exit 0");
    let answer = project.run(&["mutants", "--base", "nowhere"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert_eq!(project.ran("cargo"), ["mutants --version"]);
}

#[test]
fn a_cargo_mutants_off_its_pin_is_not_run() {
    let project = mutated("mutants-unpinned", "exit 0");
    project.tool("cargo", r#"echo "cargo-mutants 0.0.1""#);
    let answer = project.run(&["mutants"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("the cargo-mutants on the PATH says it is another version"),
        "{}",
        answer.out
    );
    assert_eq!(project.ran("cargo"), ["mutants --version"]);
}

#[test]
fn a_cargo_mutants_on_no_directory_of_the_path_is_named() {
    let project = Project::new("mutants-missing");
    let answer = project.run_on(
        &project.root.join(".bin").display().to_string(),
        &["mutants"],
        &[],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("cargo-mutants is on no directory of the PATH"),
        "{}",
        answer.out
    );

    // cargo-mutants is on the PATH, and the cargo it is asked its version
    // through is not.
    let project = Project::new("mutants-no-cargo");
    project.tool("cargo-mutants", "exit 0");
    let answer = project.run_on(
        &project.root.join(".bin").display().to_string(),
        &["mutants"],
        &[],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("cargo is on no directory of the PATH"),
        "{}",
        answer.out
    );

    let project = mutated("mutants-no-bash", "exit 0");
    let answer = project.run_on(
        &project.root.join(".bin").display().to_string(),
        &["mutants"],
        &[],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("bash is on no directory of the PATH"),
        "{}",
        answer.out
    );
}
