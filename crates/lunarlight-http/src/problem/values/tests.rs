use jiff::Timestamp;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::StoppedClock;

use super::*;
use crate::MediaReading;
use crate::base::host_and_port;
use crate::form::{Form, Limits as FormLimits};
use crate::percent::decode_text;
use crate::{Credential, Headers, IdempotencyKey, Jar, PathTemplate, Response, SetCookie, Target};

lunarlight_problem::codes! {
    index: "https://acme.example/errors",
    REFUSED = "ACME-2" { status: 400, title: "Refused", docs: "Correct it." }
}

/// The parts of `explained` a test reads, the detail as the error's own
/// sentence.
fn parts(explained: &Problem, error: &impl std::fmt::Display) -> [String; 3] {
    assert_eq!(explained.code(), REFUSED);
    assert_eq!(explained.detail(), Some(error.to_string().as_str()));
    [explained.what(), explained.means(), explained.todo()].map(str::to_owned)
}

#[test]
fn a_call_s_answer_says_whether_it_was_refused_too_long_or_not_json() {
    let answered = |status, kind: &str, body: &str| {
        let headers = Headers::received([("Content-Type", kind)]);
        Response::new(status, headers, body)
    };
    let refused = answered(500, "application/json", "busy");
    let refused = refused.json_body(MediaReading::Strict).unwrap_err();
    assert_eq!(
        parts(&refused.explain(REFUSED), &refused),
        [
            "The service refused the call.",
            "What the call asked for may not have been done.",
            "Read what the service said, then correct the call or ask whoever runs it.",
        ]
    );
    let long = answered(200, "application/json", "[1]").within(1);
    let long = long.json_body(MediaReading::Strict).unwrap_err();
    assert_eq!(
        parts(&long.explain(REFUSED), &long),
        [
            "The service's answer is longer than this application reads.",
            "Nothing of the answer is used.",
            "Ask the service for less at once, or raise how much of an answer is read.",
        ]
    );
    let page = answered(200, "text/html", "<html>");
    let page = page.json_body(MediaReading::Strict).unwrap_err();
    assert_eq!(
        parts(&page.explain(REFUSED), &page),
        [
            "The service answered with something other than JSON.",
            "Nothing of the answer is used.",
            "Check the call's address: a login page or a proxy may have answered in the \
             service's place.",
        ]
    );
}

#[test]
fn a_body_past_what_is_read_leaves_the_answer_used() {
    assert_eq!(
        parts(&TooLong::new(4).explain(REFUSED), &TooLong::new(4)),
        [
            "The answer's body is longer than this application reads.",
            "The answer is used without its body.",
            "Ask the service for less at once, or raise how much of an answer is read.",
        ]
    );
}

#[test]
fn a_name_a_header_does_not_take_says_how_one_is_written() {
    let refused = crate::csp::ReportGroup::new("a;b").unwrap_err();
    let explained = refused.explain(REFUSED);
    assert_eq!(
        parts(&explained, &refused),
        [
            "A name for a security header is not written as the header takes one.",
            "No header holds it, and nothing was set by it.",
            "Name it in letters, digits and the few signs its header takes, such as `csp-endpoint`, and in lower case for a report group or a browser's feature.",
        ]
    );
    let said = explained.detail_said().map(lunarlight_said::Said::id);
    assert_eq!(said, Some("http.name.refused"));
}

#[test]
fn a_cookie_that_cannot_be_written_says_its_rule_and_not_its_value() {
    let refused = SetCookie::new("a", Secret::new("s3 cr3t".to_owned())).unwrap_err();
    let explained = refused.explain(REFUSED);
    assert_eq!(
        parts(&explained, &refused),
        [
            "A cookie could not be written.",
            "The cookie is neither set nor sent.",
            "Change it as the detail says; a value with other bytes in it can be written as \
             base64url first.",
        ]
    );
    assert!(!format!("{explained:?}").contains("s3"));
}

