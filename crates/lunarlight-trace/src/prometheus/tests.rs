use super::*;
use crate::limits::Limits;
use crate::metric::{Counted, HistogramPoint, NumberPoint, Temporality};
use crate::testing::Rules;

/// The point of `value` told by `attributes`.
fn sum(attributes: &[(&str, Value)], value: Number) -> NumberPoint {
    let told = attributes
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()));
    NumberPoint::of(&Rules::shipped(), Limits::new(), told, 1, 2, value)
}

#[test]
fn a_counter_is_written_with_total_after_its_name_and_its_labels_escaped() {
    let counter = Metric::new(
        "http.server.requests",
        "Requests\nanswered \\ so far",
        "{request}",
        Data::Sum {
            temporality: Temporality::Cumulative,
            monotonic: true,
            points: vec![
                sum(
                    &[
                        ("http.route", Value::from("/a \"b\"\\\n")),
                        ("1st", Value::from(true)),
                    ],
                    Number::Int(3),
                ),
                sum(&[], Number::Double(0.5)),
            ],
        },
    );
    assert_eq!(
        text(&[counter]),
        concat!(
            "# HELP http_server_requests_total Requests\\nanswered \\\\ so far\n",
            "# TYPE http_server_requests_total counter\n",
            "http_server_requests_total{http_route=\"/a \\\"b\\\"\\\\\\n\",_1st=\"true\"} 3\n",
            "http_server_requests_total 0.5\n",
        )
    );
}

#[test]
fn a_sum_already_named_total_and_one_that_may_fall_keep_their_names() {
    let total = Metric::new(
        "jobs_total",
        "",
        "",
        Data::Sum {
            temporality: Temporality::Delta,
            monotonic: true,
            points: vec![sum(&[("n", Value::from(2_i64))], Number::Int(1))],
        },
    );
    let gauge = Metric::new(
        "9queue:depth",
        "",
        "",
        Data::Sum {
            temporality: Temporality::Cumulative,
            monotonic: false,
            points: vec![sum(
                &[("r.a", Value::from(0.25)), ("r_a", Value::from(1e21))],
                Number::Double(f64::NEG_INFINITY),
            )],
        },
    );
    assert_eq!(
        text(&[total, gauge]),
        concat!(
            "# TYPE jobs_total counter\n",
            "jobs_total{n=\"2\"} 1\n",
            "# TYPE _9queue:depth gauge\n",
            "_9queue:depth{r_a=\"0.25;1e+21\"} -Inf\n",
        )
    );
}

#[test]
fn a_histogram_writes_each_bucket_with_every_value_at_most_its_bound() {
    let counted = Counted {
        count: 4,
        sum: 3.25,
        min: Some(0.25),
        max: Some(2.0),
        buckets: vec![1, 2, 1],
    };
    let point = HistogramPoint::of(
        &Rules::shipped(),
        Limits::new(),
        [("route".to_owned(), Value::from("/"))],
        1,
        2,
        vec![0.5, 1.0],
        counted,
    );
    let empty = HistogramPoint::of(
        &Rules::shipped(),
        Limits::new(),
        [],
        1,
        2,
        vec![],
        Counted {
            count: 0,
            sum: f64::NAN,
            min: None,
            max: None,
            buckets: vec![],
        },
    );
    let histogram = Metric::new(
        "took",
        "How long",
        "s",
        Data::Histogram {
            temporality: Temporality::Cumulative,
            points: vec![point, empty],
        },
    );
    assert_eq!(
        text(&[histogram]),
        concat!(
            "# HELP took How long\n",
            "# TYPE took histogram\n",
            "took_bucket{route=\"/\",le=\"0.5\"} 1\n",
            "took_bucket{route=\"/\",le=\"1\"} 3\n",
            "took_bucket{route=\"/\",le=\"+Inf\"} 4\n",
            "took_sum{route=\"/\"} 3.25\n",
            "took_count{route=\"/\"} 4\n",
            "took_bucket{le=\"+Inf\"} 0\n",
            "took_sum NaN\n",
            "took_count 0\n",
        )
    );
    assert_eq!(text(&[]), "");
    assert_eq!(spelled(f64::INFINITY), "+Inf");
}

#[test]
fn a_metric_prometheus_would_refuse_is_left_out() {
    let gauge = |name: &str, attributes: &[(&str, Value)]| {
        Metric::new(
            name,
            "",
            "",
            Data::Sum {
                temporality: Temporality::Cumulative,
                monotonic: false,
                points: vec![sum(attributes, Number::Int(1))],
            },
        )
    };
    let metrics = [
        gauge("", &[]),
        gauge("a.b", &[]),
        gauge("named", &[("__name__", Value::from("x"))]),
        gauge("a_b", &[]),
        gauge("c", &[]),
    ];
    assert_eq!(
        text(&metrics),
        "# TYPE a_b gauge\na_b 1\n# TYPE c gauge\nc 1\n"
    );
}
