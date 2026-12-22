use http::header::{ALLOW, WWW_AUTHENTICATE};

use super::*;
use crate::answer::Answer;
use crate::log::{Line, kept};
use crate::taken::tests::announcing;

/// What `pipeline` answers `answer` to a `method` of `/notes/{id}` with the
/// id `id`.
fn finished(
    pipeline: &Pipeline,
    answer: impl Answer,
    method: &Method,
    id: Option<&str>,
) -> Response {
    let id = id.map(|id| RequestId(id.to_owned()));
    let said = Said {
        method,
        routed: "/notes/{id}",
        id: id.as_ref(),
    };
    pipeline.finish(answer.answer(), &said)
}

#[test]
fn each_stage_is_named_in_snake_case() {
    let names: Vec<&str> = [
        Stage::Problems,
        Stage::RequestIds,
        Stage::Logs,
        Stage::BodyLimit,
    ]
    .into_iter()
    .map(Stage::name)
    .collect();
    assert_eq!(names, ["problems", "request_ids", "logs", "body_limit"]);
}

#[test]
fn the_body_limit_is_a_mebibyte_unless_an_application_sets_its_own() {
    assert_eq!(Limits::new().most_body(), 1_048_576);
    assert_eq!(Limits::default(), Limits::new());
    assert_eq!(Limits::new().body(3).most_body(), 3);
}

#[test]
fn a_form_in_parts_is_read_within_the_readers_limits_unless_an_application_sets_its_own() {
    use lunarlight_http::multipart::Limits as MultipartLimits;

    assert_eq!(Limits::new().most_multipart(), MultipartLimits::new());
    let own = MultipartLimits::new().parts(2);
    let limits = Limits::new().multipart(own);
    assert_eq!(limits.most_multipart(), own);
    assert_ne!(limits, Limits::new());
    assert_eq!(limits.most_body(), Limits::new().most_body());
}

#[test]
fn a_body_longer_than_the_limit_or_announced_so_is_refused() {
    let mut pipeline = Pipeline::new();
    pipeline.limits = Limits::new().body(4);
    let none = HeaderMap::new();
    assert_eq!(pipeline.oversized(&none, 4), None);
    assert_eq!(
        pipeline.oversized(&none, 5),
        Some(Refusal::TooLarge { most: 4 })
    );
    assert_eq!(pipeline.oversized(&announcing("4"), 0), None);
    assert_eq!(
        pipeline.oversized(&announcing("5"), 0),
        Some(Refusal::TooLarge { most: 4 })
    );
    assert_eq!(pipeline.oversized(&announcing("five"), 0), None);
    pipeline.take_out(Stage::BodyLimit);
    assert_eq!(pipeline.oversized(&announcing("5"), 5), None);
}

#[test]
fn a_stage_taken_out_twice_is_out_once() {
    let mut pipeline = Pipeline::new();
    pipeline.take_out(Stage::Problems);
    pipeline.take_out(Stage::Problems);
    assert!(!pipeline.is_on(Stage::Problems));
    assert!(pipeline.is_on(Stage::Logs));
    assert_eq!(pipeline.without, [Stage::Problems]);
}

#[test]
fn a_request_has_an_id_only_where_ids_are_on() {
    let mut pipeline = Pipeline::new();
    assert_eq!(
        pipeline.id(&HeaderMap::new()).map(|id| id.0),
        Some("1".to_owned())
    );
    pipeline.take_out(Stage::RequestIds);
    assert_eq!(pipeline.id(&HeaderMap::new()), None);
}

#[test]
fn the_answer_carries_the_request_s_id_and_is_logged_with_it() {
    let (lines, sink) = kept();
    let mut pipeline = Pipeline::new();
    pipeline.logs = Arc::new(Logs::new().to(sink));
    let response = finished(&pipeline, "made", &Method::POST, Some("r-7"));
    assert_eq!(response.headers().get("x-request-id").unwrap(), "r-7");
    let lines = lines.lock().unwrap();
    assert_eq!(lines.len(), 1);
    let line = lines.first().unwrap();
    assert_eq!(line.to_string(), "info r-7 POST /notes/{id} answered 200");
}

