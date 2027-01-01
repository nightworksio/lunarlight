use lunarlight_encoding::encode_base64url;
use lunarlight_http::{Headers, Method, UnansweredKind};

use lunarlight_testkit::exchange::header;

use super::*;

/// An invented JWT whose claims are `claims`.
fn jwt(claims: &str) -> String {
    let part = |text: &str| encode_base64url(text.as_bytes());
    format!(
        "{}.{}.{}",
        part(r#"{"alg":"RS256","typ":"JWT"}"#),
        part(claims),
        part("an invented signature")
    )
}

fn variables<'a>(pairs: &[(&'a str, &'a str)]) -> Variables<'a> {
    pairs.iter().copied().collect()
}

fn github<'a>(more: &[(&'a str, &'a str)]) -> Variables<'a> {
    let mut pairs = vec![
        ("GITHUB_ACTIONS", "true"),
        (
            GITHUB_REQUEST_URL,
            "https://token.example/idtoken?api-version=2.0",
        ),
        (GITHUB_REQUEST_TOKEN, "an-invented-request-token"),
    ];
    pairs.extend_from_slice(more);
    variables(&pairs)
}

fn azure<'a>(more: &[(&'a str, &'a str)]) -> Variables<'a> {
    let mut pairs = vec![
        ("TF_BUILD", "True"),
        (
            AZURE_REQUEST_URL,
            "https://dev.example/acme/_apis/oidctoken",
        ),
        (AZURE_ACCESS_TOKEN, "an-invented-access-token"),
    ];
    pairs.extend_from_slice(more);
    variables(&pairs)
}

fn asked(variables: &Variables, ask: &Ask) -> Asking {
    match id_token(variables, ask).unwrap() {
        Found::Asked(asking) => asking,
        Found::Held(_) => panic!("held, not asked"),
    }
}

fn held(variables: &Variables, ask: &Ask) -> String {
    match id_token(variables, ask).unwrap() {
        Found::Held(token) => token.expose().clone(),
        Found::Asked(_) => panic!("asked, not held"),
    }
}

fn kind(variables: &Variables, ask: &Ask) -> IdTokenKind {
    id_token(variables, ask).unwrap_err().reason()
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

#[test]
fn github_is_asked_for_the_audience_with_its_request_token() {
    let asking = asked(
        &github(&[]),
        &Ask::new().audience("https://sts.example/a b"),
    );
    let request = asking.request();
    assert_eq!(asking.ci(), Ci::GithubActions);
    assert_eq!(request.method, Method::Get);
    assert_eq!(
        request.url.expose().as_str(),
        "https://token.example/idtoken?api-version=2.0&audience=https%3A%2F%2Fsts.example%2Fa%20b"
    );
    assert_eq!(
        header(&request, "authorization").as_deref(),
        Some("Bearer an-invented-request-token")
    );
    assert_eq!(
        header(&request, "accept").as_deref(),
        Some("application/json")
    );
    assert_eq!(request.most, Some(MOST_ID_TOKEN_ANSWER_BYTES));
}

#[test]
fn a_url_with_no_query_takes_the_audience_as_its_query_and_none_is_added_unasked() {
    let bare = github(&[(GITHUB_REQUEST_URL, "https://token.example/idtoken")]);
    let asking = asked(&bare, &Ask::new().audience("aud"));
    assert_eq!(
        asking.request().url.expose().as_str(),
        "https://token.example/idtoken?audience=aud"
    );
    let asking = asked(&bare, &Ask::new());
    assert_eq!(
        asking.request().url.expose().as_str(),
        "https://token.example/idtoken"
    );
}

#[test]
fn the_request_shows_neither_its_url_nor_its_token() {
    let asking = asked(&github(&[]), &Ask::new());
    let shown = format!("{asking:?} {}", asking.request());
    assert_eq!(
        format!("{asking:?}"),
        format!(
            "Asking {{ ci: GithubActions, request: {:?}, audience: None, .. }}",
            asking.request()
        )
    );
    assert!(!shown.contains("an-invented-request-token"), "{shown}");
    assert!(!shown.contains("idtoken"), "{shown}");
}

#[test]
fn each_secret_of_a_request_is_shown_by_the_name_it_was_read_from() {
    let asking = asked(&github(&[]), &Ask::new().audience("sts.example"));
    let shown = format!("{:?} {}", asking.request(), asking.request().url);
    assert!(
        shown.contains("[REDACTED:ACTIONS_ID_TOKEN_REQUEST_URL]&audience=sts.example"),
        "{shown}"
    );
    assert!(
        shown.contains("[REDACTED:ACTIONS_ID_TOKEN_REQUEST_TOKEN]"),
        "{shown}"
    );
    let azure = asked(&azure(&[(AZURE_SERVICE_CONNECTION, "conn")]), &Ask::new());
    let shown = format!("{:?} {}", azure.request(), azure.request().url);
    assert!(
        shown.contains("[REDACTED:SYSTEM_OIDCREQUESTURI]?api-version=7.1&serviceConnectionId=conn"),
        "{shown}"
    );
    assert!(shown.contains("[REDACTED:SYSTEM_ACCESSTOKEN]"), "{shown}");
    assert!(!shown.contains("an-invented-access-token"), "{shown}");
}

#[test]
fn github_is_asked_with_a_url_and_a_token_the_caller_holds() {
    let url = Secret::named("STORED_URL", "https://token.example/idtoken".to_owned());
    let token = || Secret::named("STORED_TOKEN", "an-invented-request-token".to_owned());
    let asking = Asking::github(&url, token(), &Ask::new().audience("a b")).unwrap();
    assert_eq!(asking.ci(), Ci::GithubActions);
    let request = asking.request();
    assert_eq!(
        request.url.expose().as_str(),
        "https://token.example/idtoken?audience=a%20b"
    );
    assert_eq!(
        header(&request, "authorization").as_deref(),
        Some("Bearer an-invented-request-token")
    );
    let shown = format!("{request:?} {}", request.url);
    assert!(
        shown.contains("[REDACTED:STORED_URL]?audience=a%20b"),
        "{shown}"
    );
    assert!(shown.contains("[REDACTED:STORED_TOKEN]"), "{shown}");
    // The request token goes to `https`, or plain `http` to this machine.
    for (written, kind) in [
        ("http://token.example/idtoken", Some(IdTokenKind::Address)),
        (
            "https://user:pass@token.example/",
            Some(IdTokenKind::Address),
        ),
        ("not a url", Some(IdTokenKind::Address)),
        ("http://127.0.0.1:8080/idtoken", None),
    ] {
        let url = Secret::new(written.to_owned());
        let answer = Asking::github(&url, token(), &Ask::new());
        assert_eq!(answer.err().map(|error| error.reason()), kind, "{written}");
    }
    // Unnamed, they are shown as redacted, with no name.
    let unnamed = Secret::new("https://token.example/x".to_owned());
    let asking = Asking::github(&unnamed, Secret::new("t".to_owned()), &Ask::new()).unwrap();
    let shown = format!("{:?}", asking.request());
    assert!(
        !shown.contains("token.example") && shown.contains("[REDACTED]"),
        "{shown}"
    );
}

#[test]
fn forgejo_and_gitea_are_asked_as_github_is_where_their_runner_sets_the_variables() {
    for (marker, ci) in [
        ("FORGEJO_ACTIONS", Ci::ForgejoActions),
        ("GITEA_ACTIONS", Ci::GiteaActions),
    ] {
        let asking = asked(&github(&[(marker, "true")]), &Ask::new());
        assert_eq!(asking.ci(), ci);
    }
}

#[test]
fn a_github_job_not_granted_the_token_is_told_so() {
    let ungranted = variables(&[("GITHUB_ACTIONS", "true")]);
    assert_eq!(kind(&ungranted, &Ask::new()), IdTokenKind::NotGranted);
    let half = variables(&[
        ("GITHUB_ACTIONS", "true"),
        (GITHUB_REQUEST_URL, "https://t.example"),
    ]);
    assert_eq!(kind(&half, &Ask::new()), IdTokenKind::NotGranted);
}

#[test]
fn a_request_token_a_header_cannot_carry_as_it_is_is_refused_before_it_is_asked_with() {
    for token in ["t\n", "t\r\nX-Other: 1", " t", "t ", "t\u{f6}"] {
        let github = github(&[(GITHUB_REQUEST_TOKEN, token)]);
        assert_eq!(
            kind(&github, &Ask::new()),
            IdTokenKind::BadToken,
            "{token:?}"
        );
        let azure = azure(&[(AZURE_SERVICE_CONNECTION, "c"), (AZURE_ACCESS_TOKEN, token)]);
        assert_eq!(
            kind(&azure, &Ask::new()),
            IdTokenKind::BadToken,
            "{token:?}"
        );
        let url = Secret::new("https://t.example".to_owned());
        let held = Asking::github(&url, Secret::new(token.to_owned()), &Ask::new());
        assert_eq!(held.unwrap_err().reason(), IdTokenKind::BadToken);
    }
    // An address that may not be asked is the caller's own text and no
    // secret, so it is refused first.
    let both = github(&[
        (GITHUB_REQUEST_URL, "http://token.example/idtoken"),
        (GITHUB_REQUEST_TOKEN, "t\n"),
    ]);
    assert_eq!(kind(&both, &Ask::new()), IdTokenKind::Address);
    let said = IdTokenError::new(IdTokenKind::BadToken, Some(Ci::AzurePipelines)).to_string();
    assert!(said.contains("Azure Pipelines"), "{said}");
}

#[test]
fn a_token_is_asked_of_https_alone_or_of_this_machine() {
    let plain = github(&[(GITHUB_REQUEST_URL, "http://token.example/idtoken")]);
    assert_eq!(kind(&plain, &Ask::new()), IdTokenKind::Address);
    let local = github(&[(GITHUB_REQUEST_URL, "http://localhost:8080/idtoken")]);
    assert!(id_token(&local, &Ask::new()).is_ok());
    let login = github(&[(GITHUB_REQUEST_URL, "https://user:pass@token.example/")]);
    assert_eq!(kind(&login, &Ask::new()), IdTokenKind::Address);
}

#[test]
fn an_address_refused_says_what_is_wrong_with_it() {
    for (url, fault) in [
        ("http://token.example/idtoken", Fault::Plain),
        ("https://user:pass@token.example/", Fault::Login),
        ("https://token.example/idtoken#part", Fault::Fragment),
        ("ftp://token.example/", Fault::Scheme),
    ] {
        let named = github(&[(GITHUB_REQUEST_URL, url)]);
        let error = id_token(&named, &Ask::new()).unwrap_err();
        assert_eq!(
            (error.reason(), error.fault()),
            (IdTokenKind::Address, Some(fault)),
            "{url}"
        );
        assert_eq!(error.ci(), Some(Ci::GithubActions));
        assert_eq!(
            error.to_string(),
            format!("GitHub Actions names an address for ID tokens that is refused: {fault}")
        );
        let url = Secret::new(url.to_owned());
        let held = Asking::github(&url, Secret::new("t".to_owned()), &Ask::new());
        assert_eq!(held.unwrap_err(), error);
    }
}

#[test]
fn github_s_answer_is_read_under_value() {
    let token = jwt(r#"{"aud":"aud","sub":"repo:acme/app"}"#);
    let asking = asked(&github(&[]), &Ask::new().audience("aud"));
    let read = asking.read(&answer(200, &format!(r#"{{"count":1,"value":"{token}"}}"#)));
    assert_eq!(read.unwrap().expose(), &token);
}

#[test]
fn an_answer_that_is_no_success_is_refused_with_what_was_said_withheld() {
    let asking = asked(&github(&[]), &Ask::new());
    let token = ["ghp", "_0123456789abcdef", "ABCDEF0123456789abcd"].concat();
    let error = asking
        .read(&answer(
            403,
            &format!(r#"{{"message":"Bad credentials","token":"{token}"}}"#),
        ))
        .unwrap_err();
    assert_eq!(error.reason(), IdTokenKind::Refused);
    assert_eq!(error.status(), Some(403));
    let said = error.said().unwrap().as_str();
    assert!(!said.contains(&token), "{said}");
    assert!(
        error
            .to_string()
            .starts_with("GitHub Actions refused the request for an ID token (403): ")
    );
    // The call's refusal is beneath, and no client's account of a silence.
    let beneath = std::error::Error::source(&error);
    assert!(beneath.is_some());
    assert_eq!(
        beneath
            .and_then(|beneath| beneath.downcast_ref::<CallError>())
            .map(CallError::status),
        Some(403)
    );
    assert_eq!(error.unanswered_by(), None);
}

#[test]
fn an_answer_with_no_token_is_unanswered() {
    let asking = asked(&github(&[]), &Ask::new());
    // Of two tokens under one name another reader may hand on the first.
    let token = jwt(r#"{"sub":"repo:acme/app"}"#);
    let twice = format!(r#"{{"value":"{token}","value":"{token}"}}"#);
    for body in [
        "not json",
        "{}",
        r#"{"value":""}"#,
        r#"{"value":7}"#,
        "[]",
        twice.as_str(),
    ] {
        let error = asking.read(&answer(200, body)).unwrap_err();
        assert_eq!(error.reason(), IdTokenKind::Unanswered, "{body}");
    }
    let mut html = answer(200, "{}");
    html.headers
        .add("Content-Type", SecretText::plain("text/html"));
    assert_eq!(
        asking.read(&html).unwrap_err().reason(),
        IdTokenKind::Unanswered
    );
}

#[test]
fn an_answer_longer_than_is_read_is_too_long() {
    let asking = asked(&github(&[]), &Ask::new());
    let long =
        answer(200, &"x".repeat(MOST_ID_TOKEN_ANSWER_BYTES + 1)).within(MOST_ID_TOKEN_ANSWER_BYTES);
    let refused = asking.read(&long).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.most()),
        (IdTokenKind::TooLong, Some(MOST_ID_TOKEN_ANSWER_BYTES))
    );
    // An answer cut shorter than the request asked, as an egress policy
    // cuts it, names the limit that held.
    let cut = answer(200, "{}").within(1);
    let refused = asking.read(&cut).unwrap_err();
    assert_eq!(refused.most(), Some(1));
    assert_eq!(
        refused.to_string(),
        "GitHub Actions answered the request for an ID token with more than is read, which is 1 byte \
         (200)"
    );
    // An answer read within no limit names none.
    let unbound = Response {
        body: None,
        ..answer(200, "{}")
    };
    let refused = asking.read(&unbound).unwrap_err();
    assert_eq!(refused.most(), None);
    assert_eq!(
        refused.to_string(),
        "GitHub Actions answered the request for an ID token with more than is read (200)"
    );
}

#[test]
fn the_flow_asks_once_and_reads_the_answer() {
    let token = jwt(r#"{"aud":"a"}"#);
    let mut asking = asked(&github(&[]), &Ask::new());
    assert_eq!(asking.start(), asking.request());
    let Step::Done(read) = asking
        .answer(answer(200, &format!(r#"{{"value":"{token}"}}"#)))
        .unwrap()
    else {
        panic!("one request is enough");
    };
    assert_eq!(read.expose(), &token);
}

#[test]
fn nothing_answering_is_unreachable() {
    let url = SecretText::plain("https://token.example");
    let http = HttpError::new(UnansweredKind::Unconnected, &url, "refused");
    let error = IdTokenError::from(http.clone());
    assert_eq!(error.reason(), IdTokenKind::Unreachable);
    assert_eq!(error.unanswered_by(), Some(&http));
    assert_eq!(
        std::error::Error::source(&error).map(ToString::to_string),
        Some(http.to_string())
    );
    assert_eq!(
        (error.status(), error.said(), error.most()),
        (None, None, None)
    );
    assert!(
        error
            .to_string()
            .starts_with("the request for an ID token went unanswered: ")
    );
}

/// Sent by `run`, the CI asked is named where nothing answered it.
#[test]
fn nothing_answering_the_ci_asked_names_it() {
    let asking = asked(&github(&[]), &Ask::new());
    // Nothing is scripted: the request strays, and its refusal is the test.
    let http = lunarlight_testkit::ScriptedHttp::default().strays_answered();
    let error = lunarlight_testkit::answered(lunarlight_http::run(asking, &http))
        .unwrap()
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.ci()),
        (IdTokenKind::Unreachable, Some(Ci::GithubActions))
    );
    assert!(error.unanswered_by().is_some());
}

#[test]
fn azure_is_asked_for_the_service_connection_with_the_access_token() {
    let found = azure(&[(AZURE_SERVICE_CONNECTION, "conn 1")]);
    let request = asked(&found, &Ask::new()).request();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://dev.example/acme/_apis/oidctoken?api-version=7.1&serviceConnectionId=conn%201"
    );
    assert_eq!(
        header(&request, "authorization").as_deref(),
        Some("Bearer an-invented-access-token")
    );
    assert_eq!(
        header(&request, "content-type").as_deref(),
        Some("application/json")
    );
    let named = asked(&found, &Ask::new().service_connection("other")).request();
    assert!(
        named
            .url
            .expose()
            .as_str()
            .ends_with("&serviceConnectionId=other")
    );
}

#[test]
fn azure_s_answer_is_read_under_oidc_token_and_checked_for_the_audience() {
    let token = jwt(r#"{"aud":"api://AzureADTokenExchange"}"#);
    let body = format!(r#"{{"oidcToken":"{token}"}}"#);
    let found = azure(&[(AZURE_SERVICE_CONNECTION, "conn")]);
    let asking = asked(&found, &Ask::new().audience("api://AzureADTokenExchange"));
    assert_eq!(asking.read(&answer(200, &body)).unwrap().expose(), &token);
    let elsewhere = asked(&found, &Ask::new().audience("api://elsewhere"));
    assert_eq!(
        elsewhere.read(&answer(200, &body)).unwrap_err().reason(),
        IdTokenKind::Audience
    );
}

#[test]
fn azure_with_no_service_connection_or_no_access_token_is_told_what_to_give() {
    let unnamed = id_token(&azure(&[]), &Ask::new()).unwrap_err();
    assert_eq!(unnamed.reason(), IdTokenKind::Unnamed);
    assert!(unnamed.to_string().contains(AZURE_SERVICE_CONNECTION));
    let unmapped = variables(&[
        ("TF_BUILD", "True"),
        (AZURE_REQUEST_URL, "https://d.example"),
    ]);
    let error = id_token(&unmapped, &Ask::new()).unwrap_err();
    assert_eq!(error.reason(), IdTokenKind::NotGranted);
    assert!(error.to_string().contains("System.AccessToken"), "{error}");
    let insecure = azure(&[
        (AZURE_SERVICE_CONNECTION, "c"),
        (AZURE_REQUEST_URL, "ftp://d.example"),
    ]);
    assert_eq!(kind(&insecure, &Ask::new()), IdTokenKind::Address);
}

#[test]
fn gitlab_holds_the_token_in_the_variable_the_caller_names() {
    let token = jwt(r#"{"aud":["https://a.example","https://b.example"]}"#);
    let gitlab = variables(&[("GITLAB_CI", "true"), ("SIGSTORE_ID_TOKEN", &token)]);
    let ask = Ask::new().variable("SIGSTORE_ID_TOKEN");
    assert_eq!(held(&gitlab, &ask), token);
    assert_eq!(
        held(&gitlab, &ask.clone().audience("https://b.example")),
        token
    );
    assert_eq!(
        kind(&gitlab, &ask.audience("https://c.example")),
        IdTokenKind::Audience
    );
    let unnamed = id_token(&gitlab, &Ask::new()).unwrap_err();
    assert_eq!(unnamed.reason(), IdTokenKind::Unnamed);
    assert!(unnamed.to_string().contains("id_tokens"), "{unnamed}");
    assert_eq!(
        kind(&gitlab, &Ask::new().variable("NOT_THERE")),
        IdTokenKind::NotSet
    );
}

#[test]
fn circleci_holds_the_newer_token_first() {
    let old = jwt(r#"{"aud":"org"}"#);
    let new = jwt(r#"{"aud":"org","v":2}"#);
    let both = variables(&[
        ("CIRCLECI", "true"),
        ("CIRCLE_OIDC_TOKEN", &old),
        ("CIRCLE_OIDC_TOKEN_V2", &new),
    ]);
    assert_eq!(held(&both, &Ask::new()), new);
    let first = variables(&[("CIRCLECI", "true"), ("CIRCLE_OIDC_TOKEN", &old)]);
    assert_eq!(held(&first, &Ask::new().audience("org")), old);
    let none = variables(&[("CIRCLECI", "true")]);
    assert_eq!(kind(&none, &Ask::new()), IdTokenKind::NotSet);
}

#[test]
fn a_named_variable_is_read_on_any_ci_and_none_is_asked() {
    let token = jwt("{}");
    let github = github(&[("MY_TOKEN", &token)]);
    assert_eq!(held(&github, &Ask::new().variable("MY_TOKEN")), token);
    let jenkins = variables(&[("BUILD_TAG", "jenkins-app-7"), ("MY_TOKEN", &token)]);
    assert_eq!(held(&jenkins, &Ask::new().variable("MY_TOKEN")), token);
}

#[test]
fn bitbucket_holds_a_step_s_token_where_the_step_asks_for_one() {
    let token = jwt(r#"{"aud":"ari:cloud:bitbucket::workspace/0000"}"#);
    let step = variables(&[("BITBUCKET_BUILD_NUMBER", "7"), (BITBUCKET_TOKEN, &token)]);
    let ask = Ask::new().audience("ari:cloud:bitbucket::workspace/0000");
    assert_eq!(held(&step, &ask), token);
    let error = id_token(&variables(&[("BITBUCKET_BUILD_NUMBER", "7")]), &Ask::new()).unwrap_err();
    assert_eq!(error.reason(), IdTokenKind::NotSet);
    assert_eq!(
        error.to_string(),
        "Bitbucket Pipelines set no variable that holds the ID token"
    );
}

#[test]
fn a_ci_with_no_token_here_and_no_ci_are_each_told() {
    for marker in [("BUILDKITE", "true"), ("BUILD_TAG", "j")] {
        let error = id_token(&variables(&[marker]), &Ask::new()).unwrap_err();
        assert_eq!(error.reason(), IdTokenKind::Unsupported, "{marker:?}");
        assert!(error.ci().is_some());
    }
    let error = id_token(&variables(&[]), &Ask::new()).unwrap_err();
    assert_eq!(error.reason(), IdTokenKind::NoCi);
    assert_eq!(error.ci(), None);
}

#[test]
fn a_token_that_is_no_jwt_is_unreadable() {
    let part = |text: &str| encode_base64url(text.as_bytes());
    let header = part(r#"{"alg":"none"}"#);
    let claims = part("{}");
    let cases = [
        "not.a.jwt".to_owned(),
        format!("{header}.{claims}"),
        format!("{header}.{claims}."),
        format!("{header}.{claims}.c2ln.more"),
        format!("{header}.{}.c2ln", part("[1]")),
        format!("{}.{claims}.c2ln", part("[1]")),
        format!("{header}.{claims}=.c2ln"),
        format!("{header}.{claims}.c2ln=="),
        format!("{header}.{claims}.{}", "c".repeat(MOST_ID_TOKEN_BYTES)),
    ];
    for token in cases {
        let gitlab = variables(&[("GITLAB_CI", "true"), ("T", &token)]);
        assert_eq!(
            kind(&gitlab, &Ask::new().variable("T")),
            IdTokenKind::Unreadable,
            "{token}"
        );
    }
}

#[test]
fn a_token_with_no_audience_is_not_meant_for_one_asked() {
    for claims in ["{}", r#"{"aud":7}"#, r#"{"aud":[7]}"#] {
        let token = jwt(claims);
        let gitlab = variables(&[("GITLAB_CI", "true"), ("T", &token)]);
        assert_eq!(
            kind(&gitlab, &Ask::new().variable("T").audience("a")),
            IdTokenKind::Audience,
            "{claims}"
        );
    }
}

#[test]
fn a_token_held_is_a_secret_that_shows_nothing() {
    let token = jwt("{}");
    let gitlab = variables(&[("GITLAB_CI", "true"), ("T", &token)]);
    let Found::Held(secret) = id_token(&gitlab, &Ask::new().variable("T")).unwrap() else {
        panic!("held");
    };
    assert!(!format!("{secret:?} {secret}").contains(&token));
}

#[test]
fn every_kind_has_its_name_and_says_what_to_do() {
    let all = [
        (IdTokenKind::NoCi, "no_ci", None),
        (IdTokenKind::Unsupported, "unsupported", Some(Ci::Jenkins)),
        (IdTokenKind::Unnamed, "unnamed", Some(Ci::GitlabCi)),
        (IdTokenKind::Unnamed, "unnamed", Some(Ci::AzurePipelines)),
        (IdTokenKind::NotSet, "not_set", Some(Ci::Circleci)),
        (
            IdTokenKind::NotGranted,
            "not_granted",
            Some(Ci::GithubActions),
        ),
        (
            IdTokenKind::NotGranted,
            "not_granted",
            Some(Ci::AzurePipelines),
        ),
        (IdTokenKind::BadToken, "bad_token", Some(Ci::GithubActions)),
        (IdTokenKind::Address, "address", Some(Ci::GithubActions)),
        (IdTokenKind::Refused, "refused", Some(Ci::GithubActions)),
        (IdTokenKind::TooLong, "too_long", Some(Ci::GithubActions)),
        (
            IdTokenKind::Unanswered,
            "unanswered",
            Some(Ci::AzurePipelines),
        ),
        (IdTokenKind::Unreadable, "unreadable", Some(Ci::GitlabCi)),
        (IdTokenKind::Audience, "audience", Some(Ci::Circleci)),
        (IdTokenKind::Unreachable, "unreachable", None),
    ];
    for (reason, name, ci) in all {
        let error = IdTokenError::new(reason, ci);
        assert_eq!(error.kind(), name);
        assert_eq!(error.ci(), ci);
        assert_eq!(error.status(), None);
        assert_eq!(error.said(), None);
        assert_eq!(error.fault(), None);
        assert!(std::error::Error::source(&error).is_none());
        let said = error.to_string();
        assert_ne!(said, "");
        if let Some(ci) = ci {
            assert!(
                said.contains(ci.title()) || reason == IdTokenKind::Unreachable,
                "{said}"
            );
        }
    }
    assert_eq!(
        IdTokenError::new(IdTokenKind::Refused, None).to_string(),
        "the CI refused the request for an ID token"
    ); // Each CI is told what to change in its own words: Azure's step maps
    // its access token, any other job asks for the permission.
    let said = |reason, ci| IdTokenError::new(reason, Some(ci)).to_string();
    for (ci, granted, unnamed) in [
        (
            Ci::AzurePipelines,
            AZURE_ACCESS_TOKEN,
            AZURE_SERVICE_CONNECTION,
        ),
        (Ci::GithubActions, GITHUB_REQUEST_TOKEN, "id_tokens"),
    ] {
        let not_granted = said(IdTokenKind::NotGranted, ci);
        assert!(not_granted.contains(granted), "{not_granted}");
        let not_named = said(IdTokenKind::Unnamed, ci);
        assert!(not_named.contains(unnamed), "{not_named}");
    }
}
