use lunarlight_secret::REDACTED;
use lunarlight_testkit::FakeScrub;

use super::*;
use crate::field;

/// What no line says.
const HELD: &str = "Abc123Def456";

/// The tests' program's scribe, whose redactor knows [`HELD`].
fn scribe() -> Scribe<FakeScrub> {
    Scribe::new(FakeScrub::knowing(HELD), "shop")
}

#[test]
fn each_part_of_a_line_passes_through_the_redactor() {
    let fields = [
        field("note.text", format!("a {HELD}")),
        field("api_key", HELD),
    ];
    let own = [field("shop.run.id", HELD)];
    let text = format!("signed in with password={HELD} as {HELD}");
    let told = Told::new(Level::Info, &text)
        .of("shop.request.id", HELD)
        .own(&own)
        .with(&fields);
    let line = scribe().line(&told);
    assert_eq!(line.level(), Level::Info);
    assert_eq!(
        line.text(),
        format!("signed in with password={REDACTED} as {REDACTED}")
    );
    assert_eq!(line.id(), Some(REDACTED));
    assert_eq!(line.field("shop.run.id"), Some(&Value::from(REDACTED)));
    assert_eq!(
        line.field("note.text"),
        Some(&Value::from(format!("a {REDACTED}")))
    );
    assert_eq!(line.field("api_key"), Some(&Value::from(REDACTED)));
    assert!(!format!("{line:?}").contains(HELD));
}

#[test]
fn a_line_carries_its_id_its_span_its_time_and_its_fields() {
    let time = "2026-12-14T09:00:00Z".parse().unwrap();
    let fields = [field("order.id", "o-1"), field("order.id", "o-2")];
    // The span W3C Trace Context's example names.
    let trace = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let trace = lunarlight_http::trace_context::read_traceparent(trace).unwrap();
    let told = Told::new(Level::Warning, "placed")
        .at(time)
        .of("shop.request.id", "r-1")
        .traced(&trace)
        .with(&fields);
    let line = scribe().line(&told);
    assert_eq!(line.time(), Some(time));
    assert_eq!(line.trace(), Some(&trace));
    assert_eq!(line.id(), Some("r-1"));
    assert_eq!(line.field("order.id"), Some(&Value::from("o-2")));
    assert_eq!(line.field("order"), None);
    assert_eq!(line.fields().len(), 1);
    assert_eq!(
        line.attributes(),
        [
            ("shop.request.id", Value::from("r-1")),
            ("order.id", Value::from("o-2")),
        ]
    );
}

#[test]
fn a_line_of_nothing_but_its_text_has_no_attributes() {
    let line = scribe().line(&Told::new(Level::Debug, "one"));
    assert_eq!(line.id(), None);
    assert_eq!(line.time(), None);
    assert_eq!(line.trace(), None);
    assert_eq!(line.attributes(), [] as [(&str, Value); 0]);
    let mut out = Vec::new();
    line.write_to(&mut out);
    line.write_to(&mut out);
    assert_eq!(out, b"debug one\ndebug one\n");
}

#[test]
fn a_line_withheld_says_so_at_its_time_and_nothing_else() {
    let time = "2026-12-14T09:00:00Z".parse().ok();
    let line = Line::withheld(time);
    assert_eq!(line.level(), Level::Error);
    assert_eq!(line.time(), time);
    assert_eq!(line.text(), WITHHELD);
    assert_eq!(line.id(), None);
    assert_eq!(line.trace(), None);
    assert_eq!(line.fields(), [] as [LogField; 0]);
}

#[test]
fn what_is_told_and_a_scribe_show_nothing_a_redactor_has_not_read() {
    let fields = [field("note.text", HELD)];
    let told = Told::new(Level::Info, HELD)
        .of("shop.request.id", HELD)
        .with(&fields);
    assert_eq!(format!("{told:?}"), "Told { level: Info, .. }");
    assert_eq!(
        format!("{:?}", scribe()),
        r#"Scribe { namespace: "shop", .. }"#
    );
}

#[test]
fn each_level_is_named_in_lower_case_and_has_its_severity() {
    let levels = [Level::Debug, Level::Info, Level::Warning, Level::Error];
    let names: Vec<&str> = levels.into_iter().map(Level::name).collect();
    assert_eq!(names, ["debug", "info", "warning", "error"]);
    let severities: Vec<&str> = levels
        .into_iter()
        .map(|level| level.severity().text())
        .collect();
    assert_eq!(severities, ["DEBUG", "INFO", "WARN", "ERROR"]);
    assert_eq!(Level::Warning.to_string(), "warning");
}

#[test]
fn a_function_of_a_line_is_a_sink() {
    let kept = std::sync::Mutex::new(Vec::new());
    let sink = |line: &Line| kept.lock().unwrap().push(line.text().to_owned());
    let line = scribe().line(&Told::new(Level::Info, "told"));
    crate::Log::write(&sink, &line);
    assert_eq!(*kept.lock().unwrap(), ["told"]);
}
