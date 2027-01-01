use super::*;

fn read(value: &str) -> Authorization {
    Authorization::parse(value).unwrap()
}

#[test]
fn a_bearer_token_is_read_whatever_the_case_of_its_scheme() {
    for value in [
        "Bearer abc.def-ghi_~+/==",
        "bearer abc.def-ghi_~+/==",
        "  BEARER\tabc.def-ghi_~+/==  ",
    ] {
        let credentials = read(value);
        assert!(credentials.is("Bearer"), "{value}");
        assert_eq!(
            credentials.bearer().map(|token| token.expose().as_str()),
            Some("abc.def-ghi_~+/=="),
            "{value}"
        );
        assert_eq!(credentials.basic(), None);
    }
    assert_eq!(read("Token abc").bearer(), None);
    assert_eq!(read("Bearer").bearer(), None);
    assert_eq!(read("Bearer").scheme(), "Bearer");
    assert_eq!(
        read("Digest a")
            .token68()
            .map(|token| token.expose().as_str()),
        Some("a")
    );
}

#[test]
fn basic_credentials_are_a_user_and_a_password() {
    let (user, password) = read("basic dXNlcjpwYTpzcw==").basic().unwrap();
    assert_eq!(
        (user.expose().as_str(), password.expose().as_str()),
        ("user", "pa:ss")
    );
    let (user, password) = read("Basic a2V5Og==").basic().unwrap();
    assert_eq!(
        (user.expose().as_str(), password.expose().as_str()),
        ("key", "")
    );
    for refused in [
        "Basic dXNlcg==",
        "Basic dXNlcjpwYXM",
        "Basic //8=",
        "Bearer dXNlcjpwYXNz",
        "Basic a=b",
    ] {
        assert_eq!(read(refused).basic(), None, "{refused}");
    }
}

