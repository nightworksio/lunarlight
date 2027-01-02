//! Layer 1, values: metrics as text, in the two formats a Prometheus server
//! scrapes, read within bounds and written.
//!
//! - The text format, version 0.0.4, and the same with names in UTF-8,
//!   version 1.0.0: [`Format::Text`].
//! - `OpenMetrics` 1.0, which adds units, exemplars, the moment a counter
//!   began, and an end that says the text is whole: [`Format::OpenMetrics`].
//!
//! [`Format::told_by`] tells which one a `Content-Type` names. [`read`] reads
//! a text as Prometheus' own readers read it, and what it answers is a
//! [`Family`] for each metric, with its type, its help, its unit and its
//! [`Sample`]s. [`Writing`] writes families in either format, so what was
//! read in one may be written in the other.
//!
//! # What a family holds
//!
//! A family has one name, and a sample says which [`Part`] of the family it
//! is: a histogram `wait` has the samples `wait_bucket`, `wait_sum` and
//! `wait_count`, whose parts are [`Part::Bucket`], [`Part::Sum`] and
//! [`Part::Count`]. A name that belongs to no family the text declared is a
//! family of its own, of [`MetricType::Unknown`].
//!
//! # Reading
//!
//! A scrape is another program's text, so it is read within [`Limits`]: its
//! bytes, its families, its samples, the labels of one and the bytes of one
//! name, value or help. Each is checked before the memory it bounds is
//! taken. A refusal names the byte and the line, and never the text.
//!
//! The bound of a bucket and the quantile of a summary are written in one
//! way in every sample read, `OpenMetrics`' own, `10.0` for `10`, as
//! Prometheus stores them, so that a series keeps its name when its process
//! changes format. [`Reading::as_written`] leaves them as the exporter wrote
//! them, for what keeps a series under the name its scrape gave it.
//!
//! Neither format has native histograms in its stable version, and a text
//! that holds one is refused. `OpenMetrics` 2.0, which is experimental, and
//! the protocol buffers are told apart by their media types and refused.
//!
//! # Writing
//!
//! What one format has no word for is written as the nearest it has: in the
//! text format an info metric is a gauge, the moment a counter began is a
//! gauge of its own, and units and exemplars are left out. A name is written
//! with a `_` for each character the older readers do not take, or as it is
//! where [`Writing::utf8`] asks for that.
//!
//! A family Prometheus' readers would refuse is not written, since one such
//! family makes them take nothing of the whole text: one with no name, two
//! written alike, a label written `__name__` or with no name, a sample of a
//! part its type has not. The [`WriteError`] says which [`WriteKind`] it is
//! and the family's place among those handed over, and never a name.
//!
//! With the `problem` feature, which is off by default, an [`Error`], a
//! [`MediaError`] and a [`WriteError`] explain themselves as a
//! `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_exposition::{Family, Format, Limits, MetricType, Part, Sample, Writing, read};
//!
//! let served = Family::new("jobs", MetricType::Counter)
//!     .help("Jobs done.")
//!     .sample(Sample::new(Part::Total, 3).label("queue", "mail"));
//! let text = Writing::text().write(&[served])?;
//! assert_eq!(
//!     text,
//!     "# HELP jobs_total Jobs done.\n# TYPE jobs_total counter\njobs_total{queue=\"mail\"} 3\n"
//! );
//!
//! let format = Format::told_by("text/plain; version=0.0.4")?;
//! let families = read(text.as_bytes(), format, Limits::new())?;
//! assert_eq!(families[0].name(), "jobs_total");
//! assert_eq!(families[0].samples()[0].value(), 3.0);
//!
//! let written = Writing::open_metrics().write(&families)?;
//! assert!(written.contains("# TYPE jobs counter\njobs_total{queue=\"mail\"} 3\n"));
//! assert!(written.ends_with("# EOF\n"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]
// A reader of another program's text counts its bytes and samples, and an
// overflow there panics in a debug build and wraps in a release one. Every
// count is of a text held in memory, so each sum saturates.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod family;
mod format;
mod limits;
pub mod name;
pub mod number;
#[cfg(feature = "problem")]
mod problem;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod read;
mod write;

pub use error::{Error, Kind, WriteError, WriteKind};
pub use family::{Exemplar, Family, MetricType, Part, Sample, Value};
pub use format::{Format, MediaError};
pub use limits::Limits;
pub use read::{Reading, read};
pub use write::Writing;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a text of metrics is not read into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
