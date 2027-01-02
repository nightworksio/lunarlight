//! `lunarlight-check coverage`.

use lunarlight_check::{KIT, Manifest};

use crate::project::Project;

/// The fixture with a cargo whose llvm-cov is the version the kit pins and
/// leaves the fixture's report `report` where it is told.
fn measured(name: &str, report: &str) -> Project {
    measuring(
        name,
        &format!("for last; do :; done\ncp lcov/{report}.info \"$last\""),
    )
}

/// The fixture with a cargo whose llvm-cov is the version the kit pins and
/// runs the suite as `suite`, a script, says.
fn measuring(name: &str, suite: &str) -> Project {
    let project = Project::new(name);
    let kit = Manifest::parse(KIT).unwrap();
    let version = kit.pin("cargo-llvm-cov").unwrap().version();
    project.tool("cargo-llvm-cov", "exit 0");
    project.tool(
        "cargo",
        &format!(
            r#"[ "$1" = llvm-cov ] || exit 9
if [ "$2" = --version ]; then echo "cargo-llvm-cov {version}"; exit 0; fi
{suite}"#
        ),
    );
    project
}

#[test]
fn a_suite_that_runs_every_line_meets_the_floor() {
    let project = measured("coverage-whole", "whole");
    let answer = project.run(&["coverage"], &[]);
    assert_eq!(answer.code, 0, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("the suite runs at least 100% of the lines"),
        "{}",
        answer.out
    );
    assert!(answer.out.contains("2 of 2 lines run"), "{}", answer.out);
    assert_eq!(
        project.ran("cargo")[1],
        "llvm-cov --workspace --all-features --locked --lcov --output-path lcov.info"
    );
}

#[test]
fn a_line_no_instance_runs_is_named_under_the_floor() {
    let project = measured("coverage-missed", "missed");
    let answer = project.run(&["coverage"], &[("GITHUB_ACTIONS", "true")]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("the suite runs less than 100% of the lines"),
        "{}",
        answer.out
    );
    assert!(answer.out.contains("1 of 2 lines run"), "{}", answer.out);
    assert!(answer.out.contains("src/lib.rs:5"), "{}", answer.out);
    assert!(!answer.out.contains("src/lib.rs:4"), "{}", answer.out);

    let answer = project.run(&["coverage", "--floor", "50"], &[]);
    assert_eq!(answer.code, 0, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("the suite runs at least 50% of the lines"),
        "{}",
        answer.out
    );
}

#[test]
fn the_project_s_commands_leave_the_report_where_it_is_named() {
    let project = Project::new("coverage-commands");
    let answer = project.run(
        &[
            "coverage",
            "--report",
            "cov.info",
            "--",
            "echo measured",
            "cp lcov/whole.info cov.info",
        ],
        &[],
    );
    assert_eq!(answer.code, 0, "{}", answer.out);
    assert!(
        answer.out.contains("`cp lcov/whole.info cov.info` passes"),
        "{}",
        answer.out
    );

    // The report the run before left is no report of this one.
    let answer = project.run(&["coverage", "--report", "cov.info", "--", "true"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("the suite left no report at cov.info"),
        "{}",
        answer.out
    );

    let answer = project.run(
        &["coverage", "--", "false", "cp lcov/whole.info lcov.info"],
        &[],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("the suite failed, so its coverage is not read"),
        "{}",
        answer.out
    );
}

#[test]
fn a_suite_that_fails_is_said_to_in_the_language_asked_for() {
    let project = measuring("coverage-suite-fails", "echo '1 of 2 tests failed'; exit 1");
    for (language, said) in [
        (
            "en",
            [
                "cargo llvm-cov fails",
                "a test fails, or the suite cannot be measured, so its coverage is unknown",
                "make the suite pass under cargo llvm-cov",
                "the suite failed, so its coverage is not read",
            ],
        ),
        (
            "nl",
            [
                "cargo llvm-cov mislukt",
                "een test mislukt, of de testsuite kan niet worden gemeten, dus de dekking is onbekend",
                "zorg dat de testsuite slaagt onder cargo llvm-cov",
                "de testsuite is mislukt, dus de dekking wordt niet gelezen",
            ],
        ),
    ] {
        let answer = project.run(&["coverage", "--language", language], &[]);
        assert_eq!(answer.code, 1, "{}", answer.out);
        for one in said.iter().chain(&["1 of 2 tests failed"]) {
            assert!(answer.out.contains(one), "{one}: {}", answer.out);
        }
    }
}

#[test]
fn a_cargo_llvm_cov_off_its_pin_is_not_run() {
    let project = measured("coverage-unpinned", "whole");
    project.tool(
        "cargo",
        r#"if [ "$2" = --version ]; then echo "cargo-llvm-cov 0.0.1"; else exit 9; fi"#,
    );
    let answer = project.run(&["coverage"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("the cargo-llvm-cov on the PATH says it is another version"),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("the suite failed, so its coverage is not read"),
        "{}",
        answer.out
    );
    assert_eq!(project.ran("cargo"), ["llvm-cov --version"]);
}

#[test]
fn an_unpinned_cargo_llvm_cov_with_no_cargo_to_run_it_is_named() {
    let project = Project::new("coverage-no-cargo");
    project.write("tools.json", r#"{"tools": {}}"#);
    project.tool("cargo-llvm-cov", "exit 0");
    let path = project.root.join(".bin").display().to_string();
    let answer = project.run_on(&path, &["coverage", "--manifest", "tools.json"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("cargo is on no directory of the PATH"),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("the suite failed, so its coverage is not read"),
        "{}",
        answer.out
    );
}

#[test]
fn a_report_with_no_python_to_read_it_fails_its_check() {
    let project = Project::new("coverage-no-python");
    project.link("sh");
    project.link("cp");
    let path = project.root.join(".bin").display().to_string();
    let answer = project.run_on(
        &path,
        &["coverage", "--", "cp lcov/whole.info lcov.info"],
        &[],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("python3 is on no directory of the PATH"),
        "{}",
        answer.out
    );
}

#[test]
fn a_kit_that_cannot_be_unpacked_ends_the_run_unread() {
    let project = measured("coverage-unpacked", "whole");
    let file = project.root.join("README.md").display().to_string();
    let answer = project.run(&["coverage"], &[("RUNNER_TEMP", &file)]);
    assert_eq!(answer.code, lunarlight_check::UNREAD, "{}", answer.out);
    assert!(
        answer
            .err
            .contains("the kit's scripts cannot be unpacked under"),
        "{}",
        answer.err
    );
}
