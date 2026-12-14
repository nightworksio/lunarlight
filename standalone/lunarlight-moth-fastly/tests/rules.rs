//! The rules of this workspace are those of the main one.

const ROOT: &str = include_str!("../../../Cargo.toml");
const OURS: &str = include_str!("../Cargo.toml");
const ROOT_DENY: &str = include_str!("../../../deny.toml");
const OUR_DENY: &str = include_str!("../deny.toml");

/// The lines of `toml` that say something, under the headings that `wanted` picks.
fn under(toml: &str, wanted: fn(&str) -> bool) -> Vec<&str> {
    let mut within = false;
    let mut lines = Vec::new();
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            within = wanted(line);
        }
        if within && !line.is_empty() && !line.starts_with('#') {
            lines.push(line);
        }
    }
    lines
}

#[test]
fn the_lints_and_the_package_are_those_of_the_main_workspace() {
    let lints = |line: &str| line.starts_with("[workspace.lints.");
    assert!(under(ROOT, lints).len() > 10);
    assert_eq!(under(OURS, lints), under(ROOT, lints));

    let package = |line: &str| line == "[workspace.package]";
    let root = under(ROOT, package).join("\n");
    let root = root.replace("\"LICENSE.md\"", "\"../../LICENSE.md\"");
    assert_eq!(under(OURS, package).join("\n"), root);
}

/// The lines of a `deny.toml` without what it skips, and what it skips.
fn skipped(deny: &str) -> Option<(Vec<&str>, Vec<&str>)> {
    let lines = under(deny, |_| true);
    let start = lines.iter().position(|line| *line == "skip = [")?;
    let length = lines.get(start..)?.iter().position(|line| *line == "]")?;
    let mut rest = lines;
    let skip = rest.drain(start..=start + length).collect();
    Some((rest, skip))
}

#[test]
fn a_dependency_must_be_what_it_must_be_in_the_main_workspace() {
    let (ours, skip) = skipped(OUR_DENY).unwrap();
    assert_eq!(ours, skipped(ROOT_DENY).unwrap().0);
    for line in &skip[1..skip.len() - 1] {
        assert!(line.contains('@') && line.contains("reason = "), "{line}");
    }
}
