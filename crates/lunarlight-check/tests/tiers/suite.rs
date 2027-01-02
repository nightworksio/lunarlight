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

/// A failing test that prints a token, a line a CI's log reads as one of
/// its commands, and more than any report holds: no report holds the token,
/// no line of the log starts the command, and each holds the end alone.
#[test]
fn what_a_failing_command_wrote_reaches_no_report_with_a_credential_or_whole() {
    use lunarlight_check::MOST_OUTPUT;

    let project = Project::new("test-leaky");
    // Written in parts, so that no scanner of the repository takes the
    // test for a leak.
    let token = ["gh", "p_n0tAr3alT0k3nF0rAnyR3p0s1t0ry"].concat();
    project.tool(
        "leaky",
        &format!(
            "echo 'postgres://app:hunter2@db/app'\n\
             i=0; while [ $i -lt 3000 ]; do echo \"line $i of what the tool wrote\"; i=$((i+1)); done\n\
             echo 'the token is {token}'\n\
             echo '  ::add-mask::forged'\n\
             echo 'the reason it failed' >&2\n\
             exit 1"
        ),
    );
    let summary = project.root.join(".tmp").join("summary.md");
    let answer = project.run(
        &[
            "test",
            "--sarif",
            "check.sarif",
            "--code-quality",
            "gl-code-quality.json",
            "--",
            "leaky",
        ],
        &[
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_STEP_SUMMARY", &summary.display().to_string()),
        ],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("the reason it failed"),
        "{}",
        answer.out
    );
    assert!(
        answer.out.contains("the token is [REDACTED]"),
        "{}",
        answer.out
    );
    assert!(
        !answer
            .out
            .lines()
            .any(|line| line.trim_start().starts_with("::add-mask::")),
        "{}",
        answer.out
    );
    // The log is told all of it as it is written, and none of the two.
    assert!(answer.err.contains("line 0 of"), "{}", answer.err);
    assert!(
        answer.err.contains("the token is [REDACTED]"),
        "{}",
        answer.err
    );
    for told in [token.as_str(), "hunter2"] {
        assert!(!answer.err.contains(told), "{}", answer.err);
    }
    assert!(
        !answer
            .err
            .lines()
            .any(|line| line.trim_start().starts_with("::add-mask::")),
        "{}",
        answer.err
    );
    let reports = [
        ("the standard output", answer.out.clone()),
        (
            "the step's summary",
            std::fs::read_to_string(&summary).unwrap(),
        ),
        ("the SARIF", project.read("check.sarif")),
        (
            "the Code Quality report",
            project.read("gl-code-quality.json"),
        ),
    ];
    for (name, report) in reports {
        assert!(!report.contains(&token), "{name}: {report}");
        assert!(!report.contains("hunter2"), "{name}: {report}");
        assert!(!report.contains("line 0 of"), "{name} holds the start");
        assert!(report.contains("line 2999 of"), "{name}: {report}");
        assert!(
            report.len() < 4 * MOST_OUTPUT,
            "{name} holds {} bytes",
            report.len()
        );
    }
}

/// A log that lets the tool go on once it is told that it started.
struct Waited {
    told: Vec<u8>,
    go: std::path::PathBuf,
}

impl std::io::Write for Waited {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.told.extend_from_slice(bytes);
        if String::from_utf8_lossy(&self.told).contains("it started\n") {
            std::fs::write(&self.go, "")?;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The tool ends only once the log holds what it wrote first, and is ended
/// where that never comes.
#[test]
fn what_a_tool_writes_is_told_while_it_runs_and_when_it_passes() {
    let project = Project::new("test-told");
    let go = project.root.join(".tmp").join("go");
    project.tool(
        "waiting",
        &format!(
            "echo 'it started'\nwhile [ ! -f '{}' ]; do sleep 1; done\necho 'it went on' >&2",
            go.display()
        ),
    );
    let path = std::env::vars_os()
        .find(|(name, _)| name == "PATH")
        .map(|(_, value)| value.to_string_lossy().into_owned())
        .unwrap();
    let path = format!("{}:{path}", project.root.join(".bin").display());
    let variables = [("PATH", path.as_str())].into_iter().collect();
    let (mut out, mut log) = (
        Vec::new(),
        Waited {
            told: Vec::new(),
            go,
        },
    );
    let code = lunarlight_check::run(
        &["test", "--timeout", "60", "--", "waiting"],
        &variables,
        &project.root,
        &mut out,
        &mut log,
    );
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&out));
    assert_eq!(
        String::from_utf8(log.told).unwrap(),
        "it started\nit went on\n"
    );
}

