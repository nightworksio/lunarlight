use lunarlight_log::field;
use lunarlight_secret::{REDACTED, Secret};
use lunarlight_testkit::StoppedClock;
use lunarlight_trace::Value;

use super::*;

/// The id `id`.
fn id(id: &str) -> RequestId {
    RequestId(id.to_owned())
}

/// A logger of no request, writing to `logs`.
fn logger(logs: Logs) -> Logger {
    Logger::new(Arc::new(logs), None, None)
}

/// What no line says.
const HELD: &str = "Abc123Def456";

/// The span W3C Trace Context's example names.
fn span() -> SpanContext {
    lunarlight_http::trace_context::read_traceparent(
        "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
    )
    .unwrap()
}

#[test]
fn a_line_passes_through_the_redactor_with_its_request_s_id() {
    let (lines, sink) = kept();
    let logs = Arc::new(Logs::new().to(sink));
    let logger = Logger::new(Arc::clone(&logs), Some(id("r-1")), None);
    logger.info(&format!("signed in with password: {HELD}"));
    logger.debug("one");
    logger.warning("two");
    logger.error("three");
    let lines = lines.lock().unwrap();
    let first = lines.first().unwrap();
    assert_eq!(first.level(), Level::Info);
    assert_eq!(first.id(), Some("r-1"));
    assert!(first.text().starts_with("signed in with password"));
    assert!(!first.text().contains(HELD));
    let levels: Vec<Level> = lines.iter().map(Line::level).collect();
    assert_eq!(
        levels,
        [Level::Info, Level::Debug, Level::Warning, Level::Error]
    );
    assert_eq!(lines.get(1).unwrap().to_string(), "debug r-1 one");
    let mut out = Vec::new();
    lines
        .iter()
        .skip(1)
        .for_each(|line| line.write_to(&mut out));
    assert_eq!(out, b"debug r-1 one\nwarning r-1 two\nerror r-1 three\n");
    assert_eq!(Level::Warning.to_string(), "warning");
}

#[test]
fn an_application_s_own_redactor_takes_the_secrets_it_knows() {
    let (lines, sink) = kept();
    let redactor = Redactor::builder()
        .known(vec![Secret::new("hunter2".to_owned())])
        .build()
        .unwrap();
    let logs = Logs::new().to(sink).through(redactor);
    logger(logs).info("the word is hunter2");
    let lines = lines.lock().unwrap();
    let line = lines.first().unwrap();
    assert_eq!(line.text(), "the word is [REDACTED]");
    assert_eq!(line.id(), None);
    assert_eq!(line.to_string(), "info the word is [REDACTED]");
}

#[test]
fn nothing_is_written_with_no_sink_or_with_logs_off() {
    let (lines, sink) = kept();
    logger(Logs::new()).error("nowhere");
    logger(Logs::new().to(sink).off()).error("off");
    assert!(lines.lock().unwrap().is_empty());
}

#[test]
fn a_line_with_no_redactor_to_pass_through_is_withheld() {
    let (lines, sink) = kept();
    let logs = Logs {
        redactor: None,
        ..Logs::new().to(sink)
    };
    Logger::new(Arc::new(logs), Some(id("r-2")), Some(span()))
        .with([field("a", "a secret")])
        .info("a secret");
    let lines = lines.lock().unwrap();
    let line = lines.first().unwrap();
    assert_eq!(line.text(), Line::withheld(None).text());
    assert_eq!(line.level(), Level::Error);
    assert_eq!(line.id(), None);
    assert_eq!(line.trace(), None);
    assert_eq!(line.fields(), [] as [LogField; 0]);
}

#[test]
fn a_host_s_line_passes_through_the_redactor_with_no_request_s_id() {
    let redactor = Redactor::builder()
        .known(vec![Secret::new("hunter2".to_owned())])
        .build()
        .unwrap();
    let line = host_line(Some(&redactor), Level::Warning, "the poll failed: hunter2");
    assert_eq!(line.level(), Level::Warning);
    assert_eq!(line.id(), None);
    assert_eq!(line.to_string(), "warning the poll failed: [REDACTED]");
    let withheld = host_line(None, Level::Info, "the poll failed: hunter2");
    assert_eq!(withheld.level(), Level::Error);
    assert_eq!(withheld.text(), Line::withheld(None).text());
    let logs = Logs::new().through(redactor);
    assert_eq!(logs.host_line(Level::Info, "hunter2").text(), "[REDACTED]");
}

