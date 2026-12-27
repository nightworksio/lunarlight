use super::*;

#[test]
fn each_type_has_the_word_of_its_format() {
    for kind in MetricType::ALL {
        assert_eq!(
            MetricType::written(kind.name(), Format::OpenMetrics),
            Some(kind)
        );
    }
    assert_eq!(MetricType::written("untyped", Format::OpenMetrics), None);
    for (word, kind) in [
        ("counter", Some(MetricType::Counter)),
        ("gauge", Some(MetricType::Gauge)),
        ("histogram", Some(MetricType::Histogram)),
        ("summary", Some(MetricType::Summary)),
        ("untyped", Some(MetricType::Unknown)),
        ("unknown", None),
        ("info", None),
        ("Counter", None),
    ] {
        assert_eq!(MetricType::written(word, Format::Text), kind, "{word}");
    }
}

#[test]
fn a_part_is_of_the_types_that_have_it() {
    use MetricType::{Counter, Gauge, GaugeHistogram, Histogram, Info, Summary};
    for (part, open, text) in [
        (Part::Total, vec![Counter], vec![]),
        (
            Part::Bucket,
            vec![Histogram, GaugeHistogram],
            vec![Histogram],
        ),
        (
            Part::Sum,
            vec![Histogram, Summary],
            vec![Histogram, Summary],
        ),
        (
            Part::Count,
            vec![Histogram, Summary],
            vec![Histogram, Summary],
        ),
        (Part::Created, vec![Counter, Histogram, Summary], vec![]),
        (Part::Info, vec![Info], vec![]),
        (Part::GaugeSum, vec![GaugeHistogram], vec![]),
        (Part::GaugeCount, vec![GaugeHistogram], vec![]),
        (
            Part::Value,
            MetricType::ALL.to_vec(),
            MetricType::ALL.to_vec(),
        ),
    ] {
        let of = |format| {
            MetricType::ALL
                .into_iter()
                .filter(|kind| part.is_of(*kind, format))
                .collect::<Vec<_>>()
        };
        assert_eq!(of(Format::OpenMetrics), open, "{part:?}");
        assert_eq!(of(Format::Text), text, "{part:?}");
    }
    assert!(!Part::SUFFIXED.contains(&Part::Value));
    assert!(Part::SUFFIXED.iter().all(|part| part.suffix().len() > 3));
    assert!(!Part::Sum.is_of(Gauge, Format::OpenMetrics));
}

#[test]
fn a_whole_number_past_a_double_is_the_nearest() {
    let double = |value: Value| Some(value.double());
    assert_eq!(double(Value::from(3)), Some(3.0));
    assert_eq!(double(Value::from(-3_i64)), Some(-3.0));
    assert_eq!(double(Value::from(0.5)), Some(0.5));
    assert_eq!(
        double(Value::from(u64::MAX)),
        Some(18_446_744_073_709_551_616.0)
    );
}

#[test]
fn a_family_is_built_and_answers_what_it_was_given() {
    let exemplar = Exemplar::new(0.5).label("trace_id", "a1").at(1_000);
    let sample = Sample::new(Part::Bucket, 4)
        .label("le", "1.0")
        .at(2_000)
        .exemplar(exemplar.clone());
    let family = Family::new("wait_seconds", MetricType::Histogram)
        .help("Waits.")
        .unit("seconds")
        .sample(sample.clone());
    assert_eq!(family.name(), "wait_seconds");
    assert_eq!(family.metric_type(), MetricType::Histogram);
    assert_eq!(family.described(), Some("Waits."));
    assert_eq!(family.counted_in(), Some("seconds"));
    assert_eq!(family.samples(), std::slice::from_ref(&sample));
    assert_eq!(family.series(&sample), "wait_seconds_bucket");
    assert_eq!(sample.part(), Part::Bucket);
    assert_eq!(sample.labels(), [("le".to_owned(), "1.0".to_owned())]);
    assert_eq!(Some(sample.value()), Some(4.0));
    assert_eq!(sample.measured_at(), Some(2_000));
    assert_eq!(sample.beside(), Some(&exemplar));
    assert_eq!(
        exemplar.labels(),
        [("trace_id".to_owned(), "a1".to_owned())]
    );
    assert_eq!(Some(exemplar.value()), Some(0.5));
    assert_eq!(exemplar.measured_at(), Some(1_000));
    let bare = Family::new("up", MetricType::Gauge);
    assert_eq!((bare.described(), bare.counted_in()), (None, None));
}

#[test]
fn a_sample_began_when_its_own_created_sample_says() {
    let of = |part, value: f64, path: &str| Sample::new(part, value).label("path", path);
    let bucket = of(Part::Bucket, 1.0, "/b").label("le", "1.0");
    let count = of(Part::Count, 1.0, "/a");
    let other = of(Part::Count, 1.0, "/c");
    let family = Family::new("wait", MetricType::Histogram)
        .sample(bucket.clone())
        .sample(count.clone())
        .sample(other.clone())
        .sample(of(Part::Created, 1.5, "/a"))
        .sample(of(Part::Created, 2.5, "/b"));
    assert_eq!(family.began(&count), Some(1_500));
    assert_eq!(family.began(&bucket), Some(2_500));
    assert_eq!(family.began(&other), None);
}

#[test]
fn debug_shows_no_label_s_value_and_no_help() {
    let sample = Sample::new(Part::Value, 1.5)
        .label("user", "hunter2")
        .exemplar(Exemplar::new(2).label("trace_id", "swordfish"));
    let family = Family::new("up", MetricType::Gauge)
        .help("hunter2")
        .sample(sample.clone());
    assert_eq!(
        format!("{sample:?}"),
        "Sample { part: Value, labels: [\"user\"], value: Double(1.5), at: None, exemplar: Some(Exemplar { labels: [\"trace_id\"], value: Whole(2), at: None }) }"
    );
    assert_eq!(
        format!("{family:?}"),
        "Family { name: \"up\", type: Gauge, samples: 1, .. }"
    );
}
