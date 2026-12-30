use lunarlight_secret::REDACTED;
use lunarlight_testkit::StoppedClock;

use super::*;
use crate::testing::{Rules, at};

/// A meter whose points count as `temporality` says, on a clock at
/// [`at`]`(0)`, and the clock.
fn meter(temporality: Temporality) -> (Meter, StoppedClock) {
    let clock = StoppedClock::at(at(0));
    let meter = Metering::new("notes", Rules::shipped(), temporality).start(clock.clone());
    (meter, clock)
}

/// Nanoseconds since the Unix epoch at [`at`]`(seconds)`.
fn nanos_at(seconds: i64) -> u64 {
    u64::try_from(at(seconds).as_nanosecond()).unwrap()
}

/// A point of a sum: its attributes' keys and values, its start, its time
/// and its value.
type Summed = (Vec<(String, Value)>, u64, u64, Number);

/// The points of `metric`'s sum.
fn sums(metric: &Metric) -> Vec<Summed> {
    let Data::Sum { points, .. } = metric.data() else {
        panic!("{} is no sum", metric.name());
    };
    points
        .iter()
        .map(|point| {
            let attributes = point
                .attributes()
                .iter()
                .map(|attribute| (attribute.key().to_owned(), attribute.value().clone()))
                .collect();
            (attributes, point.start(), point.time(), point.value())
        })
        .collect()
}

#[test]
fn each_temporality_is_the_number_otlp_writes() {
    assert_eq!(Temporality::ALL.map(Temporality::number), [1, 2]);
    assert_eq!(
        Temporality::ALL.map(Temporality::name),
        ["delta", "cumulative"]
    );
}

#[test]
fn a_cumulative_counter_counts_each_set_from_when_the_meter_started() {
    let (meter, clock) = meter(Temporality::Cumulative);
    assert_eq!(meter.temporality(), Temporality::Cumulative);
    let requests = meter.counter("http.server.requests", "Requests answered", "{request}");
    requests.add(
        1,
        [("http.route", "/notes"), ("http.request.method", "GET")],
    );
    requests.add(
        2,
        [("http.request.method", "GET"), ("http.route", "/notes")],
    );
    meter
        .counter("http.server.requests", "another", "s")
        .add(1, [("http.route", "/")]);
    clock.set(at(10));
    let metrics = meter.collect();
    assert_eq!(metrics.len(), 1);
    let metric = &metrics[0];
    assert_eq!(
        (metric.name(), metric.description(), metric.unit()),
        ("http.server.requests", "Requests answered", "{request}")
    );
    let Data::Sum {
        temporality,
        monotonic,
        ..
    } = metric.data()
    else {
        panic!("a counter is a sum");
    };
    assert_eq!((*temporality, *monotonic), (Temporality::Cumulative, true));
    let route = |route: &str| {
        vec![
            ("http.request.method".to_owned(), Value::from("GET")),
            ("http.route".to_owned(), Value::from(route)),
        ]
    };
    assert_eq!(
        sums(metric),
        [
            (route("/notes"), nanos_at(0), nanos_at(10), Number::Int(3)),
            (
                vec![("http.route".to_owned(), Value::from("/"))],
                nanos_at(0),
                nanos_at(10),
                Number::Int(1)
            ),
        ]
    );
    clock.set(at(20));
    let again = meter.collect();
    assert_eq!(sums(&again[0])[0].3, Number::Int(3));
    assert_eq!(sums(&again[0])[0].1, nanos_at(0));
}