#[test]
fn each_level_is_named_in_lower_case_and_a_logger_shows_its_id_alone() {
    let names: Vec<&str> = [Level::Debug, Level::Info, Level::Warning, Level::Error]
        .into_iter()
        .map(Level::name)
        .collect();
    assert_eq!(names, ["debug", "info", "warning", "error"]);
    let severities: Vec<&str> = [Level::Debug, Level::Info, Level::Warning, Level::Error]
        .into_iter()
        .map(|level| level.severity().text())
        .collect();
    assert_eq!(severities, ["DEBUG", "INFO", "WARN", "ERROR"]);
    let logger = Logger::new(Arc::new(Logs::new()), Some(id("r-3")), None);
    assert_eq!(
        format!("{logger:?}"),
        r#"Logger { id: Some(RequestId("r-3")), .. }"#
    );
}

/// The one line `kept` holds.
fn only(kept: &std::sync::Mutex<Vec<Line>>) -> Line {
    let lines = kept.lock().unwrap();
    assert_eq!(lines.len(), 1, "one line is written");
    lines.first().unwrap().clone()
}

#[test]
fn a_line_carries_its_fields_its_span_and_its_time() {
    let (lines, sink) = kept();
    let clock = StoppedClock::at("2026-12-14T09:00:00Z".parse().unwrap());
    let logs = Logs::new().to(sink).timed(Arc::new(clock));
    Logger::new(Arc::new(logs), Some(id("r-1")), Some(span()))
        .with([
            field("order.id", "o-1"),
            field("user.password", "swordfish"),
        ])
        .with([field("order.id", "o-2")])
        .info("placed");
    let line = only(&lines);
    assert_eq!(line.time(), "2026-12-14T09:00:00Z".parse().ok());
    assert_eq!(line.trace(), Some(&span()));
    assert_eq!(line.field("order.id"), Some(&Value::from("o-2")));
    assert_eq!(line.field("user.password"), Some(&Value::from(REDACTED)));
    assert_eq!(line.field("order"), None);
    assert_eq!(line.fields().len(), 2);
    assert_eq!(
        line.attributes(),
        [
            ("moth.request.id", Value::from("r-1")),
            ("order.id", Value::from("o-2")),
            ("user.password", Value::from(REDACTED)),
        ]
    );
}

#[test]
fn a_logger_s_fields_are_its_own_and_not_those_of_the_one_it_came_from() {
    let (lines, sink) = kept();
    let logger = logger(Logs::new().to(sink));
    let with = logger.with([field("order.id", 7)]);
    logger.info("without");
    with.info("with");
    let lines = lines.lock().unwrap();
    let ids: Vec<Option<&Value>> = lines.iter().map(|line| line.field("order.id")).collect();
    assert_eq!(ids, [None, Some(&Value::from(7))]);
    assert_eq!(
        lines.first().unwrap().attributes(),
        [] as [(&str, Value); 0]
    );
}

#[test]
fn a_line_is_written_to_each_sink_in_the_order_they_were_named() {
    let (first, sink) = kept();
    let (second, other) = kept();
    logger(Logs::new().to(sink).to(other)).info("told");
    assert_eq!(only(&first), only(&second));
    assert_eq!(only(&first).text(), "told");
}

#[test]
fn moth_s_own_fields_stand_beside_an_application_s_which_cannot_take_their_names() {
    let (lines, sink) = kept();
    logger(Logs::new().to(sink))
        .with([field("moth.job.name", "spoofed"), field("note.id", 7)])
        .write_own(Level::Info, "ran", &[field("moth.job.name", "sweep")]);
    let line = only(&lines);
    assert_eq!(line.field("moth.job.name"), Some(&Value::from("sweep")));
    assert_eq!(line.field("note.id"), Some(&Value::from(7)));
    assert_eq!(
        line.field("moth.log.refused"),
        Some(&Value::from(vec!["moth.job.name".to_owned()]))
    );
}
