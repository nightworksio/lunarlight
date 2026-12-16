//! `lunarlight-check secrets`.

use lunarlight_check::{KIT, Manifest};

use crate::project::Project;

/// The fixture with a gitleaks of the version the kit pins, which runs
/// `then` over the history.
fn leaked(name: &str, then: &str) -> Project {
    let project = Project::new(name);
    let version = Manifest::parse(KIT)
        .unwrap()
        .pin("gitleaks")
        .unwrap()
        .version()
        .to_owned();
    project.tool(
        "gitleaks",
        &format!(
            r#"if [ "$1" = --version ]; then echo "gitleaks version {version}"; exit 0; fi
{then}"#
        ),
    );
    project
}

#[test]
fn a_history_with_no_secret_passes_and_every_commit_is_read() {
    let project = leaked("secrets-none", "exit 0");
    let answer = project.run(&["secrets"], &[]);
    assert_eq!(
        (answer.code, answer.err.as_str()),
        (0, ""),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("gitleaks finds no secret in the commits read"),
        "{}",
        answer.out
    );
    assert_eq!(
        project.ran("gitleaks"),
        ["--version", "git --no-banner --redact --exit-code 1 ."]
    );
}

#[test]
fn the_commits_read_are_those_log_opts_names() {
    let project = leaked("secrets-range", "exit 0");
    let answer = project.run(&["secrets", "--log-opts", "HEAD~1..HEAD"], &[]);
    assert_eq!(answer.code, 0, "{}", answer.out);
    assert_eq!(
        project.ran("gitleaks")[1],
        "git --no-banner --redact --exit-code 1 --log-opts=HEAD~1..HEAD ."
    );
}

#[test]
fn a_secret_in_a_commit_fails_the_run_redacted() {
    let project = leaked(
        "secrets-found",
        r#"echo "Finding: key = REDACTED"; echo "File: deploy.pem"; exit 1"#,
    );
    let answer = project.run(&["secrets"], &[("GITHUB_ACTIONS", "true")]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("gitleaks finds a secret in a commit"),
        "{}",
        answer.out
    );
    assert!(answer.out.contains("File: deploy.pem"), "{}", answer.out);
    assert!(answer.out.contains("::error"), "{}", answer.out);
}

#[test]
fn a_gitleaks_off_its_pin_is_not_run() {
    let project = leaked("secrets-unpinned", "exit 0");
    project.tool("gitleaks", "echo gitleaks version 0.0.1");
    let answer = project.run(&["secrets"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("the gitleaks on the PATH says it is another version"),
        "{}",
        answer.out
    );
    assert_eq!(project.ran("gitleaks"), ["--version"]);
}
