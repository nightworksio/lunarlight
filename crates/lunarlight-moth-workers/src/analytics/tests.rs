use lunarlight_redact::Redactor;
use lunarlight_testkit::FakeClock;
use lunarlight_trace::{
    Counted, HistogramPoint, Limits, Metering, NumberPoint, SECONDS_BOUNDS, Temporality,
};

use super::*;

/// A meter of `temporality`, through a redactor of the rules that ship, on
/// a clock that stands still.
fn meter(temporality: Temporality) -> lunarlight_trace::Meter {
    let redactor = Redactor::builder().build().unwrap();
    Metering::new("notes", redactor, temporality).start(FakeClock::default())
}

/// The metric `name` of the delta points `data` makes.
fn metric(name: &str, data: Data) -> Metric {
    Metric::new(name, "", "", data)
}

/// A delta sum of one point of `value`, told by `attributes`.
fn sum(attributes: Vec<(String, Value)>, value: Number) -> Data {
    let redactor = Redactor::builder().build().unwrap();
    let point = NumberPoint::of(&redactor, Limits::default(), attributes, 0, 1, value);
    Data::Sum {
        temporality: Temporality::Delta,
        monotonic: true,
        points: vec![point],
    }
}

/// A delta histogram of one point in buckets of `bounds`, holding one
/// value in its first bucket.
fn histogram(bounds: Vec<f64>) -> Data {
    let redactor = Redactor::builder().build().unwrap();
    let mut buckets = vec![0; bounds.len().saturating_add(1)];
    buckets[0] = 1;
    let counted = Counted {
        count: 1,
        sum: 0.5,
        min: Some(0.5),
        max: Some(0.5),
        buckets,
    };
    let point = HistogramPoint::of(&redactor, Limits::default(), [], 0, 1, bounds, counted);
    Data::Histogram {
        temporality: Temporality::Delta,
        points: vec![point],
    }
}

/// `key` told `value`.
fn told(key: &str, value: impl Into<Value>) -> (String, Value) {
    (key.to_owned(), value.into())
}