#[test]
fn a_refusal_is_a_blank_problem_document_and_logged_beside_its_request() {
    let (lines, sink) = kept();
    let mut pipeline = Pipeline::new();
    pipeline.logs = Arc::new(Logs::new().to(sink));
    let refusal = Refusal::MethodNotAllowed {
        allowed: vec![Method::GET],
    };
    let response = finished(&pipeline, refusal.clone(), &Method::PUT, None);
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(response.headers().get(ALLOW).unwrap(), "GET");
    assert_eq!(
        response.headers().get(CONTENT_TYPE).unwrap(),
        "application/problem+json"
    );
    assert_eq!(response.body(), document::blank(&refusal).as_bytes());
    let texts: Vec<String> = lines
        .lock()
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        texts,
        [
            "info PUT /notes/{id} answered 405".to_owned(),
            format!("info refused as method_not_allowed: {refusal}"),
        ]
    );
}

/// A refusal of a feature crate's, with its cause and its challenge.
fn unpassed() -> Refusal {
    let refused = crate::FeatureRefusal::new(
        "the request carries no pass",
        "no_pass",
        StatusCode::UNAUTHORIZED,
    );
    Refusal::from(
        refused
            .because(Some("expired"))
            .header(WWW_AUTHENTICATE, HeaderValue::from_static("Pass")),
    )
}

#[test]
fn a_feature_crate_s_refusal_is_answered_and_logged_as_the_core_s() {
    let (lines, sink) = kept();
    let mut pipeline = Pipeline::new();
    pipeline.logs = Arc::new(Logs::new().to(sink));
    let response = finished(&pipeline, unpassed(), &Method::GET, None);
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(response.headers().get(WWW_AUTHENTICATE).unwrap(), "Pass");
    assert_eq!(
        response.body(),
        br#"{"type":"about:blank","title":"Unauthorized","status":401,"detail":"the request carries no pass","kind":"no_pass"}"#
    );
    let texts: Vec<String> = lines
        .lock()
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        texts,
        [
            "info GET /notes/{id} answered 401",
            "info refused as no_pass: the request carries no pass (expired)",
        ]
    );
    pipeline.take_out(Stage::Problems);
    let bare = finished(&pipeline, unpassed(), &Method::GET, None);
    assert_eq!(bare.body(), b"");
    assert_eq!(bare.headers().get(WWW_AUTHENTICATE).unwrap(), "Pass");
}

#[test]
fn a_refusal_of_the_application_s_fault_is_logged_as_an_error() {
    let (lines, sink) = kept();
    let mut pipeline = Pipeline::new();
    pipeline.logs = Arc::new(Logs::new().to(sink));
    let refusal = Refusal::Unnamed {
        name: "id".to_owned(),
    };
    let response = finished(&pipeline, refusal, &Method::GET, None);
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let levels: Vec<Level> = lines.lock().unwrap().iter().map(Line::level).collect();
    assert_eq!(levels, [Level::Info, Level::Error]);
}

#[test]
fn with_problems_out_a_refusal_is_its_status_alone() {
    let mut pipeline = Pipeline::new();
    pipeline.take_out(Stage::Problems);
    let refusal = Refusal::MethodNotAllowed {
        allowed: vec![Method::GET],
    };
    let response = finished(&pipeline, refusal, &Method::PUT, None);
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(response.body(), b"");
    assert!(response.headers().get(CONTENT_TYPE).is_none());
    assert_eq!(response.headers().get(ALLOW).unwrap(), "GET");
}

#[test]
fn with_logs_out_nothing_is_written() {
    let (lines, sink) = kept();
    let mut pipeline = Pipeline::new();
    pipeline.logs = Arc::new(Logs::new().to(sink));
    pipeline.take_out(Stage::Logs);
    let _response = finished(&pipeline, Refusal::NotFound, &Method::GET, Some("r-1"));
    assert!(lines.lock().unwrap().is_empty());
}

#[test]
fn the_answer_to_a_head_has_no_body() {
    let pipeline = Pipeline::new();
    let response = finished(&pipeline, "made", &Method::HEAD, None);
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.body(), b"");
    let refused = finished(&pipeline, Refusal::NotFound, &Method::HEAD, None);
    assert_eq!(refused.body(), b"");
}

#[test]
fn an_answer_logged_at_a_server_error_is_an_error() {
    assert_eq!(level(StatusCode::INTERNAL_SERVER_ERROR), Level::Error);
    assert_eq!(level(StatusCode::SERVICE_UNAVAILABLE), Level::Error);
    assert_eq!(level(StatusCode::NOT_FOUND), Level::Info);
    assert_eq!(level(StatusCode::OK), Level::Info);
}

