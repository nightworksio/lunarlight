//! A Moth application's log sent to its collector: each line a record of
//! OpenTelemetry's, in the trace and the span it was written in.

use lunarlight_http::Http;
use lunarlight_moth::{App, Hold, Line, Log};
use lunarlight_trace::Logger;

use crate::sending::Sending;

/// An application whose log a [`Logger`] records.
pub trait Recorded {
    /// The application, handing each line of its log to `logger` beside the
    /// sinks it has, and sending what the logger holds through `http` once
    /// it has answered, as [`Traced::traced`](crate::Traced::traced) sends
    /// a tracer's spans.
    ///
    /// A record says what the line does: its text as the body, its level as
    /// the severity, its request's id and its fields as attributes, and the
    /// trace and the span it was written in, where the application is traced
    /// too, so that a backend shows a request's lines beside its spans.
    ///
    /// A line waits for no collector. It is kept in the logger's queue of a
    /// bounded length, and lost where that is full or its collector did not
    /// take it, each counted in the logger's counts. So an application that
    /// must not lose a line writes it to its host's own log as well.
    #[must_use]
    fn recorded<H: Http + Send + 'static>(self, logger: &Logger, http: H) -> Self;
}

impl<C: Send + Sync + 'static, K: Hold> Recorded for App<C, K> {
    fn recorded<H: Http + Send + 'static>(self, logger: &Logger, http: H) -> Self {
        self.log(Recording(logger.clone()))
            .after(Sending::new(logger.clone(), http))
    }
}

/// A logger as a sink of an application's lines.
struct Recording(Logger);

impl Log for Recording {
    fn write(&self, line: &Line) {
        let severity = line.level().severity();
        self.0
            .emit(severity, line.text(), line.attributes(), line.trace());
    }
}

#[cfg(test)]
mod tests;