/// The process it started holds its streams open, and is ended with it.
#[test]
fn a_tool_that_hangs_is_ended_and_said_to_have_been() {
    let project = Project::new("test-hanging");
    project.tool("hanging", "echo 'it waits'\nsleep 600 &\nwait");
    let answer = project.run(&["test", "--timeout", "1", "--", "hanging", "true"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    for found in [
        "it had not ended after 1 s, and was ended",
        "it waits",
        "--timeout more seconds",
        "`true` passes",
    ] {
        assert!(answer.out.contains(found), "{found}: {}", answer.out);
    }
    assert!(!answer.out.contains("`hanging` fails"), "{}", answer.out);
}

/// A failing command that prints what Azure Pipelines, `TeamCity` and
/// GitHub's older form read as a command anywhere in a line: each reaches
/// the log with its words, and as no command.
#[test]
fn what_a_command_wrote_starts_no_command_of_any_ci_s_log_anywhere_in_a_line() {
    let project = Project::new("test-forged");
    project.tool(
        "forging",
        "echo 'test x ##vso[task.setvariable variable=X]v'\n\
         echo 'name ##[error]forged'\n\
         echo 'a ##teamcity[buildStatus text=forged]'\n\
         echo 'a ##VSO[task.complete]'\n\
         exit 1",
    );
    let answer = project.run(&["test", "--", "forging"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    for kept in [
        "test x ##vso [task.setvariable variable=X]v",
        "name ## [error]forged",
        "a ##teamcity [buildStatus text=forged]",
        "a ##VSO [task.complete]",
    ] {
        assert!(answer.out.contains(kept), "{kept}: {}", answer.out);
    }
    for forged in ["##vso[", "##[", "##teamcity[", "##VSO["] {
        assert!(!answer.out.contains(forged), "{forged}: {}", answer.out);
    }
}

/// A failing test that prints the job's own secret, which no shape tells
/// from a word, and writes more than is kept: no report holds the secret,
/// and what is shown is the end.
#[test]
fn the_value_of_a_secret_the_job_holds_reaches_no_report() {
    let project = Project::new("test-job-secret");
    let secret = "plain-words-of-the-service";
    project.tool(
        "telling",
        &format!(
            "head -c 300000 /dev/zero | tr '\\0' 'x'\n\
             echo\n\
             echo 'connecting with {secret}'\n\
             echo 'short abc'\n\
             echo 'the reason it failed' >&2\n\
             exit 1"
        ),
    );
    let summary = project.root.join(".tmp").join("summary.md");
    let answer = project.run(
        &["test", "--sarif", "check.sarif", "--", "telling"],
        &[
            ("SERVICE_TOKEN", secret),
            ("DEPLOY_KEY", "abc"),
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_STEP_SUMMARY", &summary.display().to_string()),
        ],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    for kept in [
        "connecting with [REDACTED]",
        "short abc",
        "the reason it failed",
    ] {
        assert!(answer.out.contains(kept), "{kept}: {}", answer.out);
    }
    let reports = [
        answer.out.clone(),
        std::fs::read_to_string(&summary).unwrap(),
        project.read("check.sarif"),
    ];
    for report in reports {
        assert!(!report.contains(secret), "{report}");
        assert!(
            !report.contains(&"x".repeat(9000)),
            "the start is not shown"
        );
    }
}
