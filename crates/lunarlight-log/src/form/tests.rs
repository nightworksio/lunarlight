use lunarlight_http::trace_context::read_traceparent;
use lunarlight_testkit::FakeScrub;

use super::*;
use crate::{Level, LogField, Scribe, Told, field};

/// The line the tests' program writes at [`Level::Warning`] of `text`, its
/// own fields `own` and `fields`, for the run `r-1`, in a span where
/// `traced`.
fn line(text: &str, traced: bool, fields: &[LogField], own: &[LogField]) -> Line {
    let trace = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let trace = read_traceparent(trace).unwrap();
    let told = Told::new(Level::Warning, text)
        .of("shop.run.id", "r-1")
        .own(own)
        .with(fields);
    let told = if traced { told.traced(&trace) } else { told };
    Scribe::new(FakeScrub::shipped(), "shop").line(&told)
}

#[test]
fn a_line_for_a_person_says_each_field_its_text_does_not() {
    let fields = [
        field("order.id", "o 17"),
        field("order.note", ""),
        field("order.code", "a=b"),
        field("order.said", "\"x\""),
        field("order.lines", 3),
        field("order.kind", "gift"),
        field("order.tags", vec!["a".to_owned(), "b c".to_owned()]),
    ];
    let own = [field("shop.job.name", "sweep").said(), field("shop.a", 1)];
    let line = line("placed", true, &fields, &own);
    assert_eq!(
        line.written(LogForm::Text),
        concat!(
            r#"warning r-1 placed shop.a=1 order.id="o 17" order.note="" order.code="a=b""#,
            r#" order.said="\"x\"" order.lines=3 order.kind=gift order.tags=["a","b c"]"#,
            " trace_id=4bf92f3577b34da6a3ce929d0e0e4736 span_id=00f067aa0ba902b7",
        )
    );
    assert_eq!(line.to_string(), line.written(LogForm::Text));
}

#[test]
fn no_character_of_a_line_for_a_person_begins_a_line_or_hides_one() {
    let text = "a\r\ninfo r-9 forged\u{1b}[2K\u{202e}\u{2028}é";
    let line = line(text, false, &[field("note.text", "b\nerror \u{9b}")], &[]);
    assert_eq!(
        line.to_string(),
        concat!(
            r"warning r-1 a\r\ninfo r-9 forged\u{1b}[2K\u{202e}\u{2028}é",
            r#" note.text="b\nerror \u{9b}""#,
        )
    );
    assert_eq!(line.text(), text);
}

#[test]
fn a_line_for_a_machine_is_one_object_of_json() {
    let fields = [
        field("order.lines", 3),
        field("order.weight", 0.5),
        field("order.paid", true),
        field("message", "b\nc"),
        field("order.sizes", vec![1_i64, 2]),
    ];
    let own = [field("shop.job.name", "sweep").said()];
    let traced = line("placed \"now\"\n", true, &fields, &own);
    assert_eq!(
        traced.written(LogForm::Json),
        concat!(
            r#"{"level":"WARN","message":"placed \"now\"\n","#,
            r#""trace_id":"4bf92f3577b34da6a3ce929d0e0e4736","span_id":"00f067aa0ba902b7","trace_flags":"01","#,
            r#""attributes":{"shop.run.id":"r-1","shop.job.name":"sweep","order.lines":3,"#,
            r#""order.weight":0.5,"order.paid":true,"message":"b\nc","order.sizes":[1,2]}}"#,
        )
    );
    let time = "2026-12-14T09:00:00.25Z".parse().unwrap();
    let told = Told::new(Level::Info, "listening").at(time);
    let timed = Scribe::new(FakeScrub::shipped(), "shop").line(&told);
    assert_eq!(
        timed.written(LogForm::Json),
        r#"{"timestamp":"2026-12-14T09:00:00.25Z","level":"INFO","message":"listening","attributes":{}}"#
    );
}

#[test]
fn each_form_is_found_by_its_name() {
    assert_eq!(LogForm::ALL.map(LogForm::name), ["text", "json"]);
    for form in LogForm::ALL {
        assert_eq!(LogForm::named(form.name()), Some(form));
    }
    assert_eq!(LogForm::named("JSON"), None);
    assert_eq!(LogForm::nearest("jsn"), Some(LogForm::Json));
}

#[test]
fn a_sink_writes_each_line_whole_on_a_line_of_its_own() {
    let mut out = Vec::new();
    {
        let sink = LogLines::new(LogForm::Text, &mut out);
        sink.write(&line("one\ntwo", false, &[], &[]));
        sink.write(&line("three", false, &[], &[]));
        assert_eq!(format!("{sink:?}"), "LogLines { form: Text, .. }");
    }
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "warning r-1 one\\ntwo\nwarning r-1 three\n"
    );
    let sink = LogLines::stderr(LogForm::Json);
    assert_eq!(format!("{sink:?}"), "LogLines { form: Json, .. }");
}
