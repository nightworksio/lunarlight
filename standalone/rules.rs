//! The rules each workspace under `standalone/` keeps: those of the main
//! workspace. Each includes this file in its `tests/rules.rs` and hands it
//! its own manifest and `deny.toml`, so the three cannot drift apart.

/// The main workspace's manifest.
const ROOT: &str = include_str!("../Cargo.toml");
/// The main workspace's `deny.toml`.
const ROOT_DENY: &str = include_str!("../deny.toml");

/// The `deny.toml` of each workspace under `standalone/`, which skip the
/// same second versions, as each takes Fastly's library.
const DENIES: [&str; 3] = [
    include_str!("lunarlight-egress-fastly/deny.toml"),
    include_str!("lunarlight-moth-fastly/deny.toml"),
    include_str!("lunarlight-store-fastly-kv/deny.toml"),
];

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

/// Asserts that the lints and the package of `ours`, a workspace's
/// manifest, are those of the main workspace.
pub fn lints_and_package(ours: &str) {
    let lints = |line: &str| line.starts_with("[workspace.lints.");
    assert!(under(ROOT, lints).len() > 10);
    assert_eq!(under(ours, lints), under(ROOT, lints));

    let package = |line: &str| line == "[workspace.package]";
    assert_eq!(under(ours, package), under(ROOT, package));
}

/// The lines of a `deny.toml` without what it skips, and what it skips.
fn skipped(deny: &str) -> Option<(Vec<&str>, Vec<&str>)> {
    let lines = under(deny, |_| true);
    let start = lines.iter().position(|line| *line == "skip = [")?;
    let length = lines.get(start..)?.iter().position(|line| *line == "]")?;
    let mut rest = lines;
    let skip = rest.drain(start..=start.saturating_add(length)).collect();
    Some((rest, skip))
}

/// `lines` without the advisories they accept, and those advisories. An
/// advisory names a crate one lockfile holds and another need not, so each
/// workspace accepts its own; a list with nothing in it is written on its
/// one line.
fn accepted(lines: Vec<&str>) -> (Vec<&str>, Vec<&str>) {
    let mut rest = Vec::new();
    let mut ignored = Vec::new();
    let mut within = false;
    for line in lines {
        if line == "ignore = [" {
            within = true;
        } else if within && line == "]" {
            within = false;
        } else if within {
            ignored.push(line);
        } else if line != "ignore = []" {
            rest.push(line);
        }
    }
    (rest, ignored)
}

/// Asserts that `ours`, a workspace's `deny.toml`, allows what the main
/// workspace's allows, beside the second versions it skips, each named by
/// its version and its reason, and the advisories it accepts, each named by
/// its id and its reason; and that every workspace's is the same.
pub fn dependencies(ours: &str) {
    let (rest, skip) = skipped(ours).unwrap_or_default();
    let (root, _) = skipped(ROOT_DENY).unwrap_or_default();
    assert!(
        !skip.is_empty() && !root.is_empty(),
        "each deny.toml skips a list"
    );
    let (rest, ignored) = accepted(rest);
    let (root, _) = accepted(root);
    assert_eq!(rest, root);
    for line in ignored {
        assert!(
            line.contains("RUSTSEC-") && line.contains("reason = "),
            "{line}"
        );
    }
    let named = skip
        .get(1..skip.len().saturating_sub(1))
        .unwrap_or_default();
    for line in named {
        assert!(line.contains('@') && line.contains("reason = "), "{line}");
    }
    for deny in DENIES {
        assert_eq!(deny, ours);
    }
}
