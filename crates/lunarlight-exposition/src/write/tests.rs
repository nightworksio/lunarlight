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
    assert!(writing.write(&family(126)).unwrap().contains(" # {id="));
    assert!(!writing.write(&family(127)).unwrap().contains(" # {"));
}

#[test]
fn a_counter_whose_name_has_its_suffix_is_given_no_other() {
    let family =
        [Family::new("jobs_total", MetricType::Counter).sample(Sample::new(Part::Total, 3))];
    assert_eq!(
        Writing::text().write(&family).unwrap(),
        "# TYPE jobs_total counter\njobs_total 3\n"
    );
}

#[test]
fn a_name_is_quoted_only_where_it_needs_it() {
    let family = [Family::new("a", MetricType::Gauge).sample(Sample::new(Part::Value, 1))];
    assert_eq!(
        Writing::text().utf8().write(&family).unwrap(),
        "# TYPE a gauge\na 1\n"
    );
}

#[test]
fn the_value_of_an_info_is_written_under_its_suffix() {
    for name in ["build", "build_info"] {
        let family = [Family::new(name, MetricType::Info).sample(Sample::new(Part::Value, 1))];
        assert_eq!(
            Writing::open_metrics().write(&family).unwrap(),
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
        Writing::text().write(&family).unwrap(),
        "# TYPE m_n gauge\nm_n{a_b=\"1;3\",c=\"2\"} 1\n"
    );
    assert_eq!(
        Writing::text().utf8().write(&family).unwrap(),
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
        Writing::text().write(&family).unwrap(),
        "# TYPE a gauge\na 18446744073709551615\na 9007199254740993\na 1e+21\na -Inf\n"
    );
}

/// What `writing` answers for `families`: the kind and the place of the
/// family it refuses.
fn refused(writing: Writing, families: &[Family]) -> (WriteKind, usize) {
    let error = writing.write(families).unwrap_err();
    (error.reason(), error.family())
}

#[test]
fn a_family_with_no_name_is_refused_in_either_format() {
    let gauge = Family::new("a", MetricType::Gauge).sample(Sample::new(Part::Value, 1));
    let nameless = Family::new("", MetricType::Gauge).sample(Sample::new(Part::Value, 1));
    let families = [gauge, nameless];
    for writing in [
        Writing::text(),
        Writing::text().utf8(),
        Writing::open_metrics(),
        Writing::open_metrics().utf8(),
    ] {
        assert_eq!(refused(writing, &families), (WriteKind::EmptyName, 1));
    }
    for (name, kind) in [("_total", MetricType::Counter), ("_info", MetricType::Info)] {
        let family = [Family::new(name, kind)];
        assert_eq!(
            refused(Writing::open_metrics(), &family),
            (WriteKind::EmptyName, 0)
        );
        assert!(Writing::text().write(&family).is_ok());
    }
}

#[test]
fn a_label_written_as_the_metric_s_name_is_refused() {
    for label in ["__name__", "__name.."] {
        let family = [Family::new("a", MetricType::Gauge)
            .sample(Sample::new(Part::Value, 1).label(label, "b"))];
        assert_eq!(refused(Writing::text(), &family), (WriteKind::NameLabel, 0));
    }
    let family = [Family::new("a", MetricType::Gauge)
        .sample(Sample::new(Part::Value, 1).label("__name..", "b"))];
    assert_eq!(
        Writing::text().utf8().write(&family).unwrap(),
        "# TYPE a gauge\na{\"__name..\"=\"b\"} 1\n"
    );
}

#[test]
fn a_label_with_no_name_is_refused() {
    let family = [Family::new("a", MetricType::Gauge)
        .sample(Sample::new(Part::Value, 1).label("b", "1"))
        .sample(Sample::new(Part::Value, 2).label("", "2"))];
    for writing in [Writing::text(), Writing::open_metrics().utf8()] {
        assert_eq!(refused(writing, &family), (WriteKind::EmptyLabel, 0));
    }
}

#[test]
fn families_written_alike_are_refused_at_the_second() {
    let gauge = |name: &str| Family::new(name, MetricType::Gauge);
    let families = [gauge("a.b"), gauge("c"), gauge("a_b")];
    assert_eq!(
        refused(Writing::text(), &families),
        (WriteKind::WrittenAlike, 2)
    );
    assert!(Writing::text().utf8().write(&families).is_ok());
    // A counter's name and a gauge's own are written alike once `_total`
    // is taken off in `OpenMetrics`, and kept on in the text format.
    let counter = Family::new("jobs_total", MetricType::Counter);
    let families = [counter, gauge("jobs")];
    assert_eq!(
        refused(Writing::open_metrics(), &families),
        (WriteKind::WrittenAlike, 1)
    );
    assert!(Writing::text().write(&families).is_ok());
    // A part the text format has no type for is a gauge of its own name.
    let created = Family::new("jobs", MetricType::Counter)
        .sample(Sample::new(Part::Total, 1))
        .sample(Sample::new(Part::Created, 2));
    let families = [created, gauge("jobs_created")];
    assert_eq!(
        refused(Writing::text(), &families),
        (WriteKind::WrittenAlike, 1)
    );
    assert!(Writing::open_metrics().write(&families).is_ok());
}

#[test]
fn a_sample_of_a_part_its_type_has_not_is_refused() {
    for (kind, part) in [
        (MetricType::Gauge, Part::Bucket),
        (MetricType::Gauge, Part::Total),
        (MetricType::Summary, Part::Bucket),
        (MetricType::Histogram, Part::GaugeSum),
        (MetricType::Unknown, Part::Created),
    ] {
        let family = [Family::new("a", kind).sample(Sample::new(part, 1))];
        for writing in [Writing::text(), Writing::open_metrics()] {
            assert_eq!(
                refused(writing, &family),
                (WriteKind::ForeignPart, 0),
                "{kind:?} {part:?}"
            );
        }
    }
    for (kind, part) in [
        (MetricType::Counter, Part::Total),
        (MetricType::Counter, Part::Created),
        (MetricType::GaugeHistogram, Part::GaugeCount),
        (MetricType::Info, Part::Info),
        (MetricType::Gauge, Part::Value),
    ] {
        let family = [Family::new("a", kind).sample(Sample::new(part, 1))];
        for writing in [Writing::text(), Writing::open_metrics()] {
            assert!(writing.write(&family).is_ok(), "{kind:?} {part:?}");
        }
    }
}

#[test]
fn an_exemplar_s_labels_are_judged_only_where_it_is_written() {
    let with = |exemplar: Exemplar| {
        [Family::new("a", MetricType::Counter)
            .sample(Sample::new(Part::Total, 1).exemplar(exemplar))]
    };
    let nameless = with(Exemplar::new(1).label("", "b"));
    let named = with(Exemplar::new(1).label("__name__", "b"));
    assert_eq!(
        refused(Writing::open_metrics(), &nameless),
        (WriteKind::EmptyLabel, 0)
    );
    assert_eq!(
        refused(Writing::open_metrics(), &named),
        (WriteKind::NameLabel, 0)
    );
    // The text format writes no exemplar, and one too long is left out.
    assert!(Writing::text().write(&nameless).is_ok());
    let long = with(Exemplar::new(1).label("", "é".repeat(129)));
    assert_eq!(
        Writing::open_metrics().write(&long).unwrap(),
        "# TYPE a counter\na_total 1\n# EOF\n"
    );
}
