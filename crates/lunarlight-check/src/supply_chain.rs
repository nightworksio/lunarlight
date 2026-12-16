//! The supply-chain tier: what the project builds with, as the kit's
//! supply-chain tier reads it.

use lunarlight_doctor::Report;

use crate::checks::{Tool, checked, unfit};
use crate::kit::Kit;
use crate::{Manifest, Tools};

const CARGO_DENY: Tool = Tool {
    name: "cargo-deny",
    version: &["cargo", "deny", "--version"],
    title: "Bans, licences and sources",
    holds: "cargo deny finds every dependency allowed by its ban, licence and source",
    broken: "cargo deny finds a dependency its configuration does not allow",
    means: "a dependency is banned, under a licence not allowed, or from a source not trusted",
    todo: "replace the dependency, or allow it in deny.toml with the reason beside it",
};

const ADVISORIES: Tool = Tool {
    name: "cargo-audit",
    version: &["cargo", "audit", "--version"],
    title: "Advisories",
    holds: "no lockfile git tracks names a dependency with an advisory, or one that is yanked",
    broken: "a lockfile names a dependency with an advisory, or one that is yanked",
    means: "a dependency the project is built with has a known weakness, or was withdrawn",
    todo: "update the dependency, or ignore the advisory in deny.toml with the reason beside it",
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
        CARGO_DENY.title,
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
    report.push("advisories", ADVISORIES.title, advisories);
    report
}
