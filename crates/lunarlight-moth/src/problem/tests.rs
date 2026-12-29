use http::Method;
use lunarlight_http::TemplateError;

use super::*;
use crate::wiring::{Need, Unwired};

/// What it means that a request was refused.
const UNDONE: &str = "The request was not acted on.";

/// What it means that it was, for a fault of the application's.
const FAULTED: &str = "The request was not acted on: the fault is the application's.";

lunarlight_problem::codes! {
    index: "https://acme.example/errors",
    REFUSED = "ACME-1" { status: 400, title: "Refused", docs: "See the detail." }
}

#[test]
fn what_a_handler_answers_with_explains_itself_as_the_refusal_it_is() {
    let told = |error: &dyn Explain, refusal: Refusal| {
        assert_eq!(error.explain(REFUSED), refusal.explain(REFUSED));
    };
    told(&NonceUndrawn, NonceUndrawn.into());
    told(&Panicked, Panicked.into());
    told(&BodyFault::Shorter, BodyFault::Shorter.into());
    #[cfg(feature = "idempotency")]
    told(
        &IdempotencyRefused::Reused,
        IdempotencyRefused::Reused.into(),
    );
}

#[cfg(feature = "audit")]
#[test]
fn an_audit_error_says_whose_it_is_and_names_no_field_s_value() {
    use lunarlight_audit::{AuditError, Field};
    use lunarlight_store::StoreError;
    let what = |error: AuditError| error.explain(REFUSED).what().to_owned();
    assert_eq!(
        what(AuditError::TooLong {
            field: Field::Actor,
            most: 256
        }),
        "An audit entry does not fit the log."
    );
    assert_eq!(
        what(AuditError::Clock),
        "An audit entry could not be given its key."
    );
    assert_eq!(
        what(AuditError::Store {
            fault: StoreError::unavailable("down")
        }),
        "The audit log's store failed."
    );
    assert_eq!(
        what(AuditError::Taken),
        "An audit entry's key holds an entry already."
    );
    let unreadable = AuditError::Unreadable {
        entry: "x".to_owned(),
    }
    .explain(REFUSED);
    assert_eq!(
        unreadable.what(),
        "The audit log holds what it does not write."
    );
    assert_eq!(
        unreadable.detail(),
        Some("the audit log holds no entry it can read at `x`")
    );
}

#[test]
fn a_body_not_read_whole_is_sent_again_and_one_too_long_shorter() {
    for (refusal, what, todo) in [
        (
            Refusal::Late,
            "The request's body did not arrive in time.",
            "Send the request again, over",
        ),
        (
            Refusal::Broken,
            "The request's body broke off before its end.",
            "Send the request again, with its whole body.",
        ),
        (
            Refusal::TooLarge { most: 1 },
            "The request's body is longer than the application reads.",
            "Send a shorter body",
        ),
    ] {
        let explained = refusal.explain(REFUSED);
        assert_eq!(explained.what(), what);
        assert_eq!(explained.means(), UNDONE);
        assert!(explained.todo().starts_with(todo), "{}", explained.todo());
        assert_eq!(explained.detail(), Some(refusal.to_string().as_str()));
    }
}

#[test]
fn a_guards_refusal_explains_itself_and_a_rate_limits_names_its_wait() {
    let misdirected = Refusal::Misdirected.explain(REFUSED);
    assert!(
        misdirected
            .what()
            .starts_with("The request was sent to a host")
    );
    assert_eq!(misdirected.retry_after(), None);
    let crossed = Refusal::CrossOrigin.explain(REFUSED);
    assert!(
        crossed
            .what()
            .starts_with("The request was sent from a page")
    );
    let preflight = Refusal::Preflight {
        refused: crate::CorsRefused::Origin,
    }
    .explain(REFUSED);
    assert!(preflight.what().starts_with("A browser asked"));
    assert_eq!(
        preflight.detail(),
        Some(
            "the request's preflight asks for what the application does not let in (origin: its origin is not one the application lets in)"
        )
    );
    assert_eq!(
        Refusal::NotFound.guarded()[0].english(),
        "The request was refused."
    );
}

#[cfg(feature = "limit")]
#[test]
fn a_rate_limits_refusal_names_its_wait_and_a_store_that_failed_none() {
    let limited = Refusal::RateLimited {
        limit: Some("sign-in".to_owned()),
        wait: Some(Duration::from_millis(1500)),
    }
    .explain(REFUSED);
    assert!(
        limited
            .what()
            .starts_with("The request is past a rate limit")
    );
    assert_eq!(limited.retry_after(), Some(Duration::from_secs(2)));
    let unkept = Refusal::LimitUnkept {
        fault: lunarlight_store::StoreError::unavailable("down").into(),
    }
    .explain(REFUSED);
    assert!(unkept.what().starts_with("The application could not count"));
    assert_eq!(unkept.retry_after(), None);
}

