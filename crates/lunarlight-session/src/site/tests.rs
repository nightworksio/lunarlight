use super::*;

fn site() -> CrossSite {
    CrossSite::new(["https://notes.example", "https://www.notes.example:8443/"]).unwrap()
}

#[test]
fn the_origins_are_read_as_a_browser_names_them() {
    assert_eq!(
        site().origins(),
        ["https://notes.example", "https://www.notes.example:8443"]
    );
    for refused in ["notes.example", "ftp://notes.example", "/relative"] {
        assert_eq!(CrossSite::new([refused]).unwrap_err().kind(), "bad_origin");
    }
}

#[test]
fn a_safe_method_changes_nothing_and_is_the_applications_own() {
    let site = site();
    for method in SAFE_METHODS {
        let sent = site.sent(
            method,
            Carried::One("cross-site"),
            Carried::One("https://evil.example"),
        );
        assert_eq!(sent, Sent::Own);
    }
    let lower = site.sent("get", Carried::One("cross-site"), Carried::Absent);
    assert_eq!(lower, Sent::Elsewhere);
}

#[test]
fn the_browser_says_where_a_request_was_sent_from() {
    let site = site();
    let sent = |site_: Carried<'_>, origin: Carried<'_>| site.sent("POST", site_, origin);
    assert_eq!(
        sent(Carried::One("same-origin"), Carried::Absent),
        Sent::Own
    );
    assert_eq!(sent(Carried::One("none"), Carried::Absent), Sent::Own);
    assert_eq!(
        sent(
            Carried::One("same-site"),
            Carried::One("https://NOTES.example:443")
        ),
        Sent::Own
    );
    assert_eq!(
        sent(
            Carried::Absent,
            Carried::One("https://www.notes.example:8443")
        ),
        Sent::Own
    );
    for origin in [
        "https://evil.example",
        "null",
        "https://notes.example:8443",
        "é",
    ] {
        assert_eq!(
            sent(Carried::One("same-site"), Carried::One(origin)),
            Sent::Elsewhere
        );
        assert_eq!(sent(Carried::Absent, Carried::One(origin)), Sent::Elsewhere);
    }
    assert_eq!(sent(Carried::Absent, Carried::Many), Sent::Elsewhere);
    assert_eq!(
        sent(Carried::One("cross-site"), Carried::Absent),
        Sent::Elsewhere
    );
    assert_eq!(sent(Carried::Many, Carried::Absent), Sent::Elsewhere);
    assert_eq!(sent(Carried::Unread, Carried::Absent), Sent::Elsewhere);
    assert_eq!(sent(Carried::Absent, Carried::Unread), Sent::Elsewhere);
    assert_eq!(
        sent(Carried::One("same-origin\u{7f}"), Carried::Absent),
        Sent::Elsewhere
    );
    assert_eq!(sent(Carried::Absent, Carried::Absent), Sent::Unsaid);
    let names = [Sent::Own, Sent::Elsewhere, Sent::Unsaid].map(Sent::name);
    assert_eq!(names, ["own", "elsewhere", "unsaid"]);
}

#[test]
fn a_request_that_says_neither_is_held_to_its_sessions_form_token() {
    let site = site();
    let expected = Secret::new("form-token".to_owned());
    let check = |form| site.check("POST", Carried::Absent, Carried::Absent, form);
    assert_eq!(check(None), Ok(Sent::Unsaid));
    assert_eq!(
        check(Some(Form::new(&expected, Some("form-token")))),
        Ok(Sent::Unsaid)
    );
    for presented in [None, Some("form-tokem"), Some(""), Some("form-token ")] {
        let refused = check(Some(Form::new(&expected, presented))).unwrap_err();
        assert_eq!(refused.kind(), "form_token");
    }
    let empty = Secret::new(String::new());
    for presented in [None, Some("")] {
        let refused = check(Some(Form::new(&empty, presented))).unwrap_err();
        assert_eq!(refused.kind(), "form_token");
    }
    let refused = site
        .check("DELETE", Carried::One("cross-site"), Carried::Absent, None)
        .unwrap_err();
    assert_eq!(refused.kind(), "cross_origin");
    let own = site.check("PUT", Carried::One("same-origin"), Carried::Absent, None);
    assert_eq!(own, Ok(Sent::Own));
}

#[test]
fn what_a_request_carries_of_a_header_is_counted() {
    assert_eq!(Carried::of([]), Carried::Absent);
    assert_eq!(Carried::of(["one"]), Carried::One("one"));
    assert_eq!(Carried::of(["one", "two"]), Carried::Many);
    assert_eq!(Carried::One("a\tb").text(), Some("a\tb"));
    assert_eq!(Carried::One("a\nb").text(), None);
}

#[test]
fn a_form_prints_neither_token() {
    let expected = Secret::new("form-token".to_owned());
    let carried = format!("{:?}", Form::new(&expected, Some("form-tokem")));
    assert_eq!(
        carried,
        "Form { expected: [REDACTED], presented: Some([REDACTED]) }"
    );
    let none = format!("{:?}", Form::new(&expected, None));
    assert_eq!(none, "Form { expected: [REDACTED], presented: None }");
}
