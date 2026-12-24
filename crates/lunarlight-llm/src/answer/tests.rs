use serde_json::json;

use super::*;

fn schema() -> Schema {
    Schema::new(json!({
        "type": "object",
        "properties": { "title": { "type": "string" } },
        "required": ["title"],
        "additionalProperties": false
    }))
    .unwrap()
}

fn said(text: &str) -> Said {
    Said {
        text: Some(text.to_owned()),
        stop: Some("end_turn".to_owned()),
        usage: Some(Usage {
            input: 10,
            output: 4,
        }),
        model: Some("model-1".to_owned()),
    }
}

#[test]
fn an_answer_that_meets_the_schema_is_kept_with_what_it_cost() {
    let answer = said(r#"{"title":"Hi"}"#)
        .answer(&schema(), &Limits::default())
        .unwrap();
    assert_eq!(answer.value(), &json!({ "title": "Hi" }));
    assert_eq!(
        answer.usage(),
        Some(Usage {
            input: 10,
            output: 4
        })
    );
    assert_eq!(
        (answer.stop(), answer.model()),
        (Some("end_turn"), Some("model-1"))
    );
    assert_eq!(answer.into_value(), json!({ "title": "Hi" }));
}

#[test]
fn an_answer_that_is_no_json_or_off_the_schema_is_refused_with_its_start() {
    let limits = Limits::default().excerpt(5);
    for (text, kind) in [
        ("I think the title is Hi", Kind::NotJson),
        ("", Kind::NotJson),
        (r#"{"title":"a","title":"b"}"#, Kind::NotJson),
        (r#"{"title":1}"#, Kind::OffSchema),
    ] {
        let error = said(text).answer(&schema(), &limits).unwrap_err();
        assert_eq!(error.reason(), kind, "{text}");
        assert_eq!(error.usage().map(|usage| usage.output), Some(4));
        assert_eq!(error.stop(), Some("end_turn"));
        let start: String = text.chars().take(5).collect();
        assert_eq!(
            error.said().map(Quoted::as_str),
            (!start.is_empty()).then_some(start.as_str())
        );
    }
    let off = said(r#"{"title":1}"#)
        .answer(&schema(), &limits)
        .unwrap_err();
    assert_eq!((off.at(), off.keyword()), (Some("/title"), Some("type")));
    let none = Said::default().answer(&schema(), &limits).unwrap_err();
    assert_eq!(none.reason(), Kind::NotJson);
}

#[test]
fn an_answer_nested_past_the_depth_is_too_deep() {
    let deep = format!("{}{}", "[".repeat(4), "]".repeat(4));
    let limits = Limits::default().depth(3);
    let error = said(&deep).answer(&schema(), &limits).unwrap_err();
    assert_eq!(error.reason(), Kind::TooDeep);
    assert_eq!(
        json(&deep, &Limits::default().depth(4)).unwrap(),
        json!([[[[]]]])
    );
    assert_eq!(
        json("[1]", &Limits::default().answer(2)),
        Err(Kind::TooLong)
    );
    assert_eq!(
        json("[1]", &Limits::default().answer(3)).unwrap(),
        json!([1])
    );
}

#[test]
fn an_answer_either_reader_refuses_for_another_reason_is_malformed() {
    let limits = Limits::default();
    let refused = [
        // A key twice, in the value itself and within it.
        r#"{"a":1,"a":2}"#,
        r#"[{"a":{"b":1,"b":2}}]"#,
        // What the value's reader refuses of what the bounded one takes.
        "\u{feff}{}",
        "1e999",
        // No JSON, and more than one value.
        "",
        "{",
        "{} {}",
    ];
    for text in refused {
        assert_eq!(json(text, &limits), Err(Kind::Malformed), "{text}");
    }
    assert_eq!(json(" {\"a\":[1.5]}\n", &limits), Ok(json!({ "a": [1.5] })));
}

#[test]
fn a_quote_is_the_shared_excerpt_within_the_limits() {
    let limits = Limits::default().excerpt(20);
    let said = "the key is password=hunter2hunter2 and more";
    let kept = quoted(said, &limits).unwrap();
    assert!(!kept.as_str().contains("hunter2"), "{kept}");
    assert_eq!(kept, Quoted::excerpt(said, 20));
    assert_eq!(quoted("  ", &limits), None);
    assert_eq!(quoted("said", &Limits::default().excerpt(0)), None);
    assert_eq!(
        quoted(&"é".repeat(500), &Limits::default())
            .unwrap()
            .as_str()
            .chars()
            .count(),
        crate::MOST_EXCERPT
    );
}

#[test]
fn the_deepest_depth_a_caller_sets_is_read_whole() {
    let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let deepest = Limits::default().depth(1_000);
    assert_eq!(deepest.most_depth(), crate::MOST_DEPTH_SET);
    assert!(json(&nested(crate::MOST_DEPTH_SET), &deepest).is_ok());
    assert_eq!(
        json(&nested(crate::MOST_DEPTH_SET + 1), &deepest),
        Err(Kind::TooDeep)
    );
}

#[test]
fn a_stop_that_is_no_word_is_not_kept() {
    let kept = |stop: &str| {
        let mut said = said(r#"{"title":"Hi"}"#);
        said.stop = Some(stop.to_owned());
        said.answer(&schema(), &Limits::default())
            .unwrap()
            .stop()
            .map(str::to_owned)
    };
    assert_eq!(kept("end_turn").as_deref(), Some("end_turn"));
    assert_eq!(kept("model.v1-2").as_deref(), Some("model.v1-2"));
    for stop in [
        "",
        "two words",
        "password=hunter2",
        &"s".repeat(MOST_STOP + 1),
    ] {
        assert_eq!(kept(stop), None, "{stop}");
    }
    assert_eq!(
        kept(&"s".repeat(MOST_STOP)).map(|stop| stop.len()),
        Some(MOST_STOP)
    );
    let mut long = said("no json");
    long.stop = Some("x".repeat(100_000));
    let error = long.answer(&schema(), &Limits::default()).unwrap_err();
    assert_eq!(error.stop(), None);
    assert!(error.to_string().len() < 1_000);
}

#[test]
fn an_answer_too_costly_to_check_keeps_what_it_cost() {
    let error = said(r#"{"title":"Hi"}"#)
        .answer(&schema(), &Limits::default().steps(1))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooCostly);
    assert_eq!((error.at(), error.keyword()), (None, None));
    assert_eq!(error.usage().map(|usage| usage.output), Some(4));
}