#[cfg(feature = "sse")]
#[test]
fn an_event_not_published_says_what_its_publisher_does_next() {
    for (unsent, todo) in [
        (Unsent::Full, "Wait for room"),
        (Unsent::Gone, "Stop publishing"),
        (Unsent::TooLong { most: 8 }, "Write the event"),
    ] {
        let problem = unsent.explain(REFUSED);
        assert_eq!(problem.what(), "An event was not published to its stream.");
        assert!(problem.todo().starts_with(todo), "{}", problem.todo());
        assert_eq!(problem.detail(), Some(unsent.to_string().as_str()));
    }
}

#[test]
fn a_cors_that_cannot_be_set_says_what_to_name() {
    for (error, todo) in [
        (CorsError::Origin, "Name each origin"),
        (CorsError::Credentials, "List the origins"),
    ] {
        let problem = error.explain(REFUSED);
        assert!(problem.todo().starts_with(todo), "{}", problem.todo());
        assert_eq!(problem.detail(), Some(error.to_string().as_str()));
    }
}

#[test]
fn a_request_a_host_cannot_hand_over_says_what_was_wrong_with_it() {
    let error = Unreceived::Field;
    let problem = error.explain(REFUSED);
    assert!(problem.todo().starts_with("Send the request with a method"));
    assert_eq!(problem.detail(), Some(error.to_string().as_str()));
}

#[test]
fn proxies_that_cannot_be_trusted_say_what_to_name() {
    let error = ProxiesError::Everybody { at: 0 };
    let problem = error.explain(REFUSED);
    assert!(problem.todo().starts_with("Name each proxy"));
    assert_eq!(problem.detail(), Some(error.to_string().as_str()));
}

#[test]
fn each_refusal_explains_itself_with_its_own_sentence_as_the_detail() {
    let name = || "id".to_owned();
    for (refusal, what, means) in [
        (Refusal::NotFound, "Nothing is found", UNDONE),
        (
            Refusal::MethodNotAllowed {
                allowed: vec![Method::GET],
            },
            "The request's method",
            UNDONE,
        ),
        (
            Refusal::Parameter { name: name() },
            "A value in the request's path",
            UNDONE,
        ),
        (Refusal::Query, "The request's query cannot", UNDONE),
        (
            Refusal::Missing { name: name() },
            "The request's query lacks",
            UNDONE,
        ),
        (
            Refusal::Repeated { name: name() },
            "The request's query gives",
            UNDONE,
        ),
        (
            Refusal::Unreadable { name: name() },
            "A value of the request",
            UNDONE,
        ),
        (Refusal::Text, "The request's body is not text", UNDONE),
        (
            Refusal::Media {
                expected: "application/json",
            },
            "The request's body is not said",
            UNDONE,
        ),
        (
            Refusal::Json {
                fault: lunarlight_json::Error::new(lunarlight_json::Kind::End, "", 0),
            },
            "The request's body is not JSON",
            UNDONE,
        ),
        (
            Refusal::Unfit { line: 1, column: 1 },
            "The request's JSON",
            UNDONE,
        ),
        (
            Refusal::TooLarge { most: 1 },
            "The request's body is longer",
            UNDONE,
        ),
        (Refusal::Unwritten, "The application's answer", FAULTED),
        (
            Refusal::Unwired {
                need: Need::parameter("id"),
            },
            "The application asked for what nothing",
            FAULTED,
        ),
        (
            Refusal::Unupgraded,
            "The request asks for no WebSocket",
            UNDONE,
        ),
        (
            Refusal::Handshake,
            "The request's WebSocket handshake",
            UNDONE,
        ),
    ] {
        let explained = refusal.explain(REFUSED);
        assert_eq!(explained.code(), REFUSED);
        assert!(explained.what().starts_with(what), "{}", explained.what());
        assert_eq!(explained.means(), means);
        assert_ne!(explained.todo(), "");
        // The detail is withheld as every problem's is, which leaves a
        // sentence of the refusal's own as it is.
        assert_eq!(
            explained.detail(),
            Some(refusal.detailed().as_str()),
            "{what}"
        );
    }
}

#[cfg(feature = "webhook")]
#[test]
fn a_delivery_not_verified_says_why_in_its_detail_and_not_in_its_document() {
    let forged = Refusal::Unverified {
        refused: lunarlight_webhook::Refused::WrongSignature,
    }
    .explain(REFUSED);
    assert_eq!(forged.what(), "A webhook delivery was refused.");
    assert_eq!(forged.means(), UNDONE);
    assert!(!forged.todo().contains("signature"));
    assert_eq!(
        forged.detail(),
        Some(
            "the request is not a delivery the route's webhook verifies (wrong_signature: no key verifies the delivery)"
        )
    );
}

