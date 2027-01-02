use http::header::{ALLOW, CONTENT_TYPE, RETRY_AFTER, WWW_AUTHENTICATE};
use http::{HeaderName, Request};

use lunarlight_testkit::StoppedClock;
use lunarlight_trace::Value;

use super::*;
use crate::App;
use crate::answer::Answer;
use crate::document;
use crate::forms::level;
use crate::log::kept;
use crate::taken::tests::announcing;
use crate::testing::answered;
use lunarlight_log::Line;

/// The head of a request, for what writes a refusal.
fn head() -> Parts {
    http::Request::new(()).into_parts().0
}

/// What `pipeline` answers `answer` to a `method` of `/notes/{id}` with the
/// id `id`.
fn finished(
    pipeline: &Pipeline,
    answer: impl Answer,
    method: &Method,
    id: Option<&str>,
) -> Response {
    let id = id.map(|id| RequestId(id.to_owned()));
    let head = head();
    let said = Said {
        method,
        path: "/notes/7",
        route: Some("/notes/{id}"),
        logger: &pipeline.logger(id.as_ref(), None),
        began: None,
        reader: None,
        head: Some(&head),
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
        Stage::SecurityHeaders,
        Stage::Compression,
    ]
    .into_iter()
    .map(Stage::name)
    .collect();
    assert_eq!(
        names,
        [
            "problems",
            "request_ids",
            "logs",
            "body_limit",
            "security_headers",
            "compression"
        ]
    );
}

#[test]
fn the_body_limit_is_a_mebibyte_unless_an_application_sets_its_own() {
    assert_eq!(Limits::new().most_body(), 1_048_576);
    assert_eq!(Limits::default(), Limits::new());
    assert_eq!(Limits::new().body(3).most_body(), 3);
}

