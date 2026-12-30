use std::time::Duration;

use http::{Request, StatusCode};
use lunarlight_redact::Redactor;
use lunarlight_testkit::{StoppedClock, answered};
use lunarlight_trace::{Data, Metering, Temporality};

use super::*;
use crate::AppOtel;
use crate::testing::at;

/// A handler that takes a quarter of a second, on the application's clock.
async fn slow(clock: Arc<StoppedClock>) -> StatusCode {
    clock.advance(Duration::from_millis(250));
    StatusCode::CREATED
}

#[test]
fn each_request_s_duration_is_recorded_by_its_method_route_and_status() {
    let clock = StoppedClock::at(at(0));
    let meter = Metering::new(
        "notes",
        Redactor::builder().build().unwrap(),
        Temporality::Cumulative,
    )
    .start(clock.clone());
    let app = App::new(clock.clone())
        .metered(&meter, clock.clone())
        .post("/notes/{id}", slow)
        .unwrap();
    let request = |method: &str, uri: &str| {
        Request::builder()
            .method(method)
            .uri(uri)
            .body(Vec::new())
            .unwrap()
    };
    answered(app.answer(request("POST", "/notes/secret-token"))).unwrap();
    answered(app.answer(request("BREW", "/nowhere"))).unwrap();
    let metrics = meter.collect();
    assert_eq!(metrics[0].name(), DURATION);
    assert_eq!(metrics[0].unit(), "s");
    let Data::Histogram { points, .. } = metrics[0].data() else {
        panic!("{DURATION} is no histogram");
    };
    assert_eq!(points[0].bounds(), SECONDS_BOUNDS);
    assert_eq!(points[0].counted().sum, 0.25);
    let told: Vec<(String, String)> = points
        .iter()
        .flat_map(lunarlight_trace::HistogramPoint::attributes)
        .map(|attribute| {
            (
                attribute.key().to_owned(),
                format!("{:?}", attribute.value()),
            )
        })
        .collect();
    assert!(told.iter().any(|(key, _)| key == "http.route"));
    let prometheus = meter.prometheus();
    assert!(prometheus.contains("http_route=\"/notes/{id}\""));
    assert!(prometheus.contains("http_request_method=\"_OTHER\""));
    assert!(prometheus.contains("http_response_status_code=\"201\""));
    assert!(!prometheus.contains("secret-token"));
    assert!(
        Measured {
            duration: meter.histogram(DURATION, "", "", &[]),
            clock: Arc::new(clock),
        }
        .job("sweep", SystemTime::UNIX_EPOCH)
        .is_none()
    );
}

#[test]
fn a_request_that_was_not_answered_is_not_measured() {
    let clock = StoppedClock::at(at(0));
    let meter = Metering::new(
        "notes",
        Redactor::builder().build().unwrap(),
        Temporality::Delta,
    )
    .start(clock.clone());
    let timing = Box::new(Timing {
        duration: meter.histogram(DURATION, "", "s", &SECONDS_BOUNDS),
        began: 0,
        clock: Arc::new(clock),
        method: "GET".to_owned(),
    });
    timing.ended(&Ended::Ran);
    assert_eq!(meter.collect().len(), 0);
}