#[test]
fn parameters_are_read_each_once_in_any_case_with_their_quotes_undone() {
    let credentials =
        read(r#"MediaBrowser Client="Android TV", Device="Shield", Token="abc\"def",,version=1"#);
    assert!(credentials.is("mediabrowser"));
    assert_eq!(credentials.token68(), None);
    let shown: Vec<(&str, &str)> = credentials
        .parameters()
        .map(|(name, value)| (name.as_str(), value.expose().as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("client", "Android TV"),
            ("device", "Shield"),
            ("token", "abc\"def"),
            ("version", "1")
        ]
    );
    assert_eq!(
        credentials
            .parameter("TOKEN")
            .map(|value| value.expose().as_str()),
        Some("abc\"def")
    );
    assert_eq!(credentials.parameter("user"), None);
}

#[test]
fn a_value_not_wholly_in_the_grammar_is_no_credential() {
    for refused in [
        "",
        "   ",
        "Bearer abc def",
        "Bearer,abc",
        "Bé abc",
        "Digest a=1, a=2",
        "Digest a=1 b=2",
        "Digest a=1, b=",
        "Digest a=\"1",
        "Digest =1",
    ] {
        assert_eq!(Authorization::parse(refused), None, "{refused:?}");
    }
    let most = (0..MOST_PARAMETERS)
        .map(|at| format!("p{at}=v"))
        .collect::<Vec<_>>()
        .join(", ");
    assert!(Authorization::parse(&format!("Digest {most}")).is_some());
    assert_eq!(
        Authorization::parse(&format!("Digest {most}, one=more")),
        None
    );
    let long = format!("Bearer {}", "a".repeat(MOST_BYTES - 7));
    assert!(Authorization::parse(&long).is_some());
    assert_eq!(Authorization::parse(&format!("{long}a")), None);
}

#[test]
fn a_service_reads_the_one_authorization_it_was_sent() {
    let headers = |pairs: &[(&str, &str)]| Headers::received(pairs.iter().copied());
    let read = Authorization::read(&headers(&[("authorization", "Bearer abc")])).unwrap();
    assert_eq!(
        read.bearer().map(|token| token.expose().as_str()),
        Some("abc")
    );
    assert_eq!(Authorization::read(&headers(&[])), None);
    assert_eq!(
        Authorization::read(&headers(&[
            ("Authorization", "Bearer abc"),
            ("AUTHORIZATION", "Bearer abc")
        ])),
        None
    );
}

#[test]
fn nothing_a_credential_carries_is_shown() {
    let credentials = read("Bearer s3cr3t");
    let shown = format!("{credentials:?}");
    assert!(!shown.contains("s3cr3t"), "{shown}");
    assert!(shown.contains("Bearer"));
    let credentials = read(r#"Digest username="ana", response="s3cr3t""#);
    assert!(!format!("{credentials:?}").contains("s3cr3t"));
}

#[test]
fn basic_credentials_are_written_as_rfc_7617_writes_them_or_not_at_all() {
    let pass = |text: &str| Secret::new(text.to_owned());
    let written = |user: &str, password: &Secret<String>| {
        Authorization::basic_header(user, password).map(|value| value.expose().to_string())
    };
    assert_eq!(
        written("Aladdin", &pass("open sesame")).as_deref(),
        Some("Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==")
    );
    assert_eq!(
        written("test", &pass("123\u{a3}")).as_deref(),
        Some("Basic dGVzdDoxMjPCow==")
    );
    assert_eq!(
        written("user", &pass("pa:ss")).as_deref(),
        Some("Basic dXNlcjpwYTpzcw==")
    );
    assert_eq!(written("", &pass("")).as_deref(), Some("Basic Og=="));
    assert_eq!(
        written("\u{85}", &pass("x")).as_deref(),
        Some("Basic woU6eA==")
    );
    for (user, password) in [("a:b", "c"), ("a\nb", "c"), ("a", "b\rc"), ("a", "\u{7f}")] {
        assert_eq!(
            written(user, &pass(password)),
            None,
            "{user:?} {password:?}"
        );
    }
    let named = Secret::named("REGISTRY_TOKEN", "hunter2");
    let value = Authorization::basic_header("token", &named).unwrap();
    assert_eq!(value.redacted(), "Basic [REDACTED:REGISTRY_TOKEN]");
    assert!(!format!("{value:?} {value}").contains("hunter2"));
    assert!(!format!("{value:?} {value}").contains("aHVudGVyMg"));
    let read = Authorization::parse(&value.expose())
        .unwrap()
        .basic()
        .unwrap();
    assert_eq!(
        (read.0.expose().as_str(), read.1.expose().as_str()),
        ("token", "hunter2")
    );
}

#[test]
fn basic_credentials_made_from_a_bound_password_are_bound_as_it_is() {
    let password: Secret<String> = Secret::named("REGISTRY_TOKEN", "hunter2");
    let password = password.only_to(["registry.example"]).unwrap();
    let value = Authorization::basic_header("token", &password).unwrap();
    let held: Vec<_> = value.secrets().collect();
    assert_eq!(held.len(), 1);
    for secret in held {
        assert_eq!(secret.name(), Some("REGISTRY_TOKEN"));
        assert_eq!(secret.bound(), password.bound());
        assert!(secret.misdirected(Some("evil.example"), true).is_some());
        assert_eq!(secret.misdirected(Some("registry.example"), true), None);
    }
    // One from a password bound to nothing is bound to nothing.
    let free = Authorization::basic_header("token", &Secret::new("hunter2".to_owned())).unwrap();
    assert!(free.secrets().all(|secret| secret.bound().is_none()));
}

#[test]
fn a_scope_is_printable_ascii_with_no_space_quote_or_backslash() {
    for scope in ["a", "repo:status", "https://api.example/mail.read", "!#[]~"] {
        assert!(is_scope(scope), "{scope}");
    }
    for refused in ["", " ", "a b", "a\"", "a\\", "a\n", "\u{7f}", "caf\u{e9}"] {
        assert!(!is_scope(refused), "{refused:?}");
    }
}