#[test]
fn a_body_that_goes_by_in_pieces_has_bounds_of_its_own_either_way() {
    let usual = StreamBounds::usual();
    let limits = Limits::new();
    assert_eq!((limits.most_read(), limits.most_written()), (usual, usual));
    let bounds = StreamBounds::new(4, std::time::Duration::from_secs(1));
    let read = limits.reading(bounds);
    assert_eq!((read.most_read(), read.most_written()), (bounds, usual));
    let written = limits.writing(bounds);
    assert_eq!(
        (written.most_read(), written.most_written()),
        (usual, bounds)
    );
    let mut pipeline = Pipeline::new();
    pipeline.limits = read;
    assert_eq!(pipeline.outsized(&HeaderMap::new()), None);
    assert_eq!(pipeline.outsized(&announcing("4")), None);
    assert_eq!(
        pipeline.outsized(&announcing("5")),
        Some(Refusal::TooLarge { most: 4 })
    );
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

/// Each line a pipeline writes of `answer` to a `method` of `/notes/7`
/// that `route` answered and that began at `began`.
fn logged(
    clock: Option<&StoppedClock>,
    answer: impl Answer,
    method: &[u8],
    route: Option<&str>,
    began: Option<&str>,
) -> Vec<Line> {
    let (lines, sink) = kept();
    let mut logs = Logs::new().to(sink);
    if let Some(clock) = clock {
        logs = logs.timed(Arc::new(clock.clone()));
    }
    let mut pipeline = Pipeline::new();
    pipeline.logs = Arc::new(logs);
    let said = Said {
        method: &Method::from_bytes(method).unwrap(),
        path: "/notes/7",
        route,
        logger: &pipeline.logger(None, None),
        began: began.map(|began| began.parse().unwrap()),
        reader: None,
        head: None,
    };
    let _response = pipeline.finish(answer.answer(), &said);
    let lines = lines.lock().unwrap();
    lines.clone()
}

#[test]
fn a_request_s_line_says_its_method_its_route_and_its_status_as_http_s_conventions_do() {
    let lines = logged(None, "made", b"POST", Some("/notes/{id}"), None);
    let told: Vec<_> = lines.iter().map(Line::attributes).collect();
    assert_eq!(
        told,
        [[
            ("http.request.method", Value::from("POST")),
            ("http.route", Value::from("/notes/{id}")),
            ("http.response.status_code", Value::from(200)),
        ]]
    );
    // A method of a client's own is told as one, and a path is not told.
    let lines = logged(None, Refusal::Unwritten, b"BREW", None, None);
    let told: Vec<_> = lines.iter().map(Line::attributes).collect();
    assert_eq!(
        told,
        [
            vec![
                ("http.request.method", Value::from("_OTHER")),
                ("http.request.method_original", Value::from("BREW")),
                ("http.response.status_code", Value::from(500)),
                ("error.type", Value::from("500")),
            ],
            vec![("error.type", Value::from("unwritten"))],
        ]
    );
}

#[test]
fn a_request_s_line_says_how_long_it_took_where_the_application_has_a_clock() {
    let clock = StoppedClock::at("2026-12-14T09:00:01.5Z".parse().unwrap());
    let took = |clock: Option<&StoppedClock>, began: Option<&str>| {
        let lines = logged(clock, "made", b"GET", None, began);
        let line = lines.first().unwrap();
        line.field("moth.request.duration").cloned()
    };
    let clock = Some(&clock);
    let began = Some("2026-12-14T09:00:00Z");
    assert_eq!(took(clock, began), Some(Value::from(1.5)));
    let at_once = Some("2026-12-14T09:00:01.5Z");
    assert_eq!(took(clock, at_once), Some(Value::from(0.0)));
    // A clock set back meanwhile says nothing of it.
    assert_eq!(took(clock, Some("2026-12-14T09:00:02Z")), None);
    assert_eq!(took(clock, None), None);
    assert_eq!(took(None, began), None);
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
    assert_eq!(response.body(), document::blank(&refusal, None).as_bytes());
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
    let refusal = Refusal::Unwritten;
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
    let app = App::new(()).get("/", || async { "made" }).unwrap();
    for (path, status) in [("/", StatusCode::OK), ("/nowhere", StatusCode::NOT_FOUND)] {
        let request = Request::head(path).body(Vec::new()).unwrap();
        let response = answered(&app, request);
        assert_eq!(response.status(), status);
        assert_eq!(response.body(), b"", "{path}");
    }
}

#[test]
fn an_answer_logged_at_a_server_error_is_an_error() {
    assert_eq!(level(StatusCode::INTERNAL_SERVER_ERROR), Level::Error);
    assert_eq!(level(StatusCode::SERVICE_UNAVAILABLE), Level::Error);
    assert_eq!(level(StatusCode::NOT_FOUND), Level::Info);
    assert_eq!(level(StatusCode::OK), Level::Info);
}

/// A page of `status` that names an `Allow`, a `Retry-After` and a
/// challenge of its own, each twice, and a header no refusal has.
fn page(status: StatusCode) -> Option<Response> {
    let mut page = http::Response::builder()
        .status(status)
        .header("x-page", "own");
    for name in [ALLOW, RETRY_AFTER, WWW_AUTHENTICATE] {
        page = page.header(name.clone(), "9").header(name, "10");
    }
    page.body(b"a page".to_vec()).ok()
}

/// Each value of the header `name` of `response`, in order.
fn values(response: &Response, name: HeaderName) -> Vec<&HeaderValue> {
    response.headers().get_all(name).iter().collect()
}

#[test]
fn a_refusal_the_application_writes_is_sent_as_written_and_logged_as_refused() {
    let (lines, sink) = kept();
    let mut pipeline = Pipeline::new();
    pipeline.logs = Arc::new(Logs::new().to(sink));
    pipeline.writer = Some(Arc::new(
        |refusal: &Refusal, _: &Parts, _: Option<&dyn Reader>| {
            matches!(refusal, Refusal::MethodNotAllowed { .. })
                .then(|| page(StatusCode::IM_A_TEAPOT))
                .flatten()
        },
    ));
    let refusal = || Refusal::MethodNotAllowed {
        allowed: vec![Method::GET],
    };
    let response = finished(&pipeline, refusal(), &Method::PUT, Some("r-1"));
    assert_eq!(response.status(), StatusCode::IM_A_TEAPOT);
    assert_eq!(response.body(), b"a page");
    assert_eq!(response.headers()["x-page"], "own");
    assert_eq!(response.headers()["x-request-id"], "r-1");
    assert_eq!(values(&response, ALLOW), ["GET"]);
    // A refusal that has no such header leaves the application's.
    assert_eq!(values(&response, RETRY_AFTER), ["9", "10"]);
    let texts: Vec<String> = lines
        .lock()
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        texts,
        [
            "info r-1 PUT /notes/{id} answered 418".to_owned(),
            format!("info r-1 refused as method_not_allowed: {}", refusal()),
        ]
    );
    let head = finished(&pipeline, refusal(), &Method::HEAD, None);
    assert_eq!(head.status(), StatusCode::IM_A_TEAPOT);
    let unwritten = finished(&pipeline, Refusal::Text, &Method::PUT, None);
    assert_eq!(
        unwritten.body(),
        document::blank(&Refusal::Text, None).as_bytes()
    );
}