#[test]
fn a_delta_meter_s_points_are_written_by_name_attributes_and_values() {
    let meter = meter(Temporality::Delta);
    let requests = meter.counter("http.requests", "Requests.", "{request}");
    requests.add(3, [("route", "/notes/{id}"), ("method", "GET")]);
    let durations = meter.histogram("http.duration", "Durations.", "s", &SECONDS_BOUNDS);
    durations.record(0.2, [("route", "/notes/{id}")]);
    durations.record(20.0, [("route", "/notes/{id}")]);
    let points: Vec<DataPoint> = meter
        .collect()
        .iter()
        .flat_map(|metric| data_points(metric).unwrap())
        .collect();
    assert_eq!(points.len(), 2);
    assert_eq!(points[0].index(), "http.requests");
    assert_eq!(points[0].blobs(), ["method=GET", "route=/notes/{id}"]);
    assert_eq!(points[0].doubles(), [3.0]);
    assert_eq!(points[1].index(), "http.duration");
    assert_eq!(points[1].blobs(), ["route=/notes/{id}"]);
    let mut doubles = vec![2.0, 20.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    doubles.extend([0.0; 7]);
    doubles.push(1.0);
    assert_eq!(points[1].doubles(), doubles);
    assert_eq!(points[1].doubles().len(), 17);
}

#[test]
fn a_cumulative_metric_is_refused() {
    let meter = meter(Temporality::Cumulative);
    meter.counter("c", "", "").add(1, [("k", "v")]);
    meter
        .histogram("h", "", "", &[1.0])
        .record(0.5, [("k", "v")]);
    let refused: Vec<String> = meter
        .collect()
        .iter()
        .map(|metric| data_points(metric).unwrap_err().to_string())
        .collect();
    assert_eq!(
        refused,
        [
            "the metric `c` is not written to Analytics Engine: its points are cumulative, which Analytics Engine would sum",
            "the metric `h` is not written to Analytics Engine: its points are cumulative, which Analytics Engine would sum",
        ]
    );
    assert!(Cumulative.to_string().contains("counts delta points"));
}

#[test]
fn each_kind_of_value_is_written_as_its_blob() {
    let attributes = vec![
        told("text", "a=b"),
        told("yes", true),
        told("int", -7_i64),
        told("half", 0.5),
        told("big", 1e21),
        told("nan", f64::NAN),
        told("up", f64::INFINITY),
        told("down", f64::NEG_INFINITY),
    ];
    let points = data_points(&metric("m", sum(attributes, Number::Double(1.5)))).unwrap();
    assert_eq!(
        points[0].blobs(),
        [
            "big=1e+21",
            "down=-Infinity",
            "half=0.5",
            "int=-7",
            "nan=NaN",
            "text=a=b",
            "up=Infinity",
            "yes=true",
        ]
    );
    assert_eq!(points[0].doubles(), [1.5]);
    let whole = data_points(&metric("m", sum(vec![], Number::Int(i64::MAX)))).unwrap();
    assert_eq!(whole[0].doubles(), [9_223_372_036_854_775_807.0]);
    assert_eq!(whole[0].blobs(), [] as [String; 0]);
}

#[test]
fn a_metric_no_data_point_holds_is_refused_whole() {
    let kind = |metric: &Metric| data_points(metric).unwrap_err().kind();
    assert_eq!(
        kind(&metric(&"n".repeat(97), sum(vec![], Number::Int(1)))),
        "index_too_long"
    );
    assert!(data_points(&metric(&"n".repeat(96), sum(vec![], Number::Int(1)))).is_ok());
    let many: Vec<(String, Value)> = (0..21).map(|at| told(&format!("k{at:02}"), "v")).collect();
    assert_eq!(
        kind(&metric("m", sum(many.clone(), Number::Int(1)))),
        "too_many_blobs"
    );
    assert!(data_points(&metric("m", sum(many[1..].to_vec(), Number::Int(1)))).is_ok());
    assert_eq!(
        kind(&metric("m", sum(vec![told("a=b", "c")], Number::Int(1)))),
        "key"
    );
    // The bounds of the 18 buckets that, with the count and the sum, are
    // the 20 doubles a data point holds.
    let bounds: Vec<f64> = (1..=17).map(f64::from).collect();
    assert!(data_points(&metric("h", histogram(bounds.clone()))).is_ok());
    let past = [bounds, vec![18.0]].concat();
    let refused = data_points(&metric("h", histogram(past))).unwrap_err();
    assert_eq!(
        (refused.kind(), refused.metric()),
        ("too_many_doubles", "h")
    );
    assert!(refused.to_string().contains("more than 17 bounds"));
}

#[test]
fn an_invocation_writes_the_most_points_in_order_and_refuses_the_rest_with_why() {
    // A delta sum of `count` points of 1.
    let counted = |count: usize| {
        let redactor = Redactor::builder().build().unwrap();
        let points = (0..count)
            .map(|_| NumberPoint::of(&redactor, Limits::default(), [], 0, 1, Number::Int(1)))
            .collect();
        Data::Sum {
            temporality: Temporality::Delta,
            monotonic: true,
            points,
        }
    };
    assert_eq!(MOST_POINTS, 250);
    let unwritable = metric(&"n".repeat(97), counted(2));
    let why = data_points(&unwritable).unwrap_err();
    let metrics = [
        metric("first", counted(200)),
        unwritable,
        metric("second", counted(80)),
        metric("third", counted(1)),
    ];
    let written = batch(&metrics);
    assert_eq!(written.points.len(), MOST_POINTS);
    assert_eq!(written.points[199].index(), "first");
    assert_eq!(written.points[200].index(), "second");
    let past = |points: usize, name: &str| Refused {
        points,
        line: format!(
            "lunarlight-moth-workers: {points} points of the metric `{name}` are not written to Analytics Engine: an invocation writes 250 at most"
        ),
    };
    assert_eq!(
        written.refused,
        [
            Refused {
                points: 2,
                line: format!("lunarlight-moth-workers: {why}"),
            },
            past(30, "second"),
            past(1, "third"),
        ]
    );
    assert_eq!(batch(&metrics[..1]).refused, []);
}

#[test]
fn attributes_past_the_bytes_a_data_point_holds_are_refused() {
    let meter = {
        let redactor = Redactor::builder().build().unwrap();
        let limits = Limits::new().value(8_000);
        Metering::new("notes", redactor, Temporality::Delta)
            .limits(limits)
            .start(FakeClock::default())
    };
    let counter = meter.counter("m", "", "");
    let long = "x".repeat(8_000);
    counter.add(1, [("a", long.as_str()), ("b", long.as_str())]);
    assert!(data_points(&meter.collect()[0]).is_ok());
    counter.add(
        1,
        [
            ("a", long.as_str()),
            ("b", long.as_str()),
            ("c", long.as_str()),
        ],
    );
    let refused = data_points(&meter.collect()[0]).unwrap_err();
    assert_eq!(refused.kind(), "blobs_too_long");
    assert!(refused.to_string().contains("16 KiB"));
}

#[test]
fn each_refusal_names_its_metric_and_its_kind() {
    let made: [fn(String) -> Unwritable; 7] = [
        |metric| Unwritable::Cumulative { metric },
        |metric| Unwritable::IndexTooLong { metric },
        |metric| Unwritable::TooManyBlobs { metric },
        |metric| Unwritable::BlobsTooLong { metric },
        |metric| Unwritable::TooManyDoubles { metric },
        |metric| Unwritable::Key { metric },
        |metric| Unwritable::Shape { metric },
    ];
    let kinds: Vec<&str> = made
        .iter()
        .map(|made| {
            let refused = made("m".to_owned());
            assert_eq!(refused.metric(), "m");
            assert!(
                refused
                    .to_string()
                    .starts_with("the metric `m` is not written")
            );
            refused.kind()
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "cumulative",
            "index_too_long",
            "too_many_blobs",
            "blobs_too_long",
            "too_many_doubles",
            "key",
            "shape"
        ]
    );
}
