//! How much a line matters.

use std::fmt;

use lunarlight_trace::Severity;

/// How much a line matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Level {
    /// What helps follow a piece of work, and nothing more.
    Debug,
    /// What happened: each request and its answer, each run and its end.
    Info,
    /// What may need looking into.
    Warning,
    /// What failed.
    Error,
}

impl Level {
    /// The level's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    /// The severity OpenTelemetry has for it, which a collector and a line
    /// of JSON are told.
    #[must_use]
    pub const fn severity(self) -> Severity {
        match self {
            Self::Debug => Severity::Debug,
            Self::Info => Severity::Info,
            Self::Warning => Severity::Warn,
            Self::Error => Severity::Error,
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
