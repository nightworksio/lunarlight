//! A report, written seven ways: as text and as JSON always, and for a CI,
//! with the `ci` feature, as annotations, a step's summary, SARIF, a Code
//! Quality report and the annotations of a check run.
//!
//! Each renderer is a `Display` over a borrowed report, so none of them
//! prints and none of them chooses where its output goes: the application
//! writes it to its standard output, a file or an HTTP answer. What a
//! report says is the same in all seven. Only who reads it differs.

#[cfg(feature = "ci")]
mod annotated;
#[cfg(feature = "ci")]
mod code_quality;
#[cfg(feature = "ci")]
mod fingerprint;
#[cfg(feature = "ci")]
mod github;
mod json;
#[cfg(feature = "ci")]
mod markdown;
#[cfg(feature = "ci")]
mod sarif;
mod text;
mod words;

#[cfg(feature = "ci")]
pub use annotated::{Annotated, Placed};
#[cfg(feature = "ci")]
pub use code_quality::CodeQuality;
#[cfg(feature = "ci")]
pub use github::Github;
pub use json::{Json, VERSION};
#[cfg(feature = "ci")]
pub use markdown::Markdown;
#[cfg(feature = "ci")]
pub use sarif::Sarif;
pub use text::Text;

#[cfg(feature = "ci")]
use crate::location::Location;
#[cfg(feature = "ci")]
use crate::report::{Checked, Report};
#[cfg(feature = "ci")]
use crate::status::Status;

/// What a finding says to a CI, one sentence or one piece of evidence to a
/// line: its `what`, `means` and `todo`, and then each piece of evidence as
/// its name and its value, each credential in it redacted. An annotation,
/// a SARIF result, a Code Quality issue and an annotation of a check run
/// each say this.
#[cfg(feature = "ci")]
fn message(checked: &Checked) -> String {
    let finding = checked.finding();
    let said = [Some(finding.what()), finding.means(), finding.todo()];
    let seen = finding
        .evidence()
        .iter()
        .map(|evidence| format!("{}: {}", evidence.name(), evidence.printed()));
    said.into_iter()
        .flatten()
        .map(str::to_owned)
        .chain(seen)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where a renderer for a CI places `checked`: where its finding points,
/// where that is a file written from the root
/// ([`Location::is_within_root`]). A finding whose file is absolute, on a
/// drive or climbs out by `..` is placed as one that points at no file, so
/// that no annotation, result or issue publishes the path of a machine or
/// is put where nothing is shown.
#[cfg(feature = "ci")]
fn placed(checked: &Checked) -> Option<&Location> {
    checked
        .finding()
        .location()
        .filter(|location| location.is_within_root())
}

/// Each check of `report` that did not simply hold and that a renderer for
/// a CI places at no file, as it points at none written from the root and
/// `at` names none, in the order of the report: what
/// [`Annotated::unplaced`] and [`CodeQuality::unplaced`] answer, the same
/// checks for the same `at`.
#[cfg(feature = "ci")]
fn unplaced<'a>(report: &'a Report, at: Option<&str>) -> Vec<&'a Checked> {
    if at.is_some() {
        return Vec::new();
    }
    report
        .checks()
        .iter()
        .filter(|checked| checked.finding().status() != Status::Ok && placed(checked).is_none())
        .collect()
}

#[cfg(test)]
pub(crate) use json::Document;

#[cfg(test)]
pub(crate) mod testing {
    //! The reports the renderers' tests and the schema's share.

    use lunarlight_secret::{Secret, SecretText};

    use crate::finding::Finding;
    use crate::location::Location;
    use crate::report::Report;

    /// The credential in the specimen, which no rendering of it may hold.
    pub(crate) const SPECIMEN_KEY: &str = "hunter2-hunter2";

    /// A report with a check of every status, as a doctor would word them.
    pub(crate) fn specimen() -> Report {
        let mut report = Report::new("acme doctor");
        report.push(
            "config",
            "The config file",
            Finding::ok("app.toml reads, and every name in it resolves.").shown("path", "app.toml"),
        );
        report.push(
            "cache.attempts",
            "The cache's write attempts",
            Finding::warn(
                "cache.attempts is set above its default.",
                "A write that keeps failing is tried more times.",
                "Set it back where nothing needs it.",
            )
            .at(Location::at_column("app.toml", 12, 1))
            .displayed("cache.attempts", &12),
        );
        report.push(
            "cache.kind",
            "The cache",
            Finding::fail(
                "The cache is kept in memcached, which this host has no client for.",
                "Nothing is cached, so every answer is worked out again.",
                "Set [cache] kind to redis or memory.",
            )
            .at(Location::at_line("app.toml", 9))
            .shown("cache.kind", "memcached")
            .shown(
                "cache.url",
                SecretText::plain("memcached://")
                    .and_secret(Secret::named("CACHE_PASSWORD", SPECIMEN_KEY))
                    .and("@cache.example"),
            )
            .withheld("CACHE_TOKEN"),
        );
        report.push(
            "cache.key",
            "The cache's key",
            Finding::skip("CACHE_KEY is not set here, so nothing that reads it was checked.")
                .with_todo("Run the doctor where it is set."),
        );
        report
    }
}
