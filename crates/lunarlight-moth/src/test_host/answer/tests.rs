use http::StatusCode;
use serde_json::json;

use super::*;
use crate::answer::{Answer, Outcome};
use crate::{File, Redirect};

/// An answer of `status`, with `headers` and `body`.
fn answer(status: u16, headers: &[(&str, &str)], body: impl Into<Vec<u8>>) -> TestAnswer {
    let mut response = Response::new(body.into());
    *response.status_mut() = StatusCode::from_u16(status).unwrap();
    for (name, value) in headers {
        let name = http::HeaderName::try_from(*name).unwrap();
        response
            .headers_mut()
            .append(name, (*value).try_into().unwrap());
    }
    TestAnswer::new(response)
}

/// A problem document of `status`, whose body is `body`.
fn problem(status: u16, body: &Value) -> TestAnswer {
    let said = [("content-type", "application/problem+json")];
    answer(status, &said, body.to_string())
}

/// What `check` expected, where it is unmet.
fn expected(check: Result<&TestAnswer, Unmet>) -> Option<String> {
    check.err().map(|unmet| unmet.expected().to_owned())
}

/// What `expected` of a check that holds: nothing.
const HOLDS: Option<String> = None;

#[test]
fn a_check_that_holds_answers_the_answer_itself_for_the_next_check() {
    let answer = answer(201, &[("x-a", "1")], "made");
    let last = answer
        .status(201)
        .unwrap()
        .header("x-a", "1")
        .unwrap()
        .text("made")
        .unwrap();
    assert!(std::ptr::eq(last, &raw const answer));
    assert_eq!(answer.response().status(), 201);
    assert_eq!(
        format!("{answer:?}"),
        "TestAnswer { status: 201, bytes: 4, .. }"
    );
    assert_eq!(answer.into_response().into_body(), b"made");
}

#[test]
fn a_status_holds_where_it_is_the_answers() {
    let answer = answer(404, &[], "");
    assert_eq!(expected(answer.status(404)), HOLDS);
    assert_eq!(
        expected(answer.status(200)),
        Some("expected the status 200".to_owned())
    );
    assert_eq!(
        expected(answer.status(405)),
        Some("expected the status 405".to_owned())
    );
}

#[test]
fn a_header_holds_where_one_of_its_values_is_the_one_expected() {
    let answer = answer(
        200,
        &[("vary", "accept"), ("Vary", "origin"), ("x-a", "")],
        "",
    );
    assert_eq!(expected(answer.header("vary", "accept")), HOLDS);
    assert_eq!(expected(answer.header("VARY", "origin")), HOLDS);
    assert_eq!(expected(answer.header("x-a", "")), HOLDS);
    assert_eq!(
        expected(answer.header("vary", "accept, origin")),
        Some("expected the header vary: accept, origin".to_owned())
    );
    assert_eq!(
        expected(answer.header("x-b", "")),
        Some("expected the header x-b: ".to_owned())
    );
    assert_eq!(
        expected(answer.header("no header", "a")),
        Some("expected the header no header: a".to_owned())
    );
}

#[test]
fn no_header_holds_where_the_answer_has_none_of_the_name() {
    let answer = answer(200, &[("x-a", "")], "");
    assert_eq!(expected(answer.no_header("x-b")), HOLDS);
    assert_eq!(expected(answer.no_header("no header")), HOLDS);
    assert_eq!(
        expected(answer.no_header("X-A")),
        Some("expected no header X-A".to_owned())
    );
}

#[test]
fn a_body_holds_where_it_is_the_bytes_or_the_text_expected() {
    let answer = answer(200, &[], [0, 159, 255]);
    assert_eq!(expected(answer.body(&[0, 159, 255])), HOLDS);
    assert_eq!(
        expected(answer.body(&[0, 159])),
        Some("expected a body of these 2 bytes: [0, 159]".to_owned())
    );
    assert_eq!(
        expected(answer.body(&[])),
        Some("expected a body of these 0 bytes: []".to_owned())
    );
    assert_eq!(
        expected(answer.text("")),
        Some("expected the body \"\"".to_owned())
    );
    let said = self::answer(200, &[], "a \"b\"\n");
    assert_eq!(expected(said.text("a \"b\"\n")), HOLDS);
    assert_eq!(expected(said.body(b"a \"b\"\n")), HOLDS);
    assert_eq!(
        expected(said.text("a \"b\"")),
        Some("expected the body \"a \\\"b\\\"\"".to_owned())
    );
}

