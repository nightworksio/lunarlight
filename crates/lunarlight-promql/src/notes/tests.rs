use super::*;

fn fixed(lowest: f64, highest: f64, by: f64) -> Fixed {
    Fixed {
        lowest,
        highest,
        by,
    }
}

#[test]
fn each_note_is_worded_as_prometheus_words_it() {
    let query = "first\nsecond";
    let mut notes = Notes::default();
    notes.quantile(1.5, 0);
    notes.bucket("x\"y", "up", 6);
    notes.bucket("", "", 6);
    notes.sorted(7);
    notes.counter("up", 0);
    notes.trimmed("</", 0);
    let (warnings, infos) = notes.written(query);
    assert_eq!(
        warnings,
        [
            "PromQL warning: quantile value should be between 0 and 1, got 1.5 (1:1)",
            "PromQL warning: bucket label \"le\" is missing or has a malformed value of \
             \"x\\\"y\" for metric name \"up\" (2:1)",
            "PromQL warning: bucket label \"le\" is missing or has a malformed value of \"\" (2:1)",
            "PromQL warning: sort is ineffective for range queries since results are always \
             ordered by labels (2:2)",
        ]
    );
    assert_eq!(
        infos,
        [
            "PromQL info: metric might not be a counter, name does not end in \
             _total/_sum/_count/_bucket: \"up\" (1:1)",
            "PromQL info: incompatible sample types encountered for binary operator \"</\": \
             float </ float (1:1)",
        ]
    );
}

#[test]
fn nothing_is_said_of_what_is_as_it_should_be() {
    let mut notes = Notes::default();
    notes.quantile(0.0, 0);
    notes.quantile(1.0, 0);
    for name in ["", "a_total", "a_sum", "a_count", "a_bucket"] {
        notes.counter(name, 0);
    }
    assert_eq!(notes.written(""), (Vec::new(), Vec::new()));
}

#[test]
fn buckets_that_were_changed_again_and_again_are_one_note() {
    let mut notes = Notes::default();
    notes.fixed(fixed(2.0, 4.0, 1.0), "up", 60_999, 1);
    notes.fixed(fixed(1.0, 3.0, 0.123), "up", 30_000, 2);
    notes.fixed(fixed(3.0, f64::INFINITY, 2.0), "up", 90_000, 3);
    notes.fixed(fixed(3.0, 5.0, 1234.0), "", 0, 3);
    let (_, infos) = notes.written("0123");
    let said = "PromQL info: input to histogram_quantile needed to be fixed for monotonicity \
                (see https://prometheus.io/docs/prometheus/latest/querying/functions/\
                #histogram_quantile)";
    assert_eq!(
        infos,
        [
            format!(
                "{said} for metric name \"up\", from buckets 1 to +Inf, with a max diff of 2, \
                 over 3 samples from 1970-01-01T00:00:30Z to 1970-01-01T00:01:30Z (1:2)"
            ),
            format!(
                "{said}, from buckets 3 to 5, with a max diff of 1.2e+03, over 1 samples from \
                 1970-01-01T00:00:00Z to 1970-01-01T00:00:00Z (1:4)"
            ),
        ]
    );
}

#[test]
fn two_digits_are_kept_of_a_difference() {
    for (value, written) in [
        (0.123, "0.12"),
        (0.000_015, "1.5e-05"),
        (0.000_15, "0.00015"),
        (9.96, "10"),
        (99.6, "1e+02"),
        (5.0, "5"),
    ] {
        assert_eq!(two_digits(value), written);
    }
}

#[test]
fn ten_notes_are_shown_and_the_others_counted_once_each() {
    let mut notes = Notes::default();
    for number in 0..12 {
        notes.bucket(&number.to_string(), "", 0);
        notes.bucket(&number.to_string(), "", 0);
    }
    let (warnings, infos) = notes.written("");
    assert_eq!(warnings.len(), 11);
    assert!(warnings[9].contains("\"9\""));
    assert_eq!(warnings[10], "2 more warning annotations omitted");
    assert_eq!(infos, Vec::<String>::new());
}
