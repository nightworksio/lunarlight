use super::*;

/// What `text` is refused for in `format`, and the byte it is at.
fn refused(text: &str, format: Format) -> (Kind, usize) {
    let error = read(text.as_bytes(), format, Limits::new()).unwrap_err();
    (error.reason(), error.at())
}

fn families(text: &str, format: Format) -> Vec<Family> {
    read(text.as_bytes(), format, Limits::new()).unwrap()
}

/// The one sample of `text`, in the text format.
fn sample(text: &str) -> Sample {
    let families = families(text, Format::Text);
    assert_eq!(families.len(), 1, "{text}");
    assert_eq!(families[0].samples.len(), 1, "{text}");
    families[0].samples[0].clone()
}

fn pairs(sample: &Sample) -> Vec<(&str, &str)> {
    sample
        .labels
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

#[test]
fn the_text_format_takes_blanks_anywhere_and_no_comma_at_all() {
    for text in [
        "a{b=\"1\",c=\"2\"} 3 4\n",
        " \t a \t { b = \"1\" , c = \"2\" , } \t 3 \t 4 \t \n",
        "a{b=\"1\" c=\"2\"}3 4",
        "{\"a\",\"b\"=\"1\",c=\"2\"} 3 4",
        "{b=\"1\",\"a\",c=\"2\"} 3 4",
        "{b=\"1\",c=\"2\",\"a\"}3 4",
        "\n\n# a comment\n#HELP not one\n# HELPER nor this\n#\na{b=\"1\",c=\"2\"} 3 4\n\n",
    ] {
        let sample = sample(text);
        assert_eq!(pairs(&sample), [("b", "1"), ("c", "2")], "{text}");
        assert_eq!(Some(sample.value()), Some(3.0), "{text}");
        assert_eq!(sample.at, Some(4), "{text}");
        assert_eq!(sample.part, Part::Value);
    }
    assert_eq!(families("", Format::Text), Vec::<Family>::new());
    assert_eq!(families("  \n\t", Format::Text), Vec::<Family>::new());
    assert_eq!(sample("a-1").value.double().to_bits(), (-1.0_f64).to_bits());
}

#[test]
fn a_line_the_text_format_does_not_write_is_refused_where_it_goes_wrong() {
    for (text, kind, at) in [
        ("9a 1", Kind::Syntax, 0),
        ("é 1", Kind::Syntax, 0),
        ("a", Kind::Syntax, 1),
        ("a\n", Kind::Syntax, 1),
        ("a{b=\"1\"} \n", Kind::Syntax, 9),
        ("a one", Kind::Number, 2),
        ("a 0x1p3", Kind::Number, 2),
        ("a 1 -5", Kind::Timestamp, 4),
        ("a 1 +5", Kind::Timestamp, 4),
        ("a 1 1.5", Kind::Timestamp, 4),
        ("a 1 9223372036854775808", Kind::Timestamp, 4),
        ("a 1 2 3", Kind::Syntax, 6),
        ("a 1 2{", Kind::Syntax, 5),
        ("a{b} 1", Kind::Syntax, 3),
        ("a{b=1} 1", Kind::Syntax, 4),
        ("a{b=\"1} 1", Kind::Syntax, 4),
        ("a{b=\"1\\", Kind::Syntax, 4),
        ("a{b=\"1\\\n\"} 1", Kind::Syntax, 4),
        ("a{,} 1", Kind::Syntax, 2),
        ("a{b=\"1\",,} 1", Kind::Syntax, 8),
        ("a{9=\"1\"} 1", Kind::Syntax, 2),
        ("a{b=\"1\"", Kind::Syntax, 7),
        ("{b=\"1\"} 1", Kind::NoName, 0),
        ("{} 1", Kind::NoName, 0),
        ("a{\"a\"} 1", Kind::NameTwice, 2),
        ("{\"a\",\"b\"} 1", Kind::NameTwice, 5),
        ("a{b=\"1\",b=\"1\"} 1", Kind::RepeatedLabel, 8),
        ("a{__name__=\"b\"} 1", Kind::RepeatedLabel, 2),
        ("# TYPE a info\n", Kind::UnknownType, 9),
        ("# TYPE a  gauge\n", Kind::UnknownType, 9),
        ("# TYPE a\n", Kind::UnknownType, 8),
        ("# TYPE 9 gauge\n", Kind::Syntax, 7),
        ("# TYPE a-b gauge\n", Kind::Syntax, 8),
        ("# HELP \"a b\n", Kind::Syntax, 7),
    ] {
        assert_eq!(refused(text, Format::Text), (kind, at), "{text}");
    }
}

#[test]
fn open_metrics_takes_one_space_where_the_format_writes_one() {
    for (text, kind, at) in [
        ("", Kind::NoEnd, 0),
        ("a 1\n", Kind::NoEnd, 4),
        ("# EOF\n\n", Kind::AfterEnd, 6),
        ("# EOF ", Kind::AfterEnd, 5),
        ("\n# EOF\n", Kind::Syntax, 0),
        ("# a comment\n# EOF\n", Kind::Syntax, 0),
        ("#  EOF\n", Kind::Syntax, 0),
        (" a 1\n# EOF\n", Kind::Syntax, 0),
        ("a  1\n# EOF\n", Kind::Syntax, 2),
        ("a\t1\n# EOF\n", Kind::Syntax, 1),
        ("a 1", Kind::Syntax, 3),
        ("a 1 \n# EOF\n", Kind::Timestamp, 4),
        ("a 1 NaN\n# EOF\n", Kind::Timestamp, 4),
        ("a 1 1e300\n# EOF\n", Kind::Timestamp, 4),
        ("a{ b=\"1\"} 1\n# EOF\n", Kind::Syntax, 2),
        ("a{b=\"1\" ,c=\"2\"} 1\n# EOF\n", Kind::Syntax, 7),
        ("a{b=\"1\"c=\"2\"} 1\n# EOF\n", Kind::Syntax, 7),
        ("a{b=\"1\n\"} 1\n# EOF\n", Kind::Syntax, 4),
        ("a{b=\"1\"}1\n# EOF\n", Kind::Syntax, 8),
        ("# TYPE a untyped\n# EOF\n", Kind::UnknownType, 9),
        ("# HELP a\n# EOF\n", Kind::Syntax, 8),
        ("# HELP a b", Kind::Syntax, 8),
        ("# UNIT a_seconds minutes\n# EOF\n", Kind::Unit, 17),
        ("# UNIT aseconds seconds\n# EOF\n", Kind::Unit, 16),
        ("# UNIT seconds seconds\n# EOF\n", Kind::Unit, 15),
        ("a 1 # {b=\"1\"}\n# EOF\n", Kind::Syntax, 13),
        ("a 1 # {b=\"1\"} \n# EOF\n", Kind::Syntax, 14),
        ("a 1 # {\"b\"} 1\n# EOF\n", Kind::Syntax, 7),
        ("a 1 # {b=\"1\"} 1 x\n# EOF\n", Kind::Timestamp, 16),
        ("a 1 # {b=\"1\"} 1 2 3\n# EOF\n", Kind::Syntax, 17),
        (
            "a 1 # {b=\"1\",b=\"2\"} 1\n# EOF\n",
            Kind::RepeatedLabel,
            13,
        ),
    ] {
        assert_eq!(refused(text, Format::OpenMetrics), (kind, at), "{text}");
    }
    let text = "a{b=\"1\",} 1 -1.5 # {c=\"2\",} 0.5 1.0019\n# EOF";
    let read = families(text, Format::OpenMetrics);
    let sample = &read[0].samples[0];
    assert_eq!(sample.at, Some(-1_500));
    let exemplar = Exemplar::new(0.5).label("c", "2").at(1_001);
    assert_eq!(sample.exemplar, Some(exemplar));
    let read = families("a 1 # {} 2\n# UNIT a \n# EOF\n", Format::OpenMetrics);
    assert_eq!(read[0].samples[0].exemplar, Some(Exemplar::new(2.0)));
    assert_eq!(read[0].unit, None);
}

#[test]
fn escapes_are_read_and_a_backslash_before_anything_else_is_itself() {
    let read = sample("a{b=\"\\\\ \\\" \\n \\x \\\\n\"} 1");
    assert_eq!(pairs(&read), [("b", "\\ \" \n \\x \\n")]);
    let lines = sample("a{b=\"1\n2\"} 1");
    assert_eq!(pairs(&lines), [("b", "1\n2")]);
    let text = "# HELP a \\\\ \\n \\\" \\\n";
    let help = |format, end: &str| {
        let read = families(&format!("{text}{end}"), format);
        read[0].help.clone().unwrap()
    };
    assert_eq!(help(Format::Text, ""), "\\ \n \\\" \\");
    assert_eq!(help(Format::OpenMetrics, "# EOF\n"), "\\ \n \" \\");
    assert_eq!(
        families("# HELP a", Format::Text)[0].help.as_deref(),
        Some("")
    );
}

#[test]
fn a_sample_is_of_the_family_its_name_and_type_say() {
    use Part::{Bucket, Count, Sum, Value};

    let text = "\
# TYPE wait histogram
wait_bucket{le=\"1\"} 1
wait_bucket{le=\"+Inf\"} 2
wait_sum 3
wait_count 2
wait_other 1
# TYPE size summary
size{quantile=\"0.50\"} 1
size_count 1
wait_count{again=\"1\"} 2
# TYPE wait_max gauge
wait_max 5
size_sum 4
size_bucket 1
";
    let read = families(text, Format::Text);
    let told: Vec<(&str, MetricType, Vec<Part>)> = read
        .iter()
        .map(|family| {
            let parts = family.samples.iter().map(Sample::part).collect();
            (family.name.as_str(), family.kind, parts)
        })
        .collect();
    assert_eq!(
        told,
        [
            (
                "wait",
                MetricType::Histogram,
                vec![Bucket, Bucket, Sum, Count, Count]
            ),
            ("wait_other", MetricType::Unknown, vec![Value]),
            ("size", MetricType::Summary, vec![Value, Count, Sum]),
            ("wait_max", MetricType::Gauge, vec![Value]),
            ("size_bucket", MetricType::Unknown, vec![Value]),
        ]
    );
    assert_eq!(pairs(&read[0].samples[0]), [("le", "1.0")]);
    assert_eq!(pairs(&read[0].samples[1]), [("le", "+Inf")]);
    assert_eq!(pairs(&read[2].samples[0]), [("quantile", "0.5")]);
}

#[test]
fn a_bound_is_respelled_in_a_histogram_alone_and_only_where_it_is_a_number() {
    assert_eq!(pairs(&sample("a{le=\"1\"} 1")), [("le", "1")]);
    let read = families(
        "# TYPE a histogram\na_bucket{le=\"x\",quantile=\"1\"} 1\n",
        Format::Text,
    );
    assert_eq!(pairs(&read[0].samples[0]), [("le", "x"), ("quantile", "1")]);
}

#[test]
fn a_bound_and_a_quantile_stay_as_the_exporter_wrote_them_where_that_is_asked() {
    let text = "\
# TYPE wait histogram
wait_bucket{le=\"10\"} 1
wait_bucket{le=\"1e1\"} 1
# TYPE size summary
size{quantile=\"0.50\"} 1
# EOF
";
    let spelled = |reading: Reading| -> Vec<String> {
        let read = reading.read(text.as_bytes()).unwrap();
        let samples = read.iter().flat_map(|family| &family.samples);
        samples.map(|sample| sample.labels[0].1.clone()).collect()
    };
    for format in [Format::Text, Format::OpenMetrics] {
        let reading = Reading::new(format);
        assert_eq!(spelled(reading), ["10.0", "10.0", "0.5"], "{format:?}");
        assert_eq!(
            spelled(reading.as_written()),
            ["10", "1e1", "0.50"],
            "{format:?}"
        );
    }
}

#[test]
fn a_reading_holds_its_own_limits_and_else_the_readers() {
    let reading = Reading::new(Format::Text);
    assert_eq!(reading, reading.limits(Limits::new()));
    let error = reading
        .limits(Limits::new().samples(1))
        .as_written()
        .read(b"a 1\na 1\n")
        .unwrap_err();
    assert_eq!((error.kind(), error.at()), ("too_many_samples", 4));
}

#[test]
fn a_name_declared_on_its_own_is_its_own_family() {
    let text = "# TYPE a counter\na_total 1\n# TYPE a_total gauge\na_total 2\n# EOF\n";
    let read = families(text, Format::OpenMetrics);
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].samples[0].part, Part::Total);
    assert_eq!(read[1].samples[0].part, Part::Value);
    // The line before it says `a` again, whose sample it then is.
    let text = "# TYPE a counter\n# TYPE a_total gauge\n# HELP a Of a.\na_total 2\n# EOF\n";
    let read = families(text, Format::OpenMetrics);
    assert_eq!(read[0].samples.len(), 1);
    assert_eq!(read[1].samples.len(), 0);
}

#[test]
fn a_sample_goes_to_the_family_of_its_name_wherever_that_was_declared() {
    let text = "# TYPE a gauge\n# TYPE b gauge\na 1\nb 2\n";
    let read = families(text, Format::Text);
    let told: Vec<(&str, usize)> = read
        .iter()
        .map(|family| (family.name.as_str(), family.samples.len()))
        .collect();
    assert_eq!(told, [("a", 1), ("b", 1)]);
}

#[test]
fn each_bound_is_held_to_its_last_and_no_further() {
    let limits = Limits::new();
    let read = |text: &str, limits| {
        read(text.as_bytes(), Format::Text, limits)
            .map(|families| families.len())
            .map_err(|error| (error.kind(), error.at()))
    };
    assert_eq!(read("a 1\n", limits.bytes(4)), Ok(1));
    assert_eq!(read("a 1\n", limits.bytes(3)), Err(("too_large", 3)));
    assert_eq!(read("a 1\nb 1\n", limits.families(2)), Ok(2));
    assert_eq!(
        read("a 1\nb 1\n", limits.families(1)),
        Err(("too_many_families", 4))
    );
    assert_eq!(read("a 1\na 1\n", limits.samples(2)), Ok(1));
    assert_eq!(
        read("a 1\na 1\n", limits.samples(1)),
        Err(("too_many_samples", 4))
    );
    let two = "a{b=\"1\",c=\"2\"} 1";
    assert_eq!(read(two, limits.labels(2)), Ok(1));
    assert_eq!(read(two, limits.labels(1)), Err(("too_many_labels", 8)));
    let long = limits.text_bytes(3);
    for (text, at) in [
        ("abcd 1", 3),
        ("# HELP abcd x\n", 10),
        ("# HELP \"abcd\" x\n", 11),
        ("# HELP a abcd\n", 12),
        ("a{abcd=\"1\"} 1", 5),
        ("a{b=\"abcd\"} 1", 8),
    ] {
        assert_eq!(read(text, long), Err(("text_too_long", at)), "{text}");
        assert_eq!(read(text, limits.text_bytes(4)), Ok(1), "{text}");
    }
}

#[test]
fn bytes_that_are_no_text_are_refused_where_they_are() {
    let error = read(b"a 1\nb\xff 1\n", Format::Text, Limits::new()).unwrap_err();
    assert_eq!(
        (error.reason(), error.at(), error.line()),
        (Kind::NotText, 5, 2)
    );
}