#[test]
fn a_refusal_of_a_request_nobody_kept_is_not_the_application_s_to_write() {
    let mut pipeline = Pipeline::new();
    pipeline.writer = Some(Arc::new(
        |_: &Refusal, _: &Parts, _: Option<&dyn Reader>| page(StatusCode::OK),
    ));
    let said = Said {
        method: &Method::GET,
        path: "/",
        route: None,
        logger: &pipeline.logger(None, None),
        began: None,
        reader: None,
        head: None,
    };
    let response = pipeline.finish(Refusal::Text.answer(), &said);
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[test]
fn a_refusal_is_written_by_the_application_with_problems_out_too() {
    let mut pipeline = Pipeline::new();
    pipeline.take_out(Stage::Problems);
    pipeline.writer = Some(Arc::new(
        |refusal: &Refusal, _: &Parts, _: Option<&dyn Reader>| page(refusal.status()),
    ));
    let response = finished(&pipeline, Refusal::Text, &Method::PUT, None);
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(response.body(), b"a page");
}

#[test]
fn each_challenge_of_a_feature_crate_s_refusal_takes_the_place_of_the_page_s() {
    let mut pipeline = Pipeline::new();
    pipeline.writer = Some(Arc::new(
        |refusal: &Refusal, _: &Parts, _: Option<&dyn Reader>| page(refusal.status()),
    ));
    let refused = crate::FeatureRefusal::new("no pass", "no_pass", StatusCode::UNAUTHORIZED)
        .header(WWW_AUTHENTICATE, HeaderValue::from_static("Pass"))
        .header(WWW_AUTHENTICATE, HeaderValue::from_static("Basic"));
    let response = finished(&pipeline, Refusal::from(refused), &Method::GET, None);
    assert_eq!(values(&response, WWW_AUTHENTICATE), ["Pass", "Basic"]);
    assert_eq!(response.headers()["x-page"], "own");
    assert_eq!(response.body(), b"a page");
}

#[cfg(feature = "limit")]
#[test]
fn the_wait_of_a_rate_limit_takes_the_place_of_the_page_s() {
    let mut pipeline = Pipeline::new();
    pipeline.writer = Some(Arc::new(
        |refusal: &Refusal, _: &Parts, _: Option<&dyn Reader>| page(refusal.status()),
    ));
    let limited = Refusal::RateLimited {
        limit: None,
        wait: Some(std::time::Duration::from_secs(3)),
    };
    let response = finished(&pipeline, limited, &Method::GET, None);
    assert_eq!(values(&response, RETRY_AFTER), ["3"]);
}

#[test]
fn a_fault_of_the_application_s_is_logged_as_an_error_whatever_its_page_says() {
    let (lines, sink) = kept();
    let mut pipeline = Pipeline::new();
    pipeline.logs = Arc::new(Logs::new().to(sink));
    pipeline.writer = Some(Arc::new(
        |_: &Refusal, _: &Parts, _: Option<&dyn Reader>| page(StatusCode::OK),
    ));
    let refusal = Refusal::Unwritten;
    let response = finished(&pipeline, refusal, &Method::GET, None);
    assert_eq!(response.status(), StatusCode::OK);
    let levels: Vec<Level> = lines.lock().unwrap().iter().map(Line::level).collect();
    assert_eq!(levels, [Level::Info, Level::Error]);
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
        assert_eq!(told.field("error.type"), Some(&Value::from("ACME-2")));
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
        assert_eq!(
            unnamed.body(),
            document::blank(&Refusal::Text, None).as_bytes()
        );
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

    #[test]
    fn a_refusal_the_application_writes_is_asked_no_code() {
        let mut pipeline = Pipeline::new();
        pipeline.explainer = Some(Arc::new(|refusal: &Refusal| {
            Some(refusal.explain(GONE).answer())
        }));
        pipeline.writer = Some(Arc::new(
            |refusal: &Refusal, _: &Parts, _: Option<&dyn Reader>| {
                matches!(refusal, Refusal::Text)
                    .then(|| page(StatusCode::OK))
                    .flatten()
            },
        ));
        let written = finished(&pipeline, Refusal::Text, &Method::PUT, None);
        assert_eq!(written.body(), b"a page");
        let explained = finished(&pipeline, Refusal::Query, &Method::PUT, None);
        assert_eq!(
            explained.body(),
            Refusal::Query.explain(GONE).document().as_bytes()
        );
    }

    #[test]
    fn a_refusal_answered_under_a_code_is_logged_by_its_kind_and_by_its_code() {
        let (lines, sink) = kept();
        let mut pipeline = Pipeline::new();
        pipeline.logs = Arc::new(Logs::new().to(sink));
        pipeline.explainer = Some(Arc::new(|refusal: &Refusal| {
            Some(refusal.explain(GONE).answer())
        }));
        let response = finished(&pipeline, Refusal::Unwritten, &Method::GET, None);
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let texts: Vec<String> = lines
            .lock()
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect();
        let said = Refusal::Unwritten;
        assert_eq!(
            texts,
            [
                "info GET /notes/{id} answered 404".to_owned(),
                format!("error refused as unwritten: {said}"),
                format!("info ACME-3: The application's answer could not be written. ({said})"),
            ]
        );
    }
}