#[test]
fn a_file_and_a_redirect_not_made_explain_themselves_as_their_refusals() {
    let file = FileError::Name.explain(REFUSED);
    assert_eq!(file.what(), "The application could not answer with a file.");
    assert_eq!(file.means(), FAULTED);
    assert_eq!(
        file.detail(),
        Some("a file's name is not one segment of a path (name)")
    );
    assert_eq!(file, Refusal::from(FileError::Name).explain(REFUSED));
    assert_ne!(file, FileError::Media.explain(REFUSED));
    let redirect = RedirectError::Character { at: 3 }.explain(REFUSED);
    assert_eq!(
        redirect.what(),
        "The place the request asks to be sent on to is not one the application sends to."
    );
    assert_eq!(redirect.means(), UNDONE);
    assert_eq!(
        redirect.detail(),
        Some(
            "a redirect's place holds a character a URL does not write as it is, at byte 3 (character)"
        )
    );
    assert_ne!(redirect, RedirectError::Login.explain(REFUSED));
}

#[test]
fn a_test_s_request_not_answered_says_what_to_write_again_or_what_waits() {
    let header = Unasked::Header.explain(REFUSED);
    assert_eq!(header.what(), "A test's request was not answered.");
    assert_eq!(
        header.means(),
        "The application answered nothing, so the test has no answer to check."
    );
    assert_eq!(
        header.todo(),
        "Write the part of the request the detail names as a request carries it."
    );
    assert_eq!(
        header.detail(),
        Some("a test's request has a header that cannot be written")
    );
    let waits = Unasked::Waits.explain(REFUSED);
    assert_eq!(
        waits.todo(),
        "Hand the application ports that answer at once, as a test's fakes do, or run it on a host that waits."
    );
    assert_eq!(
        waits.detail(),
        Some("the application did not answer a test's request at once")
    );
}

#[test]
fn an_answer_not_as_expected_names_what_was_expected_and_never_the_answer() {
    let body = b"a body of the application's".to_vec();
    let answer = crate::TestAnswer::new(http::Response::new(body));
    let unmet = answer.status(404).unwrap_err();
    assert_eq!(unmet.kind(), "unmet");
    let explained = unmet.explain(REFUSED);
    assert_eq!(
        explained.what(),
        "An answer is not what a test expected of it."
    );
    assert_eq!(
        explained.means(),
        "The application answered, and its answer is another than the test's check names."
    );
    assert_eq!(
        explained.todo(),
        "Read the answer the error shows beside what was expected, and change the application or the check."
    );
    assert_eq!(explained.detail(), Some("expected the status 404"));
    assert!(unmet.answer().contains("a body of the application's"));
    assert!(!unmet.expected().contains("a body of the application's"));
}

#[test]
fn a_feature_crate_s_refusal_explains_itself_in_its_crate_s_words() {
    let refused = FeatureRefusal::new(
        "the request carries no pass",
        "no_pass",
        http::StatusCode::UNAUTHORIZED,
    )
    .because(Some("expired"))
    .explained("No pass.", "Not let in.", "Show a pass.");
    let explained = refused.explain(REFUSED);
    assert_eq!(explained.what(), "No pass.");
    assert_eq!(explained.means(), "Not let in.");
    assert_eq!(explained.todo(), "Show a pass.");
    assert_eq!(
        explained.detail(),
        Some("the request carries no pass (expired)")
    );
    assert_eq!(Refusal::from(refused).explain(REFUSED), explained);
}