#[test]
fn a_cookie_a_jar_did_not_keep_is_the_setter_s_to_correct() {
    let jar = Jar::new(StoppedClock::at(Timestamp::UNIX_EPOCH));
    let refused = jar
        .set("ftp://files.example/", &SetCookie::parse("a=b").unwrap())
        .unwrap_err();
    assert_eq!(
        parts(&refused.explain(REFUSED), &refused),
        [
            "A cookie was not kept.",
            "It is not sent with a later request, as a browser would not send it.",
            "Where the service that set it is yours, set it as the detail says; otherwise \
             nothing needs to be done.",
        ]
    );
}

#[test]
fn a_credential_that_cannot_be_carried_says_where_and_not_what() {
    let refused = Credential::new(Secret::new("s3cr3t\n".to_owned())).unwrap_err();
    let explained = refused.explain(REFUSED);
    assert_eq!(
        parts(&explained, &refused),
        [
            "A credential could not be carried in a header as it is.",
            "No request carries it, so it is sent nowhere.",
            "Give it as it was issued, of printable ASCII and spaces with no space or line \
             end at either end, as the detail says.",
        ]
    );
    assert_eq!(
        explained.detail(),
        Some("a credential is printable ASCII and spaces, with no space at an end, at byte 6")
    );
    assert!(!format!("{explained:?}").contains("s3cr3t"));
}

#[test]
fn a_header_that_cannot_be_written_says_where_and_not_what() {
    let mut headers = Headers::default();
    headers.add(
        "Authorization",
        SecretText::secret(Secret::new("s3cr3t\r\nX: y".to_owned())),
    );
    let refused = headers.unsendable().unwrap();
    let explained = refused.explain(REFUSED);
    assert_eq!(
        parts(&explained, &refused),
        [
            "A request's header could not be written as one header.",
            "The request is not sent, so nothing was changed there.",
            "Name the header with a token of RFC 9110, of letters, digits and the marks it \
             allows, and give it a value in ASCII with no control character but a tab, and no \
             space or tab at either end, encoding what is past ASCII as the header's grammar \
             says, as the detail says.",
        ]
    );
    assert_eq!(
        explained.detail(),
        Some(
            "a header's value is ASCII, with no control byte but a tab and no white space at \
             either end, at byte 6"
        )
    );
    assert!(!format!("{explained:?}").contains("s3cr3t"));
}

#[test]
fn an_authority_that_cannot_be_read_says_which_part_and_not_what() {
    for (authority, detail) in [
        (":443", "the authority has no host that can be read"),
        (
            "s3cr3t@api.example:x",
            "the authority has a port that is not a number up to 65535",
        ),
    ] {
        let refused = host_and_port(authority).unwrap_err();
        let explained = refused.explain(REFUSED);
        assert_eq!(
            parts(&explained, &refused),
            [
                "A URL's host and port could not be read.",
                "Nothing is reached at it.",
                "Write a host, an IPv6 address in brackets, and where a port is named a `:` and \
                 a number of at most 65535 after it.",
            ]
        );
        assert_eq!(explained.detail(), Some(detail));
        assert!(!format!("{explained:?}").contains("s3cr3t"));
    }
}

#[test]
fn a_form_not_read_says_whose_it_is_to_mend() {
    let read = |written: &[u8], limits| Form::read(written, limits).unwrap_err();
    let unread = [
        "A form could not be read.",
        "Nothing of it is used.",
        "Send a smaller form, or raise the limits it is read within.",
    ];
    for refused in [
        read(b"a=1", FormLimits::new().bytes(2)),
        read(b"a=1&b=2", FormLimits::new().fields(1)),
    ] {
        assert_eq!(parts(&refused.explain(REFUSED), &refused), unread);
    }
    let twice = Form::read(b"a=1&a=2", FormLimits::new()).unwrap();
    let refused = twice.get("a").unwrap_err();
    assert_eq!(
        parts(&refused.explain(REFUSED), &refused),
        [
            "A form names a field more than once.",
            "Its value is not used: which one is meant cannot be told.",
            "Send the field once.",
        ]
    );
}

#[test]
fn an_idempotency_key_that_is_none_says_what_one_is() {
    let refused = IdempotencyKey::new("").unwrap_err();
    assert_eq!(
        parts(&refused.explain(REFUSED), &refused),
        [
            "An idempotency key could not be read.",
            "No request is matched to an earlier one by it.",
            "Send a key of 1 to 255 bytes of printable ASCII and spaces, with no space at either end and no `\"` first, such as a UUID.",
        ]
    );
}

