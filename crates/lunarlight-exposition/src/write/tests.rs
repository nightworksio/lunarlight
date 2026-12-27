use super::*;

#[test]
fn each_way_of_writing_has_its_media_type() {
    for (writing, content_type) in [
        (Writing::text(), "text/plain; version=0.0.4; charset=utf-8"),
        (
            Writing::text().utf8(),
            "text/plain; version=1.0.0; charset=utf-8; escaping=allow-utf-8",
        ),
        (
            Writing::open_metrics(),
            "application/openmetrics-text; version=1.0.0; charset=utf-8",
        ),
        (
            Writing::open_metrics().utf8(),
            "application/openmetrics-text; version=1.0.0; charset=utf-8; escaping=allow-utf-8",
        ),
    ] {
        assert_eq!(writing.content_type(), content_type);
        assert_eq!(Format::told_by(content_type), Ok(writing.format));
    }
}

#[test]
fn an_exemplar_is_written_up_to_the_most_its_labels_may_hold() {
    let family = |length: usize| {
        let exemplar = Exemplar::new(1).label("id", "é".repeat(length));
        [Family::new("a", MetricType::Counter)
            .sample(Sample::new(Part::Total, 1).exemplar(exemplar))]
    };
    let writing = Writing::open_metrics();
    assert!(writing.write(&family(126)).contains(" # {id="));
    assert!(!writing.write(&family(127)).contains(" # {"));
}

#[test]
fn a_counter_whose_name_has_its_suffix_is_given_no_other() {
    let family =
        [Family::new("jobs_total", MetricType::Counter).sample(Sample::new(Part::Total, 3))];
    assert_eq!(
        Writing::text().write(&family),
        "# TYPE jobs_total counter\njobs_total 3\n"
    );
}

#[test]
fn a_name_is_quoted_only_where_it_needs_it() {
    let family = [Family::new("a", MetricType::Gauge).sample(Sample::new(Part::Value, 1))];
    assert_eq!(
        Writing::text().utf8().write(&family),
        "# TYPE a gauge\na 1\n"
    );
}

#[test]
fn the_value_of_an_info_is_written_under_its_suffix() {
    for name in ["build", "build_info"] {
        let family = [Family::new(name, MetricType::Info).sample(Sample::new(Part::Value, 1))];
        assert_eq!(
            Writing::open_metrics().write(&family),
            "# TYPE build info\nbuild_info 1\n# EOF\n"
        );
    }
}

#[test]
fn names_written_alike_are_one_label() {
    let sample = Sample::new(Part::Value, 1)
        .label("a.b", "1")
        .label("c", "2")
        .label("a_b", "3");
    let family = [Family::new("m.n", MetricType::Gauge).sample(sample)];
    assert_eq!(
        Writing::text().write(&family),
        "# TYPE m_n gauge\nm_n{a_b=\"1;3\",c=\"2\"} 1\n"
    );
    assert_eq!(
        Writing::text().utf8().write(&family),
        "# TYPE \"m.n\" gauge\n{\"m.n\",\"a.b\"=\"1\",c=\"2\",a_b=\"3\"} 1\n"
    );
}

#[test]
fn a_whole_number_is_written_to_its_last_digit() {
    let family = [Family::new("a", MetricType::Gauge)
        .sample(Sample::new(Part::Value, u64::MAX))
        .sample(Sample::new(Part::Value, 9_007_199_254_740_993_i64))
        .sample(Sample::new(Part::Value, 1e21))
        .sample(Sample::new(Part::Value, f64::NEG_INFINITY))];
    assert_eq!(
        Writing::text().write(&family),
        "# TYPE a gauge\na 18446744073709551615\na 9007199254740993\na 1e+21\na -Inf\n"
    );
}
