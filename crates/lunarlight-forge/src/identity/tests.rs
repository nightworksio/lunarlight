use lunarlight_secret::Secret;
use lunarlight_testkit::exchange::{driven, response};

use super::*;
use crate::api::{Limits, Token};
use crate::repository::MOST_NUMBER;
use crate::testing::asked;

/// An account, as GitHub and Forgejo answer the token's own, each with the
/// name the other writes beside its own.
const HUB: &str = r#"{"id": 583231, "login": "octocat", "name": "The Octocat",
    "full_name": "Mona Lisa", "email": "public@example.com"}"#;

/// The one address of an account, primary and verified.
const ONE: &str = r#"[{"email": "octocat@example.com", "primary": true, "verified": true}]"#;

/// What an account is read as: its number, login, name and address.
type Read = (u64, String, Option<String>, Option<String>);

fn read(found: &Identity) -> Read {
    (
        found.id(),
        found.login().to_owned(),
        found.name().map(str::to_owned),
        found.email().map(str::to_owned),
    )
}

/// Every forge that lists an account's addresses apart from the account.
fn hubs() -> [Api; 2] {
    [Api::github(), Api::codeberg()]
}

/// The address `api` reads for an account whose addresses are `listed`, or
/// why it is refused.
fn listed(api: &Api, addresses: &str) -> Result<Option<String>, Kind> {
    let (_, found) = asked(api.identity(), &[(200, HUB), (200, addresses)]);
    found
        .map(|found| found.email().map(str::to_owned))
        .map_err(|error| error.reason())
}

/// What `api` reads of the account `body` alone, or why it is refused:
/// GitLab's whole answer, and the first of GitHub's and Forgejo's.
fn accounted(api: &Api, body: &str) -> Result<Read, Kind> {
    let (_, found) = asked(api.identity(), &[(200, body), (200, "[]")]);
    found
        .map(|found| read(&found))
        .map_err(|error| error.reason())
}

/// The address GitLab's account `body` is read with, or why it is refused.
fn confirmed(body: &str) -> Result<Option<String>, Kind> {
    accounted(&Api::gitlab(), body).map(|(_, _, _, email)| email)
}

/// Where `request` is sent.
fn url(request: &Request) -> String {
    request.url.expose().to_string()
}

/// A list of `count` addresses, none of them primary.
fn many(count: usize) -> String {
    let one = r#"{"email": "a@example.com", "primary": false, "verified": true}"#;
    format!("[{}]", vec![one; count].join(","))
}

#[test]
fn each_forge_is_asked_for_the_account_its_own_way() {
    let (urls, found) = asked(Api::github().identity(), &[(200, HUB), (200, ONE)]);
    assert_eq!(
        urls,
        [
            "GET https://api.github.com/user",
            "GET https://api.github.com/user/emails?per_page=100",
        ]
    );
    assert_eq!(
        read(&found.unwrap()),
        (
            583_231,
            "octocat".to_owned(),
            Some("The Octocat".to_owned()),
            Some("octocat@example.com".to_owned()),
        )
    );
    let (urls, found) = asked(Api::codeberg().identity(), &[(200, HUB), (200, ONE)]);
    assert_eq!(
        urls,
        [
            "GET https://codeberg.org/api/v1/user",
            "GET https://codeberg.org/api/v1/user/emails",
        ]
    );
    assert_eq!(
        read(&found.unwrap()),
        (
            583_231,
            "octocat".to_owned(),
            Some("Mona Lisa".to_owned()),
            Some("octocat@example.com".to_owned()),
        )
    );
    let lab = r#"{"id": 7, "username": "ana", "name": "Ana", "email": "ana@example.com",
        "confirmed_at": "2012-05-23T09:05:22Z", "login": "other", "full_name": "Other"}"#;
    let gitlab = Api::at(Forge::GitLab, "https://git.example/api/v4").unwrap();
    let (urls, found) = asked(gitlab.identity(), &[(200, lab)]);
    assert_eq!(urls, ["GET https://git.example/api/v4/user"]);
    assert_eq!(
        read(&found.unwrap()),
        (
            7,
            "ana".to_owned(),
            Some("Ana".to_owned()),
            Some("ana@example.com".to_owned()),
        )
    );
}

