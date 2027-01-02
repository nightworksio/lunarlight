//! What `conforms_in_node!` does with a script that never ends, that leaves a
//! program behind, or that only takes its time.

use std::path::Path;
use std::time::Duration;

use lunarlight_testkit::Scratch;
use lunarlight_testkit::hosted::Unconforming;

/// How long a script may say nothing here, and how long it may take.
const SILENT: Duration = Duration::from_secs(5);
const WHOLE: Duration = Duration::from_secs(60);

/// The script `what` of tests/limited.mjs, run within limits, which names the
/// child it leaves in a file of `child`.
fn ran(what: &str, child: &Path, whole: Duration) -> Result<(), Unconforming> {
    lunarlight_testkit::conforms_in_node!(
        within(SILENT, whole),
        "tests/limited.mjs",
        what,
        child.join("child")
    )
}

#[test]
#[ignore = "it needs node"]
fn a_silent_script_is_ended_with_its_host_and_says_what_it_said_last() {
    let child = Scratch::new("limited-silent").unwrap();
    let said = ran("silent", &child, WHOLE).unwrap_err().to_string();
    assert!(
        said.contains("tests/limited.mjs was ended: it said nothing for 5 s"),
        "{said}"
    );
    assert!(
        said.contains("the last of its stdout:\nit conforms"),
        "{said}"
    );
    assert!(
        said.contains("the last of its stderr:\nthe host is asked"),
        "{said}"
    );
    ran("gone", &child, WHOLE).unwrap();
}

#[test]
#[ignore = "it needs node"]
fn a_script_that_never_ends_is_ended_though_it_speaks() {
    let said = ran("endless", &Scratch::new("limited-endless").unwrap(), SILENT)
        .unwrap_err()
        .to_string();
    assert!(said.contains("was ended: it ran past 5 s"), "{said}");
    assert!(said.contains("again"), "{said}");
}

#[test]
#[ignore = "it needs node"]
fn what_a_script_left_behind_is_ended_and_its_answer_stands() {
    let child = Scratch::new("limited-leaves").unwrap();
    ran("leaves", &child, WHOLE).unwrap();
    ran("gone", &child, WHOLE).unwrap();
}

#[test]
#[ignore = "it needs node"]
fn a_script_that_is_only_slow_is_left_to_end() {
    ran("slow", &Scratch::new("limited-slow").unwrap(), WHOLE).unwrap();
}

#[test]
#[ignore = "it needs node"]
fn a_script_whose_cargo_waits_for_another_is_not_silent() {
    ran("locked", &Scratch::new("limited-locked").unwrap(), WHOLE).unwrap();
}

#[test]
#[ignore = "it needs node"]
fn a_script_ends_where_what_runs_it_is_told_to() {
    ran("told", &Scratch::new("limited-told").unwrap(), WHOLE).unwrap();
}

#[test]
#[ignore = "it needs node"]
fn a_script_runs_within_the_limits_of_every_suite_where_none_are_given() {
    lunarlight_testkit::conforms_in_node!("tests/limited.mjs", "slow").unwrap();
}
