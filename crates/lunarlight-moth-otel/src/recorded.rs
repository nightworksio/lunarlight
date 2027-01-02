//! A Moth application's log sent to its collector: each line a record of
//! OpenTelemetry's, in the trace and the span it was written in.

use lunarlight_http::Http;
use lunarlight_log::{Line, Log};
use lunarlight_moth::{App, Hold};
use lunarlight_trace::Logger;

use crate::sending::Sending;

/// The application, handing each line of its log to `logger` and sending
/// what the logger holds through `http` once it has answered: what
/// [`AppOtel::recorded`](crate::AppOtel::recorded) does.
pub(crate) fn recorded<C, K, H>(app: App<C, K>, logger: &Logger, http: H) -> App<C, K>
where
    C: Send + Sync + 'static,
    K: Hold,
    H: Http + Send + 'static,
{
    app.log(Recording(logger.clone()))
        .after(Sending::new(logger.clone(), http))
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