#[test]
fn a_delta_counter_counts_what_came_since_it_was_last_read() {
    let (meter, clock) = meter(Temporality::Delta);
    let requests = meter.counter("requests", "", "");
    requests.add(2, [("a", "1")]);
    requests.add(5, [("a", "2")]);
    clock.set(at(10));
    let first = meter.collect();
    let first = sums(&first[0]);
    assert_eq!(
        first
            .iter()
            .map(|point| (point.1, point.2, point.3))
            .collect::<Vec<_>>(),
        [
            (nanos_at(0), nanos_at(10), Number::Int(2)),
            (nanos_at(0), nanos_at(10), Number::Int(5)),
        ]
    );
    requests.add(1, [("a", "1")]);
    clock.set(at(15));
    let second = meter.collect();
    assert_eq!(
        sums(&second[0])
            .iter()
            .map(|point| (point.1, point.2, point.3))
            .collect::<Vec<_>>(),
        [(nanos_at(10), nanos_at(15), Number::Int(1))]
    );
    clock.set(at(20));
    assert_eq!(meter.collect(), Vec::new());
    let whole = meter.cumulative();
    assert_eq!(
        sums(&whole[0])
            .iter()
            .map(|point| (point.1, point.2, point.3))
            .collect::<Vec<_>>(),
        [
            (nanos_at(0), nanos_at(20), Number::Int(3)),
            (nanos_at(0), nanos_at(20), Number::Int(5)),
        ]
    );
}

#[test]
fn a_histogram_counts_each_value_in_the_bucket_whose_bound_it_is_at_most() {
    let (meter, clock) = meter(Temporality::Cumulative);
    let took = meter.histogram("took", "How long", "s", &[1.0, f64::NAN, 0.5, 1.0, 2.0]);
    for value in [0.25, 0.5, 0.75, 2.0, 3.0, f64::NAN, f64::INFINITY] {
        took.record(value, [("route", "/")]);
    }
    clock.set(at(1));
    let metrics = meter.collect();
    let Data::Histogram {
        temporality,
        points,
    } = metrics[0].data()
    else {
        panic!("a histogram");
    };
    assert_eq!(*temporality, Temporality::Cumulative);
    let point = &points[0];
    assert_eq!(point.bounds(), [0.5, 1.0, 2.0]);
    assert_eq!(
        point.counted(),
        &Counted {
            count: 5,
            sum: 6.5,
            min: Some(0.25),
            max: Some(3.0),
            buckets: vec![2, 1, 1, 1],
        }
    );
    assert_eq!((point.start(), point.time()), (nanos_at(0), nanos_at(1)));
    assert_eq!(point.attributes()[0].key(), "route");
    let same = meter.histogram("took", "", "", &[9.0]);
    same.record(9.0, [("route", "/")]);
    let Data::Histogram { points, .. } = meter.collect()[0].data().clone() else {
        panic!("a histogram");
    };
    assert_eq!(points[0].bounds(), [0.5, 1.0, 2.0]);
    assert_eq!(points[0].counted().buckets, [2, 1, 1, 2]);
}

#[test]
fn a_delta_histogram_counts_what_came_since_it_was_last_read() {
    let (meter, clock) = meter(Temporality::Delta);
    let took = meter.histogram("took", "", "s", &SECONDS_BOUNDS);
    took.record(0.2, [("route", "/")]);
    clock.set(at(1));
    assert_eq!(meter.collect()[0].points(), 1);
    took.record(0.3, [("route", "/")]);
    clock.set(at(2));
    let Data::Histogram { points, .. } = meter.collect()[0].data().clone() else {
        panic!("a histogram");
    };
    assert_eq!(points[0].counted().count, 1);
    assert_eq!(points[0].counted().sum, 0.3);
    assert_eq!(points[0].start(), nanos_at(1));
    let Data::Histogram { points, .. } = meter.cumulative()[0].data().clone() else {
        panic!("a histogram");
    };
    assert_eq!(points[0].counted().count, 2);
}

#[test]
fn a_set_past_the_most_a_metric_keeps_is_counted_as_overflowed() {
    let clock = StoppedClock::at(at(0));
    let meter = Metering::new("notes", Rules::shipped(), Temporality::Cumulative)
        .limits(Limits::new().series(3))
        .start(clock);
    let paths = meter.counter("paths", "", "");
    for path in ["/a", "/b", "/c", "/d", "/a"] {
        paths.add(1, [("path", path)]);
    }
    let points = sums(&meter.collect()[0]);
    let told: Vec<(Vec<(String, Value)>, Number)> =
        points.into_iter().map(|point| (point.0, point.3)).collect();
    assert_eq!(
        told,
        [
            (vec![("path".to_owned(), Value::from("/a"))], Number::Int(2)),
            (vec![("path".to_owned(), Value::from("/b"))], Number::Int(1)),
            (
                vec![(OVERFLOW.to_owned(), Value::Bool(true))],
                Number::Int(2)
            ),
        ]
    );
}

