//! `lunarlight-check test`.

use crate::project::Project;

#[test]
fn the_kit_s_suite_runs_where_the_project_names_none() {
    let project = Project::new("test-default");
    project.tool("cargo", "exit 0");
    let answer = project.run(&["test"], &[]);
    assert_eq!(
        (answer.code, answer.err.as_str()),
        (0, ""),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("`cargo test --workspace --all-features --locked` passes"),
        "{}",
        answer.out
    );
    assert_eq!(
        project.ran("cargo"),
        ["test --workspace --all-features --locked"]
    );
}

#[test]
fn each_command_runs_whatever_the_one_before_found_and_a_failure_fails_the_run() {
    let project = Project::new("test-commands");
    project.tool(
        "cargo",
        r#"if [ "$1" = nextest ]; then echo "two tests failed"; exit 100; fi"#,
    );
    let answer = project.run(
        &["test", "--", "cargo nextest run", "cargo test --doc"],
        &[("GITHUB_ACTIONS", "true")],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("`cargo nextest run` fails"),
        "{}",
        answer.out
    );
    assert!(answer.out.contains("two tests failed"), "{}", answer.out);
    assert!(
        answer.out.contains("`cargo test --doc` passes"),
        "{}",
        answer.out
    );
    assert!(answer.out.contains("::error"), "{}", answer.out);
    assert_eq!(project.ran("cargo"), ["nextest run", "test --doc"]);
}

#[test]
fn the_suite_is_the_one_the_kit_s_rust_workflow_runs_by_default() {
    let workflow = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/workflows/kit-rust.yml"
    ))
    .unwrap();
    let input = workflow
        .split("\n      test:\n")
        .nth(1)
        .and_then(|rest| {
            rest.lines()
                .find_map(|line| line.trim().strip_prefix("default: "))
        })
        .unwrap();
    assert_eq!(input, lunarlight_check::SUITE);
}

#[test]
fn gitlab_s_code_quality_report_is_written_where_it_is_named() {
    let project = Project::new("test-code-quality");
    let answer = project.run(
        &[
            "test",
            "--code-quality",
            "gl-code-quality.json",
            "--",
            "false",
        ],
        &[],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    let report: serde_json::Value =
        serde_json::from_str(&project.read("gl-code-quality.json")).unwrap();
    let issues = report.as_array().unwrap();
    assert_eq!(issues.len(), 1, "{report}");
    assert!(
        issues[0]["description"]
            .as_str()
            .unwrap()
            .contains("`false` fails"),
        "{report}"
    );

    let answer = project.run(
        &[
            "test",
            "--code-quality",
            "nowhere/gl-code-quality.json",
            "--",
            "true",
        ],
        &[],
    );
    assert_eq!(answer.code, lunarlight_check::UNREAD);
    assert!(
        answer
            .err
            .contains("gl-code-quality.json cannot be written"),
        "{}",
        answer.err
    );
}