#[test]
fn a_feature_crate_s_refusal_explains_itself_with_its_members() {
    let long = "a".repeat(lunarlight_problem::MOST_MEMBER_BYTES);
    let refused = FeatureRefusal::new("off", "invalid", http::StatusCode::IM_A_TEAPOT)
        .member(
            "errors",
            &lunarlight_json::New::Raw(r#"[{"pointer":"/name"}]"#),
        )
        .and_then(|refused| refused.member("long", &lunarlight_json::New::String(&long)))
        .and_then(|refused| refused.member("cut", &lunarlight_json::New::Bool(false)))
        .unwrap();
    let explained = refused.explain(REFUSED);
    let members: Vec<(&str, &str)> = explained.members().collect();
    assert_eq!(
        members,
        [("errors", r#"[{"pointer":"/name"}]"#), ("cut", "false")],
        "one the problem does not take is left out, and those after it are kept"
    );
    assert_eq!(Refusal::from(refused).explain(REFUSED), explained);
    assert_eq!(Refusal::NotFound.explain(REFUSED).members().count(), 0);
}

#[test]
fn a_route_that_cannot_be_added_says_how_to_write_it() {
    let template = RouteError::Template {
        written: "notes".to_owned(),
        fault: TemplateError::Relative,
    }
    .explain(REFUSED);
    assert_eq!(
        template.what(),
        "A route of the application cannot be added."
    );
    assert!(template.todo().starts_with("Write the route's template"));
    assert!(
        template
            .detail()
            .is_some_and(|detail| detail.contains("`notes`"))
    );
    let repeated = RouteError::Repeated {
        method: Method::GET,
        written: "/notes/{id}".to_owned(),
    }
    .explain(REFUSED);
    assert!(repeated.todo().starts_with("Route the method"));
    assert!(repeated.means().starts_with("The application is not built"));
    let twice = RouteError::FallbackRepeated.explain(REFUSED);
    assert!(twice.todo().starts_with("Answer every path"));
    let grouped = RouteError::FallbackGrouped.explain(REFUSED);
    assert!(grouped.todo().starts_with("Add the fallback to"));
    let written = "/news".to_owned();
    let streamed = RouteError::Streamed { written }.explain(REFUSED);
    assert!(streamed.todo().starts_with("Add the route beside"));
}

#[test]
fn a_failed_start_names_its_step_and_its_fault_in_the_detail() {
    let fault = std::io::Error::other("the database refused the connection");
    let failed = StartError::Failed {
        step: "migrations".to_owned(),
        fault: Box::new(fault),
    }
    .explain(REFUSED);
    assert_eq!(failed.what(), "The application did not start.");
    assert!(failed.means().starts_with("It serves no request"));
    assert!(failed.todo().starts_with("Mend what the step"));
    assert_eq!(
        failed.detail(),
        Some("the start step `migrations` failed: the database refused the connection")
    );
}

#[test]
fn a_start_refused_names_what_is_not_wired_or_not_run() {
    let unrun = StartError::Unrun {
        work: vec!["its workflows"],
    }
    .explain(REFUSED);
    assert!(unrun.todo().starts_with("Serve it on a host"));
    assert_eq!(
        unrun.detail(),
        Some("the application keeps what its host does not run: its workflows")
    );
    let unnamed = StartError::Unnamed {
        routes: vec!["GET /notes".to_owned()],
    }
    .explain(REFUSED);
    assert!(unnamed.todo().starts_with("Name the refusal"));
    assert_eq!(
        unnamed.detail(),
        Some(
            "the application's contract does not name the refusal of whom it admits first: GET /notes"
        )
    );
    let need = Need::parameter("id");
    let unwired = Unwired::of("GET /notes", None, vec![need]).collect();
    let refused = StartError::Unwired { unwired }.explain(REFUSED);
    assert_eq!(refused.what(), "The application did not start.");
    assert!(refused.todo().starts_with("Give each route"));
    assert_eq!(
        refused.detail(),
        Some(
            "the application lacks what its routes take: GET /notes takes the path's `id`, which its template does not name"
        )
    );
}

#[cfg(feature = "schedule")]
#[test]
fn a_job_says_whose_fault_it_is_and_a_failed_one_its_fault_in_the_detail() {
    let repeated = JobError::Repeated {
        name: "sweep".to_owned(),
    }
    .explain(REFUSED);
    assert_eq!(repeated.what(), "A job of the application cannot be added.");
    assert!(repeated.todo().starts_with("Give each"));
    assert_eq!(
        repeated.detail(),
        Some("the application has a job `sweep` already")
    );
    let unknown = JobError::Unknown {
        name: "sweep".to_owned(),
    }
    .explain(REFUSED);
    assert!(unknown.what().starts_with("A job the host fired"));
    assert_eq!(unknown.means(), "Nothing was run.");
    let failed = JobError::Failed {
        name: "sweep".to_owned(),
        fault: Box::new(std::io::Error::other("the disk is full")),
    }
    .explain(REFUSED);
    assert_eq!(failed.what(), "A job of the application failed.");
    assert!(failed.todo().starts_with("Mend what the job"));
    assert_eq!(
        failed.detail(),
        Some("the job `sweep` failed: the disk is full")
    );
}

#[test]
fn a_member_a_refusal_does_not_take_says_how_to_name_it() {
    for (refused, todo) in [
        (MemberRefused::Name, "Name the member by a letter"),
        (MemberRefused::Reserved, "Name the member by a word"),
        (MemberRefused::Repeated, "Give the refusal each member once"),
    ] {
        let problem = refused.explain(REFUSED);
        assert!(problem.todo().starts_with(todo), "{}", problem.todo());
        assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
    }
}