#[test]
fn every_attribute_of_a_point_passes_through_the_redactor() {
    let (meter, _) = meter(Temporality::Cumulative);
    meter
        .counter("logins", "", "")
        .add(1, [("password", "swordfish")]);
    let points = sums(&meter.collect()[0]);
    assert_eq!(points[0].0[0].1, Value::Text(REDACTED.to_owned()));
}

#[test]
fn a_point_is_made_of_its_parts_through_a_redactor() {
    let scrub = Rules::shipped();
    let point = NumberPoint::of(
        &scrub,
        Limits::new(),
        [("token".to_owned(), Value::from("t"))],
        1,
        2,
        Number::Double(0.5),
    );
    assert_eq!(
        point.attributes()[0].value(),
        &Value::Text(REDACTED.to_owned())
    );
    assert_eq!(
        (point.start(), point.time(), point.value()),
        (1, 2, Number::Double(0.5))
    );
    let counted = Counted {
        count: 1,
        sum: 3.0,
        min: Some(3.0),
        max: Some(3.0),
        buckets: vec![0, 1, 0, 0],
    };
    let histogram = HistogramPoint::of(&scrub, Limits::new(), [], 1, 2, vec![1.0, 5.0], counted);
    assert_eq!(histogram.counted().buckets, [0, 1, 0]);
    let metric = Metric::new(
        "took",
        "",
        "s",
        Data::Histogram {
            temporality: Temporality::Delta,
            points: vec![histogram],
        },
    );
    assert_eq!(metric.points(), 1);
}

