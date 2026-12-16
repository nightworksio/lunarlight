//! A meter's metrics as Prometheus' text, answered to a scrape past a
//! guard the application chooses.

use http::StatusCode;
use http::header::{CACHE_CONTROL, CONTENT_TYPE, HeaderValue};
use lunarlight_moth::{App, Extract, Hold, Response, RouteError};
use lunarlight_trace::Meter;
use lunarlight_trace::prometheus::CONTENT_TYPE as PROMETHEUS;

/// An application whose meter a Prometheus server scrapes.
///
/// It is a trait of its own, as [`Metered`](crate::Metered) is, so that
/// the core names no feature crate; it is over the application's context,
/// `C`, as the guard is an extractor of it.
pub trait Scraped<C>: Sized {
    /// The application, with a `GET` of `template` that answers every
    /// metric of `meter` as Prometheus' text exposition, version 0.0.4, to
    /// a request the guard `G` lets past: `200`, of the type a scrape asks
    /// for, which no cache keeps, as a scrape asks what is counted now.
    /// `/metrics` is the usual path.
    ///
    /// `G` is an extractor the application chooses, such as a bearer token
    /// of its scraper's, and a request it refuses is answered with its
    /// refusal and reads nothing: the metrics name the application's
    /// routes and how much each is asked, so there is no form of this
    /// route without a guard, as there is none of doctor's report. A
    /// scraper that is let in by where it is, such as an orchestrator on a
    /// network of its own, is a guard of the application's that says so.
    ///
    /// The text is counted from when the meter started, whatever its
    /// temporality, so a scrape takes nothing from an export to a
    /// collector and starts no interval of a meter whose points are delta.
    /// Each attribute passed through the meter's redactor as it was
    /// recorded.
    ///
    /// # Errors
    ///
    /// As `App::route` says.
    fn prometheus<G>(self, template: &str, meter: &Meter) -> Result<Self, RouteError>
    where
        G: Extract<C> + 'static;
}

impl<C: Send + Sync + 'static, K: Hold> Scraped<C> for App<C, K> {
    fn prometheus<G>(self, template: &str, meter: &Meter) -> Result<Self, RouteError>
    where
        G: Extract<C> + 'static,
    {
        let meter = meter.clone();
        self.get(template, move |_: G| {
            let text = meter.prometheus();
            async move { scraped(text) }
        })
    }
}

/// A scrape's answer: `text`, as Prometheus' text, which no cache keeps.
fn scraped(text: String) -> Response {
    let mut response = Response::new(text.into_bytes());
    *response.status_mut() = StatusCode::OK;
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(PROMETHEUS));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[cfg(test)]
mod tests;
