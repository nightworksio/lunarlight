use super::*;
use crate::error::Error;

#[test]
fn each_fault_has_its_code_and_its_status() {
    for (fault, name, status) in [
        (BearerFault::InvalidRequest, "invalid_request", 400),
        (BearerFault::InvalidToken, "invalid_token", 401),
        (BearerFault::InsufficientScope, "insufficient_scope", 403),
    ] {
        assert_eq!((fault.name(), fault.status()), (name, status));
        assert_eq!(BearerChallenge::new().fault(fault).status(), status);
    }
    assert_eq!(BearerChallenge::new().status(), 401);
}

#[test]
fn a_challenge_is_written_with_what_it_has_in_one_order() {
    let api = ProtectedResource::new("https://api.example/").unwrap();
    let whole = BearerChallenge::new()
        .resource(&api)
        .scope("a")
        .scope("b")
        .fault(BearerFault::InsufficientScope)
        .realm(r#"my "notes" \ files"#);
    assert_eq!(
        whole.header().unwrap(),
        concat!(
            r#"Bearer realm="my \"notes\" \\ files", error="insufficient_scope", scope="a b", "#,
            r#"resource_metadata="https://api.example/.well-known/oauth-protected-resource""#
        )
    );
    assert_eq!(BearerChallenge::new().header().unwrap(), "Bearer");
}

#[test]
fn a_challenge_reads_back_as_it_was_written() {
    let api = ProtectedResource::new("https://api.example/a?b=\"c\"").unwrap();
    let written = BearerChallenge::new()
        .realm("a \"b\" \\")
        .scope("x")
        .resource(&api)
        .header()
        .unwrap();
    let read = lunarlight_http::Challenge::parse(&written).unwrap();
    let [challenge] = read.as_slice() else {
        panic!("one challenge is read: {read:?}");
    };
    assert!(challenge.is("Bearer"));
    let said = |name: &str| {
        challenge
            .parameter(name)
            .map(|value| value.expose().to_string())
    };
    assert_eq!(said("realm").as_deref(), Some("a \"b\" \\"));
    assert_eq!(said("scope").as_deref(), Some("x"));
    assert_eq!(said("error"), None);
    assert_eq!(said("resource_metadata"), Some(api.metadata_url()));
}

#[test]
fn a_refused_token_is_challenged_with_its_fault() {
    let of = |refused: &AccessTokenError| BearerChallenge::new().refused(refused).header().unwrap();
    assert_eq!(
        of(&AccessTokenError::Expired),
        r#"Bearer error="invalid_token""#
    );
    assert_eq!(
        of(&AccessTokenError::Scope),
        r#"Bearer error="insufficient_scope""#
    );
    let unchecked = AccessTokenError::from(Error::from(Reason::Unanswered));
    assert_eq!(of(&unchecked), "Bearer");
}

#[test]
fn what_no_field_or_scope_holds_is_refused() {
    for realm in ["a\nb", "a\tb", "café", "\u{7f}"] {
        let refused = BearerChallenge::new().realm(realm).header();
        assert_eq!(refused, Err(Error::new(Reason::Setting)), "{realm:?}");
    }
    for scope in ["", "a b", "a\"b", "a\\b", "é", "a\n"] {
        let refused = BearerChallenge::new().scope("x").scope(scope).header();
        assert_eq!(refused, Err(Error::new(Reason::Setting)), "{scope:?}");
    }
    let edges = BearerChallenge::new().realm(" ~").scope("!#[]~").header();
    assert_eq!(edges.unwrap(), "Bearer realm=\" ~\", scope=\"!#[]~\"");
}