#[test]
fn a_meter_and_its_instruments_show_their_names_alone() {
    let metering = Metering::new("notes", Rules::shipped(), Temporality::Delta);
    assert_eq!(
        format!("{metering:?}"),
        format!(
            "Metering {{ service: \"notes\", temporality: Delta, scope: {:?}, limits: {:?}, .. }}",
            crate::otlp::Scope::default(),
            Limits::new()
        )
    );
    let (meter, _) = meter(Temporality::Delta);
    let counter = meter.counter("a", "", "");
    let histogram = meter.histogram("b", "", "", &[]);
    assert_eq!(format!("{counter:?}"), r#"Counter("a")"#);
    assert_eq!(format!("{histogram:?}"), r#"Histogram("b")"#);
    assert_eq!(
        format!("{meter:?}"),
        format!(
            "Meter {{ temporality: Delta, instruments: 2, counts: {:?}, .. }}",
            Counts::default()
        )
    );
    histogram.record(1.0, [("k", "v")]);
    let Data::Histogram { points, .. } = meter.collect()[0].data().clone() else {
        panic!("a histogram");
    };
    assert_eq!(points[0].counted().buckets, [1]);
    let _ = counter.clone();
    let _ = histogram.clone();
}

#[test]
fn an_instrument_asked_for_by_the_name_of_another_kind_counts_into_neither() {
    let (meter, clock) = meter(Temporality::Cumulative);
    let requests = meter.counter("requests", "", "");
    let took = meter.histogram("took", "", "s", &[1.0]);
    requests.add(2, [("k", "v")]);
    took.record(0.5, [("k", "v")]);
    meter
        .histogram("requests", "", "s", &[1.0])
        .record(0.5, [("k", "v")]);
    meter.counter("took", "", "").add(7, [("k", "v")]);
    clock.set(at(1));
    let metrics = meter.collect();
    assert_eq!(metrics.len(), 2);
    assert_eq!(
        sums(&metrics[0]),
        [(
            vec![("k".to_owned(), Value::from("v"))],
            nanos_at(0),
            nanos_at(1),
            Number::Int(2)
        )]
    );
    let Data::Histogram { points, .. } = metrics[1].data() else {
        panic!("a histogram");
    };
    assert_eq!(points[0].counted().count, 1);
}

/// A handle is made of an instrument its meter holds, so one of a name the
/// meter holds none of is made here alone: it changes nothing.
#[test]
fn a_handle_of_a_name_its_meter_holds_no_instrument_of_counts_nothing() {
    let (meter, clock) = meter(Temporality::Cumulative);
    let requests = meter.counter("requests", "", "");
    let stray = || Handle {
        meter: Arc::clone(&meter.0),
        name: "nowhere".to_owned(),
    };
    Counter(stray()).add(2, [("k", "v")]);
    Histogram(stray()).record(0.5, [("k", "v")]);
    requests.add(1, [("k", "v")]);
    clock.set(at(1));
    let metrics = meter.collect();
    assert_eq!(metrics.len(), 1);
    assert_eq!(
        sums(&metrics[0]),
        [(
            vec![("k".to_owned(), Value::from("v"))],
            nanos_at(0),
            nanos_at(1),
            Number::Int(1)
        )]
    );
}

/// The collector a meter's points are sent to, answering `answer`.
fn collector(answer: lunarlight_http::Response) -> lunarlight_testkit::ScriptedHttp {
    lunarlight_testkit::ScriptedHttp::default().answering(
        lunarlight_http::Method::Post,
        crate::testing::COLLECTOR,
        answer,
    )
}

#[test]
fn a_meter_sends_its_points_as_otlp_metrics_in_json() {
    let (meter, clock) = meter(Temporality::Cumulative);
    let endpoint = Endpoint::json(crate::testing::COLLECTOR);
    assert!(meter.take(&endpoint).is_none());
    let requests = meter.counter("http.server.requests", "Requests answered", "{request}");
    requests.add(2, [("http.route", "/notes/{id}")]);
    let took = meter.histogram("took", "", "s", &[0.5]);
    took.record(0.25, [("route", Value::from(true))]);
    clock.advance(std::time::Duration::from_secs(1));
    let took = lunarlight_http::Response::new(200, lunarlight_http::Headers::new(), "{}");
    let collector = collector(took);
    let sent = lunarlight_testkit::answered(meter.flush(&endpoint, &collector)).unwrap();
    assert_eq!(sent, Ok(2));
    assert_eq!(meter.counts().sent, 2);
    collector.finish().unwrap();
    let body = String::from_utf8(collector.sent()[0].body.clone()).unwrap();
    let start = nanos_at(0);
    let time = nanos_at(1);
    assert_eq!(
        body,
        format!(
            concat!(
                r#"{{"resourceMetrics":[{{"resource":{{"attributes":[{{"key":"service.name","value":{{"stringValue":"notes"}}}}]}},"#,
                r#""scopeMetrics":[{{"scope":{{"name":"lunarlight-trace"}},"metrics":["#,
                r#"{{"name":"http.server.requests","description":"Requests answered","unit":"{{request}}","sum":{{"dataPoints":["#,
                r#"{{"startTimeUnixNano":"{start}","timeUnixNano":"{time}","asInt":"2","attributes":[{{"key":"http.route","value":{{"stringValue":"/notes/{{id}}"}}}}]}}],"#,
                r#""aggregationTemporality":2,"isMonotonic":true}}}},"#,
                r#"{{"name":"took","unit":"s","histogram":{{"dataPoints":["#,
                r#"{{"startTimeUnixNano":"{start}","timeUnixNano":"{time}","count":"1","sum":0.25,"bucketCounts":["1","0"],"explicitBounds":[0.5],"#,
                r#""attributes":[{{"key":"route","value":{{"boolValue":true}}}}],"min":0.25,"max":0.25}}],"aggregationTemporality":2}}}}"#,
                r#"]}}]}}]}}"#,
            ),
            start = start,
            time = time,
        )
    );
}

#[test]
fn what_a_collector_refuses_or_a_cut_send_loses_is_counted_as_failed() {
    let (meter, _) = meter(Temporality::Delta);
    let endpoint = Endpoint::json(crate::testing::COLLECTOR);
    meter
        .counter("c", "", "")
        .add(1, Vec::<(String, Value)>::new());
    let refused = lunarlight_http::Response::new(503, lunarlight_http::Headers::new(), "");
    let failed = lunarlight_testkit::answered(meter.flush(&endpoint, &collector(refused)))
        .unwrap()
        .unwrap_err();
    assert!(failed.may_pass());
    assert_eq!(failed.signal(), Signal::Metrics);
    assert_eq!(meter.counts().failed, 1);
    // A delta point taken is not read again.
    assert!(meter.take(&endpoint).is_none());
    meter
        .counter("c", "", "")
        .add(1, Vec::<(String, Value)>::new());
    let http = lunarlight_testkit::ScriptedHttp::default()
        .silent(lunarlight_http::Method::Post, crate::testing::COLLECTOR);
    let mut flushing = Box::pin(meter.flush(&endpoint, &http));
    assert!(lunarlight_testkit::poll_once(flushing.as_mut()).is_pending());
    drop(flushing);
    http.finish().unwrap();
    assert_eq!(meter.counts().failed, 2);
    assert_eq!(meter.counts().ended, 2);
    assert!(format!("{meter:?}").contains("counts"));
}

#[test]
fn a_histogram_past_its_most_sets_counts_a_new_one_as_overflowed() {
    let meter = Metering::new("notes", Rules::shipped(), Temporality::Cumulative)
        .limits(Limits::new().series(2))
        .start(StoppedClock::at(at(0)));
    let took = meter.histogram("took", "", "s", &[1.0]);
    for path in ["/a", "/b", "/a"] {
        took.record(0.5, [("path", path)]);
    }
    let Data::Histogram { points, .. } = meter.collect()[0].data().clone() else {
        panic!("a histogram");
    };
    let told: Vec<(String, u64)> = points
        .iter()
        .map(|point| {
            (
                point.attributes()[0].key().to_owned(),
                point.counted().count,
            )
        })
        .collect();
    assert_eq!(told, [("path".to_owned(), 2), (OVERFLOW.to_owned(), 1)]);
}

#[test]
fn a_flush_of_a_meter_that_read_nothing_sends_nothing() {
    let (meter, _) = meter(Temporality::Delta);
    let http = lunarlight_testkit::ScriptedHttp::default();
    let endpoint = Endpoint::json(crate::testing::COLLECTOR);
    assert_eq!(
        lunarlight_testkit::answered(meter.flush(&endpoint, &http)).unwrap(),
        Ok(0)
    );
    http.finish().unwrap();
}

#[test]
fn a_number_is_the_double_nearest_it() {
    assert_eq!(Number::Int(3).as_f64().to_bits(), 3.0_f64.to_bits());
    assert_eq!(Number::Int(-3).as_f64().to_bits(), (-3.0_f64).to_bits());
    // 2^53 + 1 lies halfway between two doubles, and rounds to the even.
    assert_eq!(
        Number::Int(9_007_199_254_740_993).as_f64(),
        9_007_199_254_740_992.0
    );
    assert_eq!(Number::Int(i64::MAX).as_f64(), 9_223_372_036_854_775_808.0);
    assert_eq!(Number::Double(0.5).as_f64().to_bits(), 0.5_f64.to_bits());
    assert!(Number::Double(f64::NAN).as_f64().is_nan());
}

#[test]
fn a_histogram_s_counts_are_the_doubles_nearest_them() {
    let counted = Counted {
        count: 9_007_199_254_740_993,
        sum: 0.0,
        min: None,
        max: None,
        buckets: vec![3, u64::MAX],
    };
    assert_eq!(counted.count_as_f64(), 9_007_199_254_740_992.0);
    assert_eq!(
        counted.buckets_as_f64().collect::<Vec<_>>(),
        [3.0, 18_446_744_073_709_551_616.0]
    );
}

#[test]
fn data_of_each_kind_is_read_by_its_own_reader() {
    let read = |data: &Data| {
        data.read(
            |temporality, monotonic, points| {
                format!("sum {temporality:?} {monotonic} {}", points.len())
            },
            |temporality, points| format!("histogram {temporality:?} {}", points.len()),
        )
    };
    let sum = Data::Sum {
        temporality: Temporality::Delta,
        monotonic: true,
        points: Vec::new(),
    };
    assert_eq!(read(&sum), "sum Delta true 0");
    let sum = Data::Sum {
        temporality: Temporality::Cumulative,
        monotonic: false,
        points: Vec::new(),
    };
    assert_eq!(read(&sum), "sum Cumulative false 0");
    let histogram = Data::Histogram {
        temporality: Temporality::Cumulative,
        points: Vec::new(),
    };
    assert_eq!(read(&histogram), "histogram Cumulative 0");
}