#[test]
fn a_body_is_read_as_json_and_held_to_a_value_at_a_pointer() {
    let answer = answer(200, &[], r#"{"id":7,"tags":["a","b"],"a/b":{"":null}}"#);
    assert_eq!(
        answer.json().unwrap(),
        json!({"id": 7, "tags": ["a", "b"], "a/b": {"": null}})
    );
    assert_eq!(expected(answer.json_at("/id", &json!(7))), HOLDS);
    assert_eq!(expected(answer.json_at("/tags/1", &json!("b"))), HOLDS);
    assert_eq!(expected(answer.json_at("/tags", &json!(["a", "b"]))), HOLDS);
    assert_eq!(expected(answer.json_at("/a~1b/", &Value::Null)), HOLDS);
    let whole = answer.json().unwrap();
    assert_eq!(expected(answer.json_at("", &whole)), HOLDS);
    assert_eq!(
        expected(answer.json_at("/id", &json!("7"))),
        Some("expected \"7\" at /id of the body, which holds 7".to_owned())
    );
    assert_eq!(
        expected(answer.json_at("/tags/2", &json!("c"))),
        Some("expected \"c\" at /tags/2 of the body, which holds nothing".to_owned())
    );
    assert_eq!(
        expected(answer.json_at("id", &json!(7))),
        Some("expected 7 at id of the body, which holds nothing".to_owned())
    );
    let list = self::answer(200, &[], "[1]");
    assert_eq!(
        expected(list.json_at("", &json!([]))),
        Some("expected [] at the body, which holds [1]".to_owned())
    );
}

#[test]
fn a_body_that_is_no_json_meets_no_check_of_json() {
    let answer = answer(
        200,
        &[("content-type", "application/problem+json")],
        "{\"id\":",
    );
    assert_eq!(
        answer.json().err().unwrap().expected(),
        "expected a body of JSON"
    );
    let none = Some("expected a body of JSON".to_owned());
    assert_eq!(expected(answer.json_at("", &Value::Null)), none);
    assert_eq!(expected(answer.member("id", &Value::Null)), none);
    assert_eq!(expected(answer.problem("about:blank")), none);
    assert_eq!(
        expected(answer.status(200).and_then(|answer| answer.errors(&[]))),
        Some("expected the status 422".to_owned())
    );
    assert_eq!(expected(self::answer(422, &[], "").errors(&[])), none);
}

#[test]
fn a_problem_holds_where_the_answer_is_said_to_be_one_of_the_type() {
    let body = json!({"type": "https://notes.example/problems/full", "status": 409});
    let full = "https://notes.example/problems/full";
    assert_eq!(expected(problem(409, &body).problem(full)), HOLDS);
    for said in [
        "application/problem+json; charset=utf-8",
        "Application/Problem+JSON",
    ] {
        let answer = answer(409, &[("content-type", said)], body.to_string());
        assert_eq!(expected(answer.problem(full)), HOLDS, "{said}");
    }
    assert_eq!(
        expected(problem(409, &body).problem("about:blank")),
        Some(
            "expected \"about:blank\" at /type of the body, which holds \
             \"https://notes.example/problems/full\""
                .to_owned()
        )
    );
    assert_eq!(
        expected(problem(409, &json!({"status": 409})).problem(full)),
        Some(
            "expected \"https://notes.example/problems/full\" at /type of the body, which holds \
             nothing"
                .to_owned()
        )
    );
    for said in [
        &[("content-type", "application/json")][..],
        &[("content-type", "application/problem+xml")],
        &[("content-type", "problem+json")],
        &[("x-type", "application/problem+json")],
        &[],
    ] {
        let answer = answer(409, said, body.to_string());
        assert_eq!(
            expected(answer.problem(full)),
            Some("expected a problem document".to_owned()),
            "{said:?}"
        );
    }
}

#[test]
fn a_member_holds_where_the_bodys_object_has_it_with_the_value() {
    let body = json!({"type": "about:blank", "kind": "invalid_body", "errors_cut": false});
    let answer = problem(422, &body);
    assert_eq!(
        expected(answer.member("kind", &json!("invalid_body"))),
        HOLDS
    );
    assert_eq!(expected(answer.member("errors_cut", &json!(false))), HOLDS);
    assert_eq!(
        expected(answer.member("errors_cut", &json!(true))),
        Some("expected the member errors_cut to be true, and it is false".to_owned())
    );
    assert_eq!(
        expected(answer.member("errors", &json!([]))),
        Some("expected the member errors to be [], and there is none".to_owned())
    );
    // A member is one of the body's own, and no pointer into it.
    assert_eq!(
        expected(answer.member("/kind", &json!("invalid_body"))),
        Some("expected the member /kind to be \"invalid_body\", and there is none".to_owned())
    );
    assert_eq!(
        expected(self::answer(200, &[], "[1]").member("0", &json!(1))),
        Some("expected the member 0 to be 1, and there is none".to_owned())
    );
}

#[test]
fn the_errors_of_a_422_hold_where_they_are_the_places_expected_in_their_order() {
    let errors = json!([
        {"pointer": "/text", "reason": "minLength"},
        {"pointer": "/tags/1", "reason": "type"},
    ]);
    let body = json!({"type": "about:blank", "errors": errors, "errors_cut": false});
    let places = [("/text", "minLength"), ("/tags/1", "type")];
    assert_eq!(expected(problem(422, &body).errors(&places)), HOLDS);
    let written = "[{\"pointer\":\"/text\",\"reason\":\"minLength\"},\
                   {\"pointer\":\"/tags/1\",\"reason\":\"type\"}]";
    let turned = [places[1], places[0]];
    assert_eq!(
        expected(problem(422, &body).errors(&turned)),
        Some(format!(
            "expected the member errors to be [{{\"pointer\":\"/tags/1\",\"reason\":\"type\"}},\
             {{\"pointer\":\"/text\",\"reason\":\"minLength\"}}], and it is {written}"
        ))
    );
    assert_eq!(
        expected(problem(422, &body).errors(&places[..1])),
        Some(format!(
            "expected the member errors to be \
             [{{\"pointer\":\"/text\",\"reason\":\"minLength\"}}], and it is {written}"
        ))
    );
    let other = [("/text", "type"), places[1]];
    assert!(expected(problem(422, &body).errors(&other)).is_some());
    assert_eq!(
        expected(problem(400, &body).errors(&places)),
        Some("expected the status 422".to_owned())
    );
    let none = json!({"errors": []});
    assert_eq!(expected(problem(422, &none).errors(&[])), HOLDS);
    assert_eq!(
        expected(problem(422, &json!({})).errors(&[])),
        Some("expected the member errors to be [], and there is none".to_owned())
    );
}

#[test]
fn a_redirect_holds_where_a_3xx_leads_to_the_place() {
    let to = |status| answer(status, &[("location", "/notes/7")], "");
    for status in [300, 302, 303, 307, 308, 399] {
        assert_eq!(expected(to(status).redirect("/notes/7")), HOLDS, "{status}");
    }
    let unmet = Some("expected a redirect to /notes/7".to_owned());
    for status in [200, 201, 299, 400, 404] {
        assert_eq!(expected(to(status).redirect("/notes/7")), unmet, "{status}");
    }
    assert_eq!(
        expected(to(303).redirect("/notes")),
        Some("expected a redirect to /notes".to_owned())
    );
    assert_eq!(expected(answer(303, &[], "").redirect("/notes/7")), unmet);
    assert_eq!(
        expected(answer(303, &[("x-location", "/notes/7")], "").redirect("/notes/7")),
        unmet
    );
    // The redirect a handler answers with is one.
    let Outcome::Response(response) = Redirect::to("/notes/7").unwrap().answer().0 else {
        panic!("a redirect is a response");
    };
    assert_eq!(
        expected(TestAnswer::new(response).redirect("/notes/7")),
        HOLDS
    );
}

#[test]
fn a_file_holds_where_it_is_named_so_and_its_bytes_are_those() {
    let named = |name: &str| {
        let file = File::new("abc").attachment(name).unwrap();
        let Outcome::Response(response) = file.answer().0 else {
            panic!("a file is a response");
        };
        TestAnswer::new(response)
    };
    for name in ["a.txt", "r\u{e9}sum\u{e9} 1.txt", "a;b.txt", "50%.txt"] {
        assert_eq!(expected(named(name).file(name, b"abc")), HOLDS, "{name}");
    }
    assert_eq!(
        expected(named("a.txt").file("b.txt", b"abc")),
        Some("expected a file named \"b.txt\"".to_owned())
    );
    assert_eq!(
        expected(named("a.txt").file("a.tx", b"abc")),
        Some("expected a file named \"a.tx\"".to_owned())
    );
    assert_eq!(
        expected(named("a.txt").file("a.txt", b"ab")),
        Some("expected a file of these 2 bytes".to_owned())
    );
    let unnamed = answer(200, &[], "abc");
    assert_eq!(
        expected(unnamed.file("a.txt", b"abc")),
        Some("expected a file named \"a.txt\"".to_owned())
    );
    // The name is the one written for every client, whatever stands
    // beside it.
    let spaced = [("content-disposition", "inline;filename*=UTF-8''a.txt ; x=y")];
    assert_eq!(
        expected(answer(200, &spaced, "abc").file("a.txt", b"abc")),
        HOLDS
    );
    let other = [("x-disposition", "inline; filename*=UTF-8''a.txt")];
    assert_eq!(
        expected(answer(200, &other, "abc").file("a.txt", b"abc")),
        Some("expected a file named \"a.txt\"".to_owned())
    );
}

#[test]
fn a_check_that_is_unmet_says_what_was_expected_and_shows_the_answer() {
    let headers = [
        ("content-type", "text/plain"),
        ("location", "/notes/7"),
        ("set-cookie", "session=hunter2"),
        ("www-authenticate", "Bearer realm=\"hunter2\""),
        ("proxy-authenticate", "Basic realm=\"hunter2\""),
        ("authentication-info", "nextnonce=\"hunter2\""),
    ];
    let unmet = answer(200, &headers, "hello").status(201).unwrap_err();
    let shown = "expected the status 201\nthe answer is:\n200 OK\ncontent-type: text/plain\n\
                 location: /notes/7\nset-cookie: [withheld]\nwww-authenticate: [withheld]\n\
                 proxy-authenticate: [withheld]\nauthentication-info: [withheld]\n\nhello";
    assert_eq!(unmet.to_string(), shown);
    assert_eq!(format!("{unmet:?}"), shown);
    assert_eq!(unmet.expected(), "expected the status 201");
    assert!(
        unmet
            .answer()
            .starts_with("200 OK\ncontent-type: text/plain\n")
    );
    assert!(std::error::Error::source(&unmet).is_none());
    let bare = answer(204, &[], "").status(200).unwrap_err();
    assert_eq!(bare.kind(), "unmet");
    assert_eq!(bare.answer(), "204 No Content\n\n");
}

#[test]
fn a_long_body_is_shown_by_its_first_characters() {
    let shown = |body: Vec<u8>| {
        answer(200, &[], body)
            .status(201)
            .unwrap_err()
            .answer()
            .to_owned()
    };
    let whole = "\u{e9}".repeat(MOST_SHOWN);
    assert_eq!(
        shown(whole.clone().into_bytes()),
        format!("200 OK\n\n{whole}")
    );
    let longer = format!("{whole}z");
    assert_eq!(
        shown(longer.into_bytes()),
        format!("200 OK\n\n{whole}\n[cut]")
    );
    // Bytes that are no text are shown as the mark of one.
    assert_eq!(shown(vec![b'a', 255]), "200 OK\n\na\u{fffd}");
}
