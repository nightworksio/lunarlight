//! A Moth application measured: how long each request took, in a
//! histogram of a meter's, told by what HTTP's semantic conventions tell
//! it by.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use http::Method;
use http::request::Parts;
use lunarlight_clock::Clock;
use lunarlight_moth::{App, Ended, Hold, RequestId, Watch, Watching};
use lunarlight_trace::{Histogram, Meter, SECONDS_BOUNDS, Value};

/// The histogram each request's duration is recorded in, as HTTP's
/// semantic conventions name it.
pub const DURATION: &str = "http.server.request.duration";

/// The methods HTTP's semantic conventions name; a request of any other is
/// told as `_OTHER`, so that a client cannot fill a meter with sets of its
/// own.
const KNOWN: [Method; 9] = [
    Method::CONNECT,
    Method::DELETE,
    Method::GET,
    Method::HEAD,
    Method::OPTIONS,
    Method::PATCH,
    Method::POST,
    Method::PUT,
    Method::TRACE,
];

/// An application measured by a [`Meter`].
pub trait Metered {
    /// The application, recording how long each request it answers took,
    /// from its beginning to its answer, read on `clock`, the host's, in
    /// seconds in the histogram [`DURATION`] of `meter`, whose buckets are
    /// those the semantic conventions give it. Each is told by its method,
    /// its route's template where a route answered it, and its status;
    /// never by its path, whose values may be a credential no rule knows.
    #[must_use]
    fn metered(self, meter: &Meter, clock: impl Clock + Send + 'static) -> Self;
}

impl<C: Send + Sync + 'static, K: Hold> Metered for App<C, K> {
    fn metered(self, meter: &Meter, clock: impl Clock + Send + 'static) -> Self {
        let duration = meter.histogram(
            DURATION,
            "Duration of HTTP server requests.",
            "s",
            &SECONDS_BOUNDS,
        );
        self.watch(Measured {
            duration,
            clock: Arc::new(clock),
        })
    }
}

/// What measures each request.
struct Measured {
    duration: Histogram,
    clock: Arc<dyn Clock + Send>,
}

/// A request's duration, from when it began to when it was answered; a job
/// is measured by none.
impl Watch for Measured {
    fn request(&self, request: &mut Parts, _: Option<&RequestId>) -> Option<Box<dyn Watching>> {
        let method = if KNOWN.contains(&request.method) {
            request.method.as_str()
        } else {
            "_OTHER"
        };
        Some(Box::new(Timing {
            duration: self.duration.clone(),
            began: self.clock.now().as_nanosecond(),
            clock: Arc::clone(&self.clock),
            method: method.to_owned(),
        }))
    }

    fn job(&self, _: &str, _: SystemTime) -> Option<Box<dyn Watching>> {
        None
    }
}

/// A request being measured, until it is answered.
struct Timing {
    duration: Histogram,
    /// When it began, in nanoseconds since the Unix epoch.
    began: i128,
    clock: Arc<dyn Clock + Send>,
    method: String,
}

impl Watching for Timing {
    fn ended(self: Box<Self>, ended: &Ended<'_>) {
        let Ended::Answered { status, route } = ended else {
            return;
        };
        // A clock set back while it was answered measures it as taking
        // no time.
        let took = self.clock.now().as_nanosecond().saturating_sub(self.began);
        let seconds = Duration::from_nanos(u64::try_from(took).unwrap_or_default()).as_secs_f64();
        let mut attributes: Vec<(&str, Value)> = vec![
            ("http.request.method", Value::from(self.method.as_str())),
            (
                "http.response.status_code",
                Value::from(i64::from(status.as_u16())),
            ),
        ];
        if let Some(route) = route {
            attributes.push(("http.route", Value::from(route.as_str())));
        }
        self.duration.record(seconds, attributes);
    }
}

#[cfg(test)]
mod tests;
