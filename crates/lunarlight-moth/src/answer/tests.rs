use http::header::{ALLOW, CONTENT_TYPE};

use super::*;
use crate::pipeline::{Pipeline, Said};

/// The response `answer` is written as, by a pipeline with every stage on,
/// to a request with no id.
fn written_as(answer: impl Answer) -> Response {
    let pipeline = Pipeline::new();
    let said = Said {
        method: &Method::GET,
        path: "/",
        route: None,
        logger: &pipeline.logger(None, None),
        began: None,
        reader: None,
        head: None,
    };
    pipeline.finish(answer.answer(), &said)
}

/// The media type `response` says its body is, if it says one.
fn media_of(response: &Response) -> Option<&str> {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
}

#[test]
fn a_text_answers_200_as_plain_text() {
    for response in [written_as("hello"), written_as("hello".to_owned())] {
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(media_of(&response), Some("text/plain; charset=utf-8"));
        assert_eq!(response.body(), b"hello");
    }
}

#[test]
fn bytes_answer_200_as_an_octet_stream() {
    let response = written_as(vec![0_u8, 255]);
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(media_of(&response), Some("application/octet-stream"));
    assert_eq!(response.body(), &[0_u8, 255]);
}

#[test]
fn a_status_answers_with_no_body_and_nothing_answers_204() {
    let accepted = written_as(StatusCode::ACCEPTED);
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    assert_eq!(accepted.body(), b"");
    assert!(accepted.headers().is_empty());
    let nothing = written_as(());
    assert_eq!(nothing.status(), StatusCode::NO_CONTENT);
    assert_eq!(nothing.body(), b"");
}

#[test]
fn a_response_is_sent_as_it_is() {
    let mut response = Response::new(b"made".to_vec());
    *response.status_mut() = StatusCode::CREATED;
    response
        .headers_mut()
        .insert("x-made", HeaderValue::from_static("yes"));
    let sent = written_as(response);
    assert_eq!(sent.status(), StatusCode::CREATED);
    assert_eq!(sent.body(), b"made");
    assert_eq!(sent.headers().get("x-made").unwrap(), "yes");
}

#[test]
fn a_status_beside_an_answer_is_its_response_s_and_leaves_a_refusal_s() {
    let made = written_as((StatusCode::CREATED, "made"));
    assert_eq!(made.status(), StatusCode::CREATED);
    assert_eq!(made.body(), b"made");
    let refused = written_as((StatusCode::CREATED, Refusal::Text));
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
}

#[test]
fn a_result_answers_as_whichever_it_holds() {
    let fine: Result<&str, Refusal> = Ok("fine");
    assert_eq!(written_as(fine).body(), b"fine");
    let refused: Result<&str, Refusal> = Err(Refusal::NotFound);
    assert_eq!(written_as(refused).status(), StatusCode::NOT_FOUND);
}

#[test]
fn a_refusal_answers_its_status_and_a_405_names_its_methods() {
    let missing = written_as(Refusal::NotFound);
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    assert!(missing.headers().get(ALLOW).is_none());
    let unallowed = written_as(Refusal::MethodNotAllowed {
        allowed: vec![Method::GET, Method::HEAD, Method::POST],
    });
    assert_eq!(unallowed.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(unallowed.headers().get(ALLOW).unwrap(), "GET, HEAD, POST");
}

#[test]
fn an_answered_answers_itself() {
    let answered = "same".answer();
    assert_eq!(written_as(answered).body(), b"same");
}

#[test]
fn an_answer_shows_its_status_or_its_refusal_and_never_a_body() {
    let shown = format!("{:?}", "a secret".answer());
    assert_eq!(shown, "Answered { status: 200, .. }");
    let refused = format!("{:?}", Refusal::Text.answer());
    assert_eq!(refused, "Answered { refusal: Text, .. }");
}

#[cfg(feature = "problem")]
mod problems {
    use lunarlight_problem::Problem;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        SHIPPED = "ACME-1" { status: 409, title: "Shipped", docs: "It has shipped." },
    }

    #[test]
    fn a_problem_shows_its_code_alone_and_keeps_its_own_status() {
        let problem = Problem::new(SHIPPED, "It shipped.", "Too late.", "Return it.");
        let shown = format!("{:?}", problem.clone().answer());
        assert_eq!(shown, "Answered { problem: Code(ACME-1), .. }");
        let beside = written_as((StatusCode::CREATED, problem));
        assert_eq!(beside.status(), StatusCode::CONFLICT);
    }
}

#[test]
fn an_answer_is_given_a_header_and_a_refusal_is_not() {
    let csv = HeaderValue::from_static("text/csv");
    let answer = "a,b".answer().header(CONTENT_TYPE, csv.clone());
    assert_eq!(media_of(&written_as(answer)), Some("text/csv"));
    let refused = Refusal::NotFound.answer().header(CONTENT_TYPE, csv);
    assert_ne!(media_of(&written_as(refused)), Some("text/csv"));
}
