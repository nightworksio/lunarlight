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
}

#[test]
fn an_excerpt_withholds_a_credential_before_it_is_cut() {
    let limits = Limits::default().excerpt(20);
    let quoted = excerpt("the key is password=hunter2hunter2 and more", &limits).unwrap();
    assert!(!quoted.as_str().contains("hunter2"), "{quoted}");
    assert!(quoted.as_str().chars().count() <= 20);
    assert_eq!(excerpt("  ", &limits), None);
    assert_eq!(excerpt("said", &Limits::default().excerpt(0)), None);
    assert_eq!(
        excerpt(&"é".repeat(500), &Limits::default())
            .unwrap()
            .as_str()
            .chars()
            .count(),
        crate::MOST_EXCERPT
    );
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

#[test]
fn the_deepest_depth_a_caller_sets_is_read_whole() {
    let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let deepest = Limits::default().depth(1_000);
    assert_eq!(deepest.depth_read(), crate::MOST_DEPTH_SET);
    assert!(json(&nested(crate::MOST_DEPTH_SET), &deepest).is_ok());
    assert_eq!(
        json(&nested(crate::MOST_DEPTH_SET + 1), &deepest),
        Err(Kind::TooDeep)
    );
}