#[test]
fn a_name_is_read_where_the_account_gave_one() {
    for (api, key) in [
        (Api::github(), "name"),
        (Api::codeberg(), "full_name"),
        (Api::gitlab(), "name"),
    ] {
        let login = if api.forge() == Forge::GitLab {
            "username"
        } else {
            "login"
        };
        let shown = |written: &str| {
            let body = format!(r#"{{"id": 1, "{login}": "a", "{key}": {written}}}"#);
            accounted(&api, &body).map(|(_, _, shown, _)| shown)
        };
        assert_eq!(shown(r#""Ana""#), Ok(Some("Ana".to_owned())), "{key}");
        assert_eq!(shown(r#""""#), Ok(None), "{key}");
        assert_eq!(shown("null"), Ok(None), "{key}");
        assert_eq!(shown("7"), Err(Kind::Malformed), "{key}");
        let unnamed = format!(r#"{{"id": 1, "{login}": "a"}}"#);
        assert_eq!(
            accounted(&api, &unnamed),
            Ok((1, "a".to_owned(), None, None)),
            "{key}"
        );
    }
}

#[test]
fn an_account_s_number_is_a_whole_number_of_none_or_more() {
    for api in [Api::github(), Api::codeberg(), Api::gitlab()] {
        let login = if api.forge() == Forge::GitLab {
            "username"
        } else {
            "login"
        };
        let numbered = |written: &str| {
            let body = format!(r#"{{"id": {written}, "{login}": "a"}}"#);
            accounted(&api, &body).map(|(id, _, _, _)| id)
        };
        assert_eq!(numbered("0"), Ok(0));
        assert_eq!(numbered(&MOST_NUMBER.to_string()), Ok(MOST_NUMBER));
        let past = MOST_NUMBER.saturating_add(1).to_string();
        for refused in ["-1", "1.5", r#""7""#, "null", "true", "[7]", past.as_str()] {
            assert_eq!(numbered(refused), Err(Kind::Malformed), "{refused}");
        }
        let unnumbered = format!(r#"{{"{login}": "a"}}"#);
        assert_eq!(accounted(&api, &unnumbered), Err(Kind::Malformed));
    }
}

#[test]
fn a_login_and_a_name_are_read_as_long_as_their_caps() {
    for (api, key, shows) in [
        (Api::github(), "login", "name"),
        (Api::codeberg(), "login", "full_name"),
        (Api::gitlab(), "username", "name"),
    ] {
        let of = |login: &str, shown: &str| {
            let body = format!(r#"{{"id": 1, "{key}": "{login}", "{shows}": "{shown}"}}"#);
            accounted(&api, &body)
                .map(|(_, login, shown, _)| (login.len(), shown.map(|shown| shown.len())))
        };
        let longest = "a".repeat(MOST_LOGIN);
        let widest = "b".repeat(MOST_DISPLAY_NAME);
        assert_eq!(
            of(&longest, &widest),
            Ok((MOST_LOGIN, Some(MOST_DISPLAY_NAME)))
        );
        assert_eq!(of(&format!("{longest}a"), "b"), Err(Kind::TooLong));
        assert_eq!(of("a", &format!("{widest}b")), Err(Kind::TooLong));
        // A cap is of bytes, whatever the script: 512 of two bytes each
        // are read, and one more is not.
        let accented = "\u{e9}".repeat(MOST_DISPLAY_NAME / 2);
        assert_eq!(of("a", &accented), Ok((1, Some(MOST_DISPLAY_NAME))));
        assert_eq!(of("a", &format!("{accented}\u{e9}")), Err(Kind::TooLong));
        for refused in [
            format!(r#"{{"id": 1, "{key}": 7}}"#),
            format!(r#"{{"id": 1, "{key}": null}}"#),
            r#"{"id": 1}"#.to_owned(),
            r#"[{"id": 1}]"#.to_owned(),
            "not json".to_owned(),
        ] {
            assert_eq!(accounted(&api, &refused), Err(Kind::Malformed), "{refused}");
        }
    }
}

#[test]
fn only_an_address_both_primary_and_verified_is_taken() {
    let taken = Ok(Some("octocat@example.com".to_owned()));
    for api in hubs() {
        let of = |addresses: &str| listed(&api, addresses);
        assert_eq!(of(ONE), taken);
        assert_eq!(of("[]"), Ok(None));
        // The primary address is the one taken, wherever it is listed,
        // and no other address stands in for it.
        assert_eq!(
            of(
                r#"[{"email": "old@example.com", "primary": false, "verified": true},
                    {"email": "octocat@example.com", "primary": true, "verified": true},
                    {"email": "", "primary": false, "verified": false}]"#
            ),
            taken
        );
        assert_eq!(
            of(
                r#"[{"email": "new@example.com", "primary": true, "verified": false},
                    {"email": "old@example.com", "primary": false, "verified": true}]"#
            ),
            Ok(None)
        );
        assert_eq!(
            of(r#"[{"email": "old@example.com", "primary": false, "verified": true}]"#),
            Ok(None)
        );
        // An address that is not taken is not held to what one is.
        assert_eq!(
            of(r#"[{"email": "a b", "primary": true, "verified": false}]"#),
            Ok(None)
        );
        // No account has two primary addresses, verified or not.
        for second in ["true", "false"] {
            let twice = format!(
                r#"[{{"email": "a@example.com", "primary": true, "verified": true}},
                    {{"email": "b@example.com", "primary": true, "verified": {second}}}]"#
            );
            assert_eq!(of(&twice), Err(Kind::Malformed), "{second}");
        }
    }
}

#[test]
fn an_address_taken_is_one_a_header_carries() {
    for api in hubs() {
        let of = |address: &str| {
            let one = format!(r#"[{{"email": "{address}", "primary": true, "verified": true}}]"#);
            listed(&api, &one).map(|email| email.map(|email| email.len()))
        };
        let longest = format!("{}@example.com", "a".repeat(MOST_EMAIL - 12));
        assert_eq!(of(&longest), Ok(Some(MOST_EMAIL)));
        assert_eq!(of(&format!("a{longest}")), Err(Kind::TooLong));
        assert_eq!(of("\u{e9}@example.com"), Ok(Some(14)));
        for refused in [
            "",
            "a b@example.com",
            r"a@example.com\r\nBcc:b@example.com",
            r"a\u0000@example.com",
            r"a\u001f@example.com",
            r"a\u007f@example.com",
            r"a\u0085@example.com",
            r"a\u009f@example.com",
        ] {
            assert_eq!(of(refused), Err(Kind::Malformed), "{refused}");
        }
        // The first past the controls, and the first past a space, are
        // any other character.
        assert_eq!(of(r"a\u00a0@example.com"), Ok(Some(15)));
        assert_eq!(of("a!@example.com"), Ok(Some(14)));
    }
}

#[test]
fn a_list_of_addresses_is_read_as_far_as_its_cap() {
    for api in hubs() {
        assert_eq!(listed(&api, &many(MOST_EMAILS)), Ok(None));
        assert_eq!(listed(&api, &many(MOST_EMAILS + 1)), Err(Kind::TooLong));
        for refused in [
            r#"{"email": "a@example.com", "primary": true, "verified": true}"#,
            r#"[["a@example.com", true, true]]"#,
            r#"[{"email": 7, "primary": false, "verified": false}]"#,
            r#"[{"email": null, "primary": false, "verified": false}]"#,
            r#"[{"primary": false, "verified": false}]"#,
            r#"[{"email": "a@example.com", "primary": "true", "verified": true}]"#,
            r#"[{"email": "a@example.com", "primary": 1, "verified": true}]"#,
            r#"[{"email": "a@example.com", "primary": null, "verified": true}]"#,
            r#"[{"email": "a@example.com", "verified": true}]"#,
            r#"[{"email": "a@example.com", "primary": true, "verified": "true"}]"#,
            r#"[{"email": "a@example.com", "primary": true, "verified": null}]"#,
            r#"[{"email": "a@example.com", "primary": true}]"#,
            r#"[{"email": "a@example.com", "primary": true, "primary": true, "verified": true}]"#,
            "null",
            "not json",
        ] {
            assert_eq!(listed(&api, refused), Err(Kind::Malformed), "{refused}");
        }
    }
}

#[test]
fn gitlab_s_address_is_taken_where_it_says_when_it_was_confirmed() {
    let of = |rest: &str| confirmed(&format!(r#"{{"id": 1, "username": "a"{rest}}}"#));
    let taken = Ok(Some("ana@example.com".to_owned()));
    let at = r#""confirmed_at": "2012-05-23T09:05:22.148+02:00""#;
    assert_eq!(of(&format!(r#", "email": "ana@example.com", {at}"#)), taken);
    assert_eq!(of(r#", "email": "ana@example.com""#), Ok(None));
    assert_eq!(
        of(r#", "email": "ana@example.com", "confirmed_at": null"#),
        Ok(None)
    );
    assert_eq!(of(&format!(", {at}")), Ok(None));
    assert_eq!(of(&format!(r#", "email": null, {at}"#)), Ok(None));
    assert_eq!(of(""), Ok(None));
    // An address that is not taken is not held to what one is.
    assert_eq!(of(r#", "email": "a b""#), Ok(None));
    let long = "a".repeat(MOST_EMAIL + 1);
    assert_eq!(of(&format!(r#", "email": "{long}""#)), Ok(None));
    assert_eq!(
        of(&format!(r#", "email": "{long}", {at}"#)),
        Err(Kind::TooLong)
    );
    for refused in [
        format!(r#", "email": "", {at}"#),
        format!(r#", "email": "a b@example.com", {at}"#),
        format!(r#", "email": "a\u0007@example.com", {at}"#),
        format!(r#", "email": 7, {at}"#),
        r#", "email": 7"#.to_owned(),
        r#", "email": "ana@example.com", "confirmed_at": "yesterday""#.to_owned(),
        r#", "email": "ana@example.com", "confirmed_at": """#.to_owned(),
        r#", "email": "ana@example.com", "confirmed_at": true"#.to_owned(),
        r#", "confirmed_at": "yesterday""#.to_owned(),
    ] {
        assert_eq!(of(&refused), Err(Kind::Malformed), "{refused}");
    }
}

#[test]
fn a_refusal_is_the_forge_s_at_either_request() {
    let said = r#"{"message": "Bad credentials: password=hunter2"}"#;
    for (status, kind) in [
        (401, Kind::Unauthorized),
        (403, Kind::Forbidden),
        (404, Kind::Answered),
        (500, Kind::Answered),
    ] {
        for api in [Api::github(), Api::codeberg(), Api::gitlab()] {
            let (urls, found) = asked(api.identity(), &[(status, said)]);
            let error = found.unwrap_err();
            assert_eq!((error.reason(), error.status()), (kind, Some(status)));
            assert_eq!(urls.len(), 1);
            let kept = error.said().map(|kept| kept.as_str().to_owned());
            assert!(!kept.is_some_and(|kept| kept.contains("hunter2")));
            assert!(!error.to_string().contains("hunter2"), "{error}");
            assert!(!format!("{error:?}").contains("hunter2"), "{error:?}");
        }
        for api in hubs() {
            let (urls, found) = asked(api.identity(), &[(200, HUB), (status, said)]);
            let error = found.unwrap_err();
            assert_eq!((error.reason(), error.status()), (kind, Some(status)));
            assert_eq!(urls.len(), 2);
            assert!(!error.to_string().contains("hunter2"), "{error}");
        }
    }
}

#[test]
fn an_answer_is_read_within_the_most_bytes_of_its_api() {
    for api in [Api::github(), Api::codeberg(), Api::gitlab()] {
        let api = api.limits(Limits::new().answer(9));
        let mut identifying = api.identity();
        let ran = driven(&mut identifying, &mut std::iter::empty());
        assert_eq!(ran.sent[0].most, Some(9));
        let cut = response(200, &[], HUB).within(9);
        let error = driven(&mut identifying, &mut std::iter::once(cut))
            .came
            .unwrap()
            .unwrap_err();
        assert_eq!((error.reason(), error.most()), (Kind::TooLong, Some(9)));
    }
    for api in hubs() {
        let api = api.limits(Limits::new().answer(200));
        let mut identifying = api.identity();
        let answers = [
            response(200, &[], HUB).within(200),
            response(200, &[], many(4)).within(200),
        ];
        let ran = driven(&mut identifying, &mut answers.into_iter());
        assert_eq!(ran.sent[1].most, Some(200));
        let error = ran.came.unwrap().unwrap_err();
        assert_eq!((error.reason(), error.most()), (Kind::TooLong, Some(200)));
    }
}

#[test]
fn a_flow_started_again_asks_for_the_account_again() {
    for api in hubs() {
        let mut identifying = api.identity();
        let first = identifying.start();
        let step = identifying.answer(response(200, &[], HUB)).unwrap();
        let Step::Send(emails) = step else {
            unreachable!("the addresses are asked for after the account")
        };
        assert_ne!(url(&emails), url(&first));
        assert_eq!(url(&identifying.start()), url(&first));
        let again = identifying.answer(response(200, &[], HUB)).unwrap();
        assert!(matches!(&again, Step::Send(next) if url(next) == url(&emails)));
        let done = identifying.answer(response(200, &[], ONE)).unwrap();
        let Step::Done(found) = done else {
            unreachable!("the addresses are the last asked for")
        };
        assert_eq!(found.email(), Some("octocat@example.com"));
    }
}

fn authorization(request: &Request) -> Option<String> {
    lunarlight_testkit::exchange::header(request, "Authorization")
}

#[test]
fn a_token_bound_to_its_forge_s_hosts_goes_with_each_request_and_nowhere_else() {
    let token = || {
        let secret: Secret<String> = Secret::named("USER_TOKEN", "t0ken");
        Token::Access(secret.only_to(["api.github.com", "codeberg.org"]).unwrap())
    };
    for (api, carried) in [
        (Api::github(), "Bearer t0ken"),
        (Api::codeberg(), "token t0ken"),
    ] {
        let mut identifying = api.token(token()).unwrap().identity();
        assert!(!format!("{identifying:?}").contains("t0ken"));
        let answers = [response(200, &[], HUB), response(200, &[], ONE)];
        let ran = driven(&mut identifying, &mut answers.into_iter());
        assert_eq!(ran.sent.len(), 2);
        for request in &ran.sent {
            assert_eq!(authorization(request).as_deref(), Some(carried));
            assert_eq!(request.misdirected(), None);
        }
        assert!(!format!("{:?}", ran.sent).contains("t0ken"));
        assert!(!format!("{identifying:?}").contains("t0ken"));
    }
    for forge in [Forge::GitHub, Forge::Forgejo, Forge::GitLab] {
        let elsewhere = Api::at(forge, "https://git.evil.example/api")
            .unwrap()
            .token(token())
            .unwrap();
        let mut identifying = elsewhere.identity();
        let answers = [response(200, &[], HUB), response(200, &[], ONE)];
        let ran = driven(&mut identifying, &mut answers.into_iter());
        for request in &ran.sent {
            let refused = request.misdirected().unwrap();
            assert_eq!(refused.secret(), Some("USER_TOKEN"));
            assert_eq!(refused.host(), Some("git.evil.example"));
        }
    }
    let unbound = Api::gitlab().identity().start();
    assert_eq!(authorization(&unbound), None);
}

#[test]
fn each_forge_s_scopes_are_named() {
    assert_eq!(GITHUB_IDENTITY_SCOPES, ["read:user", "user:email"]);
    assert_eq!(GITLAB_IDENTITY_SCOPES, ["read_user"]);
    assert_eq!(FORGEJO_IDENTITY_SCOPES, ["read:user"]);
    assert_eq!(identity_scopes(Forge::GitHub), GITHUB_IDENTITY_SCOPES);
    assert_eq!(identity_scopes(Forge::GitLab), GITLAB_IDENTITY_SCOPES);
    assert_eq!(identity_scopes(Forge::Forgejo), FORGEJO_IDENTITY_SCOPES);
}
