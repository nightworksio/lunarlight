use super::*;

/// A document of 3.1 of the security `security`, of the schemes `schemes`,
/// and of `GET /notes` of the members `operation` beside its answer.
fn guarded(security: &str, schemes: &str, operation: &str) -> (Contract, Vec<Skipped>) {
    let document = format!(
        r#"{{"openapi": "3.1.0", {security} "paths": {{"/notes": {{"get": {{{operation} {GONE}}}}}}},
        "components": {{"securitySchemes": {schemes}}}}}"#
    );
    Contract::read_any(&document).unwrap()
}

/// A scheme of a bearer token.
const BEARER: &str = r#"{"type": "http", "scheme": "Bearer"}"#;

#[test]
fn a_document_that_requires_a_bearer_token_is_guarded_by_one() {
    let schemes = format!(r#"{{"token": {BEARER}}}"#);
    let (contract, skipped) = guarded(r#""security": [{"token": []}],"#, &schemes, "");
    assert_eq!(contract.carrier(), Some(&Carrier::bearer()));
    assert!(!contract.operations()[0].is_public());
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}

#[test]
fn a_document_that_requires_a_key_in_a_header_is_guarded_by_it() {
    let (contract, skipped) = guarded(
        r#""security": [{"key": []}],"#,
        r#"{"key": {"type": "apiKey", "in": "header", "name": "X-Api-Key", "description": "The key."}}"#,
        "",
    );
    assert_eq!(contract.carrier(), Some(&Carrier::header("x-api-key")));
    assert_eq!(
        places(&skipped),
        [("/components/securitySchemes/key/description", "unheld")]
    );
}

#[test]
fn a_token_of_oauth_or_of_openid_is_sent_as_a_bearer_token() {
    for scheme in [
        r#"{"type": "oauth2", "flows": {}}"#,
        r#"{"type": "openIdConnect", "openIdConnectUrl": "https://id.example"}"#,
    ] {
        let schemes = format!(r#"{{"token": {scheme}}}"#);
        let (contract, skipped) =
            guarded(r#""security": [{"token": ["notes:read"]}],"#, &schemes, "");
        assert_eq!(contract.carrier(), Some(&Carrier::bearer()), "{scheme}");
        assert!(!contract.operations()[0].is_public());
        let kinds: Vec<&str> = skipped.iter().map(Skipped::kind).collect();
        assert_eq!(kinds, ["security", "unheld"], "{scheme}");
        assert_eq!(skipped[0].at(), "/security/0/token");
    }
}

#[test]
fn a_scheme_no_credential_is_sent_as_guards_nothing() {
    for scheme in [
        r#"{"type": "http", "scheme": "basic"}"#,
        r#"{"type": "http"}"#,
        r#"{"type": "apiKey", "in": "query", "name": "key"}"#,
        r#"{"type": "apiKey", "in": "cookie", "name": "sid"}"#,
        r#"{"type": "apiKey", "in": "header"}"#,
        r#"{"type": "apiKey", "in": "header", "name": "Content-Type"}"#,
        r#"{"type": "mutualTLS"}"#,
        r#"{"in": "header", "name": "x-api-key"}"#,
    ] {
        let schemes = format!(r#"{{"token": {scheme}}}"#);
        let (contract, skipped) = guarded(r#""security": [{"token": []}],"#, &schemes, "");
        assert_eq!(contract.carrier(), None, "{scheme}");
        assert!(!contract.operations()[0].is_public());
        assert_eq!(
            places(&skipped),
            [
                ("/security/0", "security"),
                ("/components/securitySchemes/token", "security"),
            ],
            "{scheme}"
        );
    }
}

#[test]
fn the_first_requirement_of_one_scheme_a_credential_is_sent_as_is_the_one_kept() {
    let schemes = format!(
        r#"{{"basic": {{"type": "http", "scheme": "basic"}}, "token": {BEARER}, "key": {{"type": "apiKey", "in": "header", "name": "x-key"}}}}"#
    );
    let (contract, skipped) = guarded(
        r#""security": [{"basic": []}, {"token": [], "key": []}, {}, {"missing": []}, {"key": []}, {"token": []}, {"key": []}],"#,
        &schemes,
        "",
    );
    assert_eq!(contract.carrier(), Some(&Carrier::header("x-key")));
    assert_eq!(
        places(&skipped),
        [
            ("/security/0", "security"),
            ("/security/1", "security"),
            ("/security/2", "security"),
            ("/security/3", "security"),
            ("/security/5", "security"),
            ("/security/6", "security"),
            ("/components/securitySchemes/basic", "security"),
            ("/components/securitySchemes/token", "security"),
        ]
    );
}

#[test]
fn an_operation_says_whether_it_is_sent_with_the_credential() {
    let schemes = format!(r#"{{"token": {BEARER}, "other": {BEARER}}}"#);
    let root = r#""security": [{"token": []}],"#;
    let public = |operation: &str| {
        let (contract, skipped) = guarded(root, &schemes, operation);
        assert_eq!(contract.carrier(), Some(&Carrier::bearer()));
        let listed: Vec<String> = skipped
            .iter()
            .filter(|part| part.at().starts_with("/paths"))
            .map(|part| format!("{} {}", part.kind(), part.at()))
            .collect();
        (contract.operations()[0].is_public(), listed)
    };
    let security = "/paths/~1notes/get/security";
    assert_eq!(public(""), (false, vec![]));
    assert_eq!(public(r#""security": [],"#), (true, vec![]));
    assert_eq!(public(r#""security": [{"token": []}],"#), (false, vec![]));
    assert_eq!(
        public(r#""security": [{"other": []}],"#),
        (true, vec![format!("security {security}/0")])
    );
    assert_eq!(
        public(r#""security": [{"other": []}, {"token": []}, {}],"#),
        (
            false,
            vec![
                format!("security {security}/0"),
                format!("security {security}/2")
            ]
        )
    );
    assert_eq!(
        public(r#""security": [{"token": ["notes:read"]}],"#),
        (false, vec![format!("security {security}/0/token")])
    );
    assert_eq!(
        public(r#""security": [{"token": [], "other": []}],"#),
        (true, vec![format!("security {security}/0")])
    );
}

#[test]
fn a_document_that_requires_nothing_is_guarded_by_what_its_first_operation_requires() {
    let document = format!(
        r#"{{"openapi": "3.1.0", "paths": {{
            "/open": {{"get": {{{GONE}}}}},
            "/basic": {{"get": {{"security": [{{"basic": []}}], {GONE}}}}},
            "/notes": {{"get": {{"security": [{{"key": []}}], {GONE}}}, "post": {{"security": [], {GONE}}}}},
            "/other": {{"get": {{"security": [{{"token": []}}], {GONE}}}}}
        }}, "components": {{"securitySchemes": {{
            "basic": {{"type": "http", "scheme": "basic"}},
            "key": {{"type": "apiKey", "in": "header", "name": "x-key"}},
            "token": {BEARER}
        }}}}}}"#
    );
    let (contract, skipped) = Contract::read_any(&document).unwrap();
    assert_eq!(contract.carrier(), Some(&Carrier::header("x-key")));
    let public: Vec<(&str, bool)> = contract
        .operations()
        .iter()
        .map(|operation| (operation.name(), operation.is_public()))
        .collect();
    assert_eq!(
        public,
        [
            ("get open", true),
            ("get basic", true),
            ("get notes", false),
            ("post notes", true),
            ("get other", true),
        ]
    );
    assert_eq!(
        places(&skipped),
        [
            ("/paths/~1basic/get/security/0", "security"),
            ("/paths/~1other/get/security/0", "security"),
            ("/components/securitySchemes/basic", "security"),
            ("/components/securitySchemes/token", "security"),
        ]
    );
}

#[test]
fn a_document_of_no_credential_lists_what_its_operations_require() {
    let (contract, skipped) = guarded("", "{}", r#""security": [{"token": []}],"#);
    assert_eq!(contract.carrier(), None);
    assert!(contract.operations()[0].is_public());
    assert_eq!(
        places(&skipped),
        [("/paths/~1notes/get/security/0", "security")]
    );
    let (contract, skipped) = guarded("", "{}", "");
    assert!(!contract.operations()[0].is_public());
    assert_eq!(places(&skipped), Vec::<(&str, &str)>::new());
}
