//! `lunarlight-check vectors`.

use crate::project::Project;

#[test]
fn a_runner_that_answers_every_case_holds() {
    let project = Project::new("vectors-held");
    let answer = project.run(
        &["vectors", "--runner", "python3 runner.py", "--", "add"],
        &[],
    );
    assert_eq!(
        (answer.code, answer.err.as_str()),
        (0, ""),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("the runner answers every vector of add"),
        "{}",
        answer.out
    );
}

#[test]
fn a_case_answered_otherwise_fails_its_component_by_name() {
    let project = Project::new("vectors-failed");
    project.write(
        "elsewhere/add/sum/two-and-three.json",
        &project
            .read("vectors/add/sum/two-and-three.json")
            .replace("\"sum\": 5", "\"sum\": 6"),
    );
    let answer = project.run(
        &[
            "vectors",
            "--runner",
            "python3 runner.py",
            "--directory",
            "elsewhere",
            "--",
            "add",
            "subtract",
        ],
        &[("GITHUB_ACTIONS", "true")],
    );
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("the runner does not answer the vectors of add as they say"),
        "{}",
        answer.out
    );
    assert!(
        answer.out.contains("sum/two-and-three failed"),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("the runner does not answer the vectors of subtract as they say"),
        "{}",
        answer.out
    );
}

#[test]
fn a_report_that_leaves_a_case_out_fails() {
    let project = Project::new("vectors-unreported");
    project.write("vectors/add/sum/zero.json", "{}");
    project.write(
        "one.sh",
        "echo '{\"component\": \"add\", \"case\": \"sum/zero\", \"outcome\": \"pass\"}'\n",
    );
    let answer = project.run(&["vectors", "--runner", "sh one.sh", "--", "add"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer.out.contains("sum/two-and-three is not reported"),
        "{}",
        answer.out
    );
}

#[test]
fn a_report_with_no_python_to_read_it_fails_its_check() {
    let project = Project::new("vectors-no-python");
    let answer = project.run_on(
        &project.root.join(".bin").display().to_string(),
        &["vectors", "--runner", "runner", "--", "add"],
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
