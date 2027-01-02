//! A meter's metrics as Prometheus' text, answered to a scrape past a
//! guard the application chooses.

use http::StatusCode;
use http::header::{CACHE_CONTROL, CONTENT_TYPE, HeaderValue};
use lunarlight_moth::{App, Extract, Hold, Response, RouteError};
use lunarlight_trace::Meter;
use lunarlight_trace::prometheus::CONTENT_TYPE as PROMETHEUS;

/// The application, with a `GET` of `template` that answers every metric of
/// `meter` as Prometheus' text to a request the guard `G` lets past: what
/// [`AppOtel::prometheus`](crate::AppOtel::prometheus) does.
///
/// # Errors
///
/// As `App::route` says.
pub(crate) fn prometheus<C, K, G>(
    app: App<C, K>,
    template: &str,
    meter: &Meter,
) -> Result<App<C, K>, RouteError>
where
    C: Send + Sync + 'static,
    K: Hold,
    G: Extract<C> + 'static,
{
    let meter = meter.clone();
    app.get(template, move |_: G| {
        let text = meter.prometheus();
        async move { scraped(text) }
    })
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
