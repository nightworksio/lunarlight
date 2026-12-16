//! `lunarlight-check fuzz`.

use lunarlight_check::{KIT, Manifest};

use crate::project::Project;

/// The fixture with two fuzz targets, a nightly rustc that names its host,
/// and a cargo whose fuzz is the version the kit pins and runs each target
/// by `run`, a script handed the target as `$target`.
fn fuzzed(name: &str, run: &str) -> Project {
    let project = Project::new(name);
    project.write(
        "fuzz/Cargo.toml",
        "[[bin]]\nname = \"add_sum\"\n\n[[bin]]\nname = \"sub_diff\"\n",
    );
    project.commit("the fuzz targets");
    let version = Manifest::parse(KIT)
        .unwrap()
        .pin("cargo-fuzz")
        .unwrap()
        .version()
        .to_owned();
    project.tool("cargo-fuzz", "exit 0");
    project.tool("rustc", "echo 'host: x86_64-unknown-linux-gnu'");
    project.tool(
        "cargo",
        &format!(
            r#"case "$1 $2 $3" in
  "fuzz --version ") echo "cargo-fuzz {version}" ;;
  "+nightly fuzz build") exit 0 ;;
  "+nightly fuzz run") target="$8"; {run} ;;
  *) echo "handed $*"; exit 9 ;;
esac"#
        ),
    );
    project
}

#[test]
fn every_target_that_holds_its_time_passes() {
    let project = fuzzed("fuzz-held", r#"echo "Done 1200 runs in 60 second(s)""#);
    let answer = project.run(&["fuzz", "--seconds", "5"], &[]);
    assert_eq!(
        (answer.code, answer.err.as_str()),
        (0, ""),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("every fuzz target ran its time and held"),
        "{}",
        answer.out
    );
    let ran = project.ran("cargo");
    assert!(
        ran.contains(
            &"+nightly fuzz run --fuzz-dir fuzz --target x86_64-unknown-linux-gnu add_sum -- -max_total_time=5 -timeout=30"
                .to_owned()
        ),
        "{ran:?}"
    );
    assert!(ran.iter().any(|run| run.contains(" sub_diff ")), "{ran:?}");
}

#[test]
fn a_target_that_finds_an_input_or_runs_none_fails() {
    let project = fuzzed(
        "fuzz-found",
        r#"if [ "$target" = add_sum ]; then mkdir -p fuzz/artifacts/add_sum; : > fuzz/artifacts/add_sum/crash-1; exit 1; fi"#,
    );
    let answer = project.run(&["fuzz"], &[("GITHUB_ACTIONS", "true")]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("a fuzz target found an input it does not hold, or ran none"),
        "{}",
        answer.out
    );
    assert!(
        answer
            .out
            .contains("add_sum found an input, which is in fuzz/artifacts"),
        "{}",
        answer.out
    );
    assert!(
        answer.out.contains("sub_diff ran no input"),
        "{}",
        answer.out
    );
}

#[test]
fn a_base_takes_the_targets_its_change_reaches() {
    let project = fuzzed("fuzz-since", r#"echo "Done 3 runs in 1 second(s)""#);
    let base = project.git(&["rev-parse", "HEAD"]);
    project.write("fuzz/fuzz_targets/sub_diff.rs", "// the target\n");
    project.commit("a target's source");
    let answer = project.run(&["fuzz", "--base", &base], &[]);
    assert_eq!(answer.code, 0, "{}", answer.out);
    let ran = project.ran("cargo");
    assert!(ran.iter().any(|run| run.contains(" sub_diff ")), "{ran:?}");
    assert!(!ran.iter().any(|run| run.contains(" add_sum ")), "{ran:?}");
}

#[test]
fn a_cargo_fuzz_off_its_pin_is_not_run() {
    let project = fuzzed("fuzz-unpinned", "exit 0");
    project.tool("cargo", r#"echo "cargo-fuzz 0.0.1""#);
    let answer = project.run(&["fuzz"], &[]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(
        answer
            .out
            .contains("the cargo-fuzz on the PATH says it is another version"),
        "{}",
        answer.out
    );
    assert_eq!(project.ran("cargo"), ["fuzz --version"]);
}
