//! The supply-chain tier: what the project builds with, as the kit's
//! supply-chain tier reads it.

use lunarlight_doctor::Report;

use crate::checks::{Tool, checked, unfit};
use crate::kit::Kit;
use crate::{Manifest, Tools, words};

const CARGO_DENY: Tool = Tool {
    name: "cargo-deny",
    version: &["cargo", "deny", "--version"],
    title: words::deny_title,
    holds: words::deny_holds,
    broken: words::deny_broken,
    means: words::deny_means,
    todo: words::deny_todo,
};

const ADVISORIES: Tool = Tool {
    name: "cargo-audit",
    version: &["cargo", "audit", "--version"],
    title: words::advisories_title,
    holds: words::advisories_holds,
    broken: words::advisories_broken,
    means: words::advisories_means,
    todo: words::advisories_todo,
};

/// The supply-chain tier over the project `tools` run in, with the kit's
/// scripts in `kit`: the bans, licences and sources cargo deny checks, and
/// the advisories of every lockfile git tracks, each read by its own
/// ecosystem's tool (`advisories.sh`, which Lunarlight's own gate reads its
/// lockfiles with). Both run whatever the other found, cargo-deny and
/// cargo-audit held to their pins first.
#[must_use]
pub fn supply_chain(tools: &Tools, manifest: &Manifest, kit: &Kit) -> Report {
    let mut report = Report::new("lunarlight-check supply-chain");
    let arguments = ["deny", "--locked", "check", "bans", "licenses", "sources"];
    report.push(
        CARGO_DENY.name,
        (CARGO_DENY.title)(),
        checked(tools, manifest, &CARGO_DENY, ("cargo", &arguments), &[]),
    );
    let script = kit.script("advisories.sh");
    let advisories = unfit(tools, manifest, &CARGO_DENY).unwrap_or_else(|| {
        checked(
            tools,
            manifest,
            &ADVISORIES,
            ("bash", &[script.as_os_str()]),
            &[("ADVISORIES_ROOT", tools.directory().as_os_str())],
        )
    });
    report.push("advisories", (ADVISORIES.title)(), advisories);
    report
}