#[test]
fn a_text_that_cannot_be_decoded_says_where_and_not_what() {
    let refused = decode_text("token=s3cr3t%zz").unwrap_err();
    let explained = refused.explain(REFUSED);
    assert_eq!(
        parts(&explained, &refused),
        [
            "A percent-encoded text could not be decoded.",
            "Nothing of it is used.",
            "Write each `%` that stands for itself as `%25`, and encode the text as UTF-8 \
             before its bytes are escaped.",
        ]
    );
    assert!(!format!("{explained:?}").contains("s3cr3t"));
}

#[test]
fn a_structured_field_read_is_the_sender_s_and_one_written_the_application_s() {
    let malformed = StructuredError::Malformed { at: 3 };
    assert_eq!(
        parts(&malformed.explain(REFUSED), &malformed),
        [
            "A structured field could not be read.",
            "Nothing of the field is used, as if it were not there.",
            "Report it to whoever sent it: the field is not written as RFC 9651 says.",
        ]
    );
    let unwritable = StructuredError::Unwritable;
    assert_eq!(
        parts(&unwritable.explain(REFUSED), &unwritable),
        [
            "A structured field could not be written.",
            "Nothing is sent in the field.",
            "Keep keys and tokens to the characters RFC 9651 names, strings to printable \
             ASCII, and numbers to the digits it writes.",
        ]
    );
}

#[test]
fn a_target_that_is_not_normal_is_routed_nowhere() {
    let refused = Target::read("/a/../b?token=s3cr3t").unwrap_err();
    let explained = refused.explain(REFUSED);
    assert_eq!(
        parts(&explained, &refused),
        [
            "A request's target is not in its normal form.",
            "The request is not routed, so nothing answers it.",
            "Send the path from the root, each segment escaped once and none of them `.` or \
             `..`, as the detail says.",
        ]
    );
    assert!(!format!("{explained:?}").contains("s3cr3t"));
}

#[test]
fn a_template_and_its_filling_say_how_to_write_them() {
    let refused = PathTemplate::new("notes/{id}").unwrap_err();
    assert_eq!(
        parts(&refused.explain(REFUSED), &refused),
        [
            "A path template could not be read.",
            "No path is made from it.",
            "Write it from `/`, with each parameter as `{name}` between texts, as the detail \
             says.",
        ]
    );
    let template = PathTemplate::new("/notes/{id}").unwrap();
    let unfilled = template.fill([("id", "")]).unwrap_err();
    assert_eq!(
        parts(&unfilled.explain(REFUSED), &unfilled),
        [
            "A path could not be made from its template.",
            "No request is made to it.",
            "Give each of the template's parameters one value that is neither empty, `.` nor \
             `..`, and a base without a query or a fragment.",
        ]
    );
}

#[test]
fn a_cache_control_that_cannot_be_made_says_how_to_write_it() {
    let refused = CacheControlError::Repeated { name: "public" };
    assert_eq!(
        parts(&refused.explain(REFUSED), &refused),
        [
            "A `Cache-Control` could not be made.",
            "No answer says with it how long it is kept, or by whom.",
            "Give each directive once, and of two that say opposite things the one that is meant.",
        ]
    );
}

#[test]
fn a_retirement_that_cannot_be_said_says_how_to_write_it() {
    let refused = RetirementError::Order;
    assert_eq!(
        parts(&refused.explain(REFUSED), &refused),
        [
            "A route's retirement could not be said.",
            "No answer of the route says that it is going.",
            "Give each moment as an RFC 3339 timestamp, the one it goes no earlier than the \
             one it is deprecated, and each target as a URL or a path.",
        ]
    );
}

#[test]
fn a_header_that_is_not_shown_says_which_may_be() {
    let refused = crate::ShownHeaders::STANDARD.with("Cookie").unwrap_err();
    assert_eq!(
        parts(&refused.explain(REFUSED), &refused),
        [
            "A header could not be added to those that are shown, or taken from them.",
            "The headers that are shown stay as they were.",
            "Name the header with a token of RFC 9110, and leave one that carries a credential \
             withheld, as the detail says.",
        ]
    );
}