#[cfg(feature = "problem")]
mod problems {
    use std::time::Duration;

    use lunarlight_problem::{Explain, Problem};

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        CLOSED = "ACME-2" {
            status: 503,
            severity: Warning,
            title: "Closed",
            docs: "It opens at eight.",
        },
        GONE = "ACME-3" { status: 404, title: "Gone", docs: "It is not there." },
    }

    /// A problem of a closed shop, to be asked again in a while.
    fn closed() -> Problem {
        Problem::new(
            CLOSED,
            "The shop is closed.",
            "No orders.",
            "Come back later.",
        )
        .with_detail("closed at 18:00")
        .with_retry_after(Duration::from_secs(90))
    }

    #[test]
    fn a_problem_is_its_document_with_its_status_and_its_wait() {
        let (lines, sink) = kept();
        let mut pipeline = Pipeline::new();
        pipeline.logs = Arc::new(Logs::new().to(sink));
        let response = finished(&pipeline, closed(), &Method::POST, Some("r-9"));
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers().get(RETRY_AFTER).unwrap(), "90");
        assert_eq!(
            response.headers().get(CONTENT_TYPE).unwrap(),
            "application/problem+json"
        );
        assert_eq!(response.body(), closed().document().as_bytes());
        let lines = lines.lock().unwrap();
        let told = lines.get(1).unwrap();
        assert_eq!(told.level(), Level::Error);
        assert_eq!(told.text(), "ACME-2: The shop is closed. (closed at 18:00)");
        assert_eq!(told.id(), Some("r-9"));
    }

    #[test]
    fn a_problem_with_no_detail_is_logged_as_its_code_and_what_happened() {
        let (lines, sink) = kept();
        let mut pipeline = Pipeline::new();
        pipeline.logs = Arc::new(Logs::new().to(sink));
        let gone = Problem::new(GONE, "It is gone.", "Nothing to show.", "Look elsewhere.");
        let response = finished(&pipeline, gone, &Method::GET, None);
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert!(response.headers().get(RETRY_AFTER).is_none());
        let lines = lines.lock().unwrap();
        assert_eq!(lines.get(1).unwrap().text(), "ACME-3: It is gone.");
        assert_eq!(lines.get(1).unwrap().level(), Level::Info);
    }

    #[test]
    fn with_problems_out_a_problem_is_its_status_and_its_wait_alone() {
        let mut pipeline = Pipeline::new();
        pipeline.take_out(Stage::Problems);
        let response = finished(&pipeline, closed(), &Method::POST, None);
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.body(), b"");
        assert_eq!(response.headers().get(RETRY_AFTER).unwrap(), "90");
    }

    #[test]
    fn a_refusal_the_application_names_a_code_for_is_its_own_problem() {
        let mut pipeline = Pipeline::new();
        pipeline.explainer = Some(Arc::new(|refusal: &Refusal| {
            matches!(refusal, Refusal::MethodNotAllowed { .. })
                .then(|| refusal.explain(GONE).answer())
        }));
        let refusal = Refusal::MethodNotAllowed {
            allowed: vec![Method::GET],
        };
        let response = finished(&pipeline, refusal.clone(), &Method::PUT, None);
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(response.headers().get(ALLOW).unwrap(), "GET");
        assert_eq!(response.body(), refusal.explain(GONE).document().as_bytes());
        let unnamed = finished(&pipeline, Refusal::Text, &Method::PUT, None);
        assert_eq!(unnamed.body(), document::blank(&Refusal::Text).as_bytes());
    }

    #[test]
    fn a_feature_crate_s_refusal_named_a_code_keeps_its_headers() {
        let mut pipeline = Pipeline::new();
        pipeline.explainer = Some(Arc::new(|refusal: &Refusal| {
            (refusal.kind() == "no_pass").then(|| refusal.explain(GONE).answer())
        }));
        let response = finished(&pipeline, unpassed(), &Method::GET, None);
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(response.headers().get(WWW_AUTHENTICATE).unwrap(), "Pass");
        assert_eq!(
            response.body(),
            unpassed().explain(GONE).document().as_bytes()
        );
    }
}
