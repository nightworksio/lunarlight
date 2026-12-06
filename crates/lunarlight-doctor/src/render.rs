//! A report, written six ways.
//!
//! Each renderer is a `Display` over a borrowed report, so none of them
//! prints and none of them chooses where its output goes: the application
//! writes it to its standard output, a file or an HTTP answer. What a
//! report says is the same in all six. Only who reads it differs.

mod code_quality;
mod fingerprint;
mod github;
mod json;
mod markdown;
mod sarif;
mod text;

pub use code_quality::CodeQuality;
pub use github::Github;
pub use json::{Json, VERSION};
pub use markdown::Markdown;
pub use sarif::Sarif;
pub use text::Text;

use crate::report::Checked;

/// What a finding says to a CI, one sentence or one piece of evidence to a
/// line: its `what`, `means` and `todo`, and then each piece of evidence as
/// its name and its value, each credential in it redacted. An annotation,
/// a SARIF result and a Code Quality issue each say this.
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

#[cfg(test)]
pub(crate) use json::Document;

#[cfg(test)]
pub(crate) mod testing {
    //! The reports the renderers' tests and the schema's share.

    use std::fmt::{self, Display, Write};

    use lunarlight_secret::{Secret, SecretText};

    use crate::finding::Finding;
    use crate::location::Location;
    use crate::report::Report;

    /// The credential in the specimen, which no rendering of it may hold.
    pub(crate) const SPECIMEN_KEY: &str = "hunter2-hunter2";

    /// A writer with room for `left` more bytes, which fails past them.
    struct Room {
        left: usize,
    }

    impl Write for Room {
        fn write_str(&mut self, text: &str) -> fmt::Result {
            self.left = self.left.checked_sub(text.len()).ok_or(fmt::Error)?;
            Ok(())
        }
    }

    /// Whether `rendered` fits a writer with room for `room` bytes: a
    /// renderer hands on the error of the writer it was given.
    pub(crate) fn fits(rendered: &impl Display, room: usize) -> bool {
        write!(Room { left: room }, "{rendered}").is_ok()
    }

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
                    .then_secret(Secret::named("CACHE_PASSWORD", SPECIMEN_KEY))
                    .then("@cache.example"),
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
