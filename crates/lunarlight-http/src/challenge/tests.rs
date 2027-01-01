use std::fmt::Write as _;

use super::*;
use crate::testing::exposed;

fn parsed(text: &str) -> Vec<Challenge> {
    Challenge::parse(text).unwrap()
}

fn refused(text: &str) -> ChallengeError {
    Challenge::parse(text).unwrap_err()
}

fn parameter(challenge: &Challenge, name: &str) -> Option<String> {
    exposed(challenge.parameter(name))
}

fn token68(challenge: &Challenge) -> Option<String> {
    exposed(challenge.token68())
}

/// Every challenge as `scheme` and its parameters in order, or `scheme`
/// and its token68.
fn shapes(text: &str) -> Vec<String> {
    parsed(text)
        .iter()
        .map(|challenge| {
            let mut shape = challenge.scheme().to_owned();
            if let Some(token) = token68(challenge) {
                let _ = write!(shape, " {token}");
            }
            for (name, value) in challenge.parameters() {
                let _ = write!(shape, " {name}={}", value.expose().as_str());
            }
            shape
        })
        .collect()
}

/// The examples of RFC 9110, section 11.6.1, and RFC 6750, section 3.
#[test]
fn the_rfc_s_examples_are_read_as_they_read_them() {
    assert_eq!(shapes(r#"Basic realm="simple""#), ["Basic realm=simple"]);
    assert_eq!(
        shapes(r#"Newauth realm="apps", type=1, title="Login to \"apps\"", Basic realm="simple""#),
        [
            r#"Newauth realm=apps type=1 title=Login to "apps""#,
            "Basic realm=simple",
        ]
    );
    let bearer = parsed(
        r#"Bearer realm="example", error="invalid_token", error_description="The access token expired""#,
    );
    assert_eq!(bearer.len(), 1);
    assert!(bearer[0].is("bearer"));
    assert_eq!(parameter(&bearer[0], "realm").as_deref(), Some("example"));
    assert_eq!(
        parameter(&bearer[0], "ERROR").as_deref(),
        Some("invalid_token")
    );
    assert_eq!(
        parameter(&bearer[0], "error_description").as_deref(),
        Some("The access token expired")
    );
    assert_eq!(parameter(&bearer[0], "scope"), None);
    assert_eq!(bearer[0].token68(), None);
}

#[test]
fn a_registry_s_challenge_names_its_token_service_and_scope() {
    let challenge = parsed(
        r#"Bearer realm="https://auth.example/token",service="registry.example",scope="repository:library/caddy:pull""#,
    );
    assert_eq!(
        shapes(
            r#"Bearer realm="https://auth.example/token",service="registry.example",scope="repository:library/caddy:pull""#
        ),
        [
            "Bearer realm=https://auth.example/token service=registry.example scope=repository:library/caddy:pull"
        ]
    );
    assert_eq!(
        parameter(&challenge[0], "service").as_deref(),
        Some("registry.example")
    );
}

#[test]
fn a_scheme_and_a_name_carry_no_case_and_space_around_an_equals_sign_is_read_past() {
    let challenge =
        parsed(r#"  bearer Realm = "https://r.example/t?a=\"b\"" , SERVICE=svc, scope="a,b""#);
    assert_eq!(challenge.len(), 1);
    assert_eq!(challenge[0].scheme(), "bearer");
    assert!(challenge[0].is("Bearer") && !challenge[0].is("Basic"));
    let names: Vec<&str> = challenge[0]
        .parameters()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["realm", "service", "scope"]);
    assert_eq!(
        parameter(&challenge[0], "realm").as_deref(),
        Some(r#"https://r.example/t?a="b""#)
    );
    assert_eq!(parameter(&challenge[0], "scope").as_deref(), Some("a,b"));
}

#[test]
fn a_bare_value_is_read_to_the_space_or_comma_after_it_a_url_among_them() {
    assert_eq!(
        shapes("Bearer realm=https://r.example/t?a=b;c=d, service=svc"),
        ["Bearer realm=https://r.example/t?a=b;c=d service=svc"]
    );
    assert_eq!(shapes("Bearer realm=x\t,"), ["Bearer realm=x"]);
    // A name and `=` alone after a scheme is a token68, and after a
    // parameter a value that is missing.
    assert_eq!(shapes("Bearer realm="), ["Bearer realm="]);
    for unread in [
        "Bearer realm=x, scope=",
        "Bearer realm=x, scope=,",
        r#"Bearer realm=a"b""#,
        r"Bearer realm=a\b",
        "Bearer realm=a b",
        "Bearer realm=é",
    ] {
        assert_eq!(refused(unread), ChallengeError::Malformed, "{unread}");
    }
}

#[test]
fn a_quoted_value_is_read_whole_or_not_at_all() {
    assert_eq!(
        shapes(r#"Basic realm="a \\ b\"c""#),
        [r#"Basic realm=a \ b"c"#]
    );
    assert_eq!(
        shapes("Basic realm=\"tab\there\""),
        ["Basic realm=tab\there"]
    );
    assert_eq!(shapes(r#"Basic realm="""#), ["Basic realm="]);
    for unread in [
        r#"Bearer realm="https://r.example/t"#,
        r#"Bearer realm="a\"#,
        "Bearer realm=\"a\nb\"",
        r#"Bearer realm="a"b"#,
    ] {
        assert_eq!(refused(unread), ChallengeError::Malformed, "{unread:?}");
    }
}

#[test]
fn a_token68_stands_alone_after_its_scheme() {
    let negotiate = parsed(
        "Negotiate YIIFzQYGKwYBBQUCoIIFwTCCBb2gMDAuBgkqhkiC9xIBAgIGCSqGSIb3EgECAgYKKwYBBAGCNwICHgYKKwYBBAGCNwICCqKCBYcEggWD==",
    );
    assert_eq!(negotiate.len(), 1);
    assert!(negotiate[0].is("negotiate"));
    assert!(token68(&negotiate[0]).is_some_and(|token| token.ends_with("WD==")));
    assert_eq!(negotiate[0].parameters().len(), 0);
    assert_eq!(shapes("Basic abc="), ["Basic abc="]);
    assert_eq!(shapes("Basic a-b._~+/c"), ["Basic a-b._~+/c"]);
    assert_eq!(
        shapes("Negotiate abc==, Basic realm=x"),
        ["Negotiate abc==", "Basic realm=x"]
    );
    assert_eq!(shapes("Negotiate abc ,Basic"), ["Negotiate abc", "Basic"]);
    assert_eq!(shapes("Negotiate abc==, def"), ["Negotiate abc==", "def"]);
    // A name with a value is a parameter, not a token68.
    assert_eq!(shapes("Basic abc=def"), ["Basic abc=def"]);
    assert_eq!(shapes("Basic abc= def"), ["Basic abc=def"]);
    for unread in [
        "Basic abc def",
        "Basic =abc",
        "Basic a=b, c= ,",
        "Basic abc==, =def",
    ] {
        assert_eq!(refused(unread), ChallengeError::Malformed, "{unread}");
    }
    // A bare value may hold what a token68 may not, as a URL's query does.
    assert_eq!(shapes("Basic abc==def"), ["Basic abc==def"]);
}

#[test]
fn a_scheme_alone_is_a_challenge_and_a_name_alone_after_a_comma_is_the_next() {
    assert_eq!(shapes("BASIC"), ["BASIC"]);
    assert_eq!(shapes("Basic "), ["Basic"]);
    assert_eq!(shapes("Basic, Bearer"), ["Basic", "Bearer"]);
    assert_eq!(
        shapes("Basic , Bearer realm=x"),
        ["Basic", "Bearer realm=x"]
    );
    assert_eq!(
        shapes("Bearer realm=x, Basic, Digest"),
        ["Bearer realm=x", "Basic", "Digest"]
    );
    assert_eq!(
        shapes(r#"Digest realm="r", nonce="n", Basic realm="s""#),
        ["Digest realm=r nonce=n", "Basic realm=s"]
    );
}

#[test]
fn an_empty_element_of_the_list_is_read_past() {
    assert_eq!(parsed(""), []);
    assert_eq!(parsed(" , ,\t"), []);
    assert_eq!(
        shapes(", Basic realm=x,, ,Bearer , ,realm=y ,"),
        ["Basic realm=x", "Bearer realm=y"]
    );
}

#[test]
fn what_is_not_written_as_the_rfc_says_is_refused() {
    for unread in [
        r#""Basic""#,
        "=x",
        r#"Basic"realm""#,
        "Basic;realm=x",
        "Bearer foo bar",
        r#"Basic realm="x" Bearer"#,
        "Basic realm=x realm2=y",
        "Bearer realm=x, \u{e9}",
        "Bearer realm=x, =y",
        r#"Bearer realm=x, ="y""#,
    ] {
        assert_eq!(refused(unread), ChallengeError::Malformed, "{unread}");
    }
}

#[test]
fn a_parameter_named_twice_in_a_challenge_is_refused_and_across_two_is_not() {
    assert_eq!(
        refused(r#"Bearer realm="https://a.example", REALM="https://b.example""#),
        ChallengeError::Malformed
    );
    assert_eq!(
        shapes("Basic realm=a, Bearer realm=b"),
        ["Basic realm=a", "Bearer realm=b"]
    );
}

#[test]
fn a_value_is_shown_only_where_its_parameter_carries_no_secret() {
    let challenge = parsed(
        r#"Digest realm="api", qop="auth", algorithm=SHA-256, nonce="n0nce", opaque="0paque", stale=false, error=x, error_description=y, error_uri=z, scope=s, service=v, charset=UTF-8"#,
    );
    let shown = format!("{challenge:?}");
    for kept in [
        "api",
        "auth",
        "SHA-256",
        "false",
        "UTF-8",
        "(\"error\", x)",
        "(\"error_description\", y)",
        "(\"error_uri\", z)",
        "(\"scope\", s)",
        "(\"service\", v)",
    ] {
        assert!(shown.contains(kept), "{kept} in {shown}");
    }
    for hidden in ["n0nce", "0paque"] {
        assert!(!shown.contains(hidden), "{hidden} in {shown}");
    }
    assert_eq!(parameter(&challenge[0], "nonce").as_deref(), Some("n0nce"));
    let token = parsed("Negotiate s3cr3tToken==");
    let shown = format!("{token:?}");
    assert!(!shown.contains("s3cr3t"), "{shown}");
}

#[test]
fn a_field_longer_than_is_read_is_refused_whole() {
    let realm = |length: usize| format!("Basic realm={}", "a".repeat(length - 12));
    assert_eq!(parsed(&realm(MOST_BYTES)).len(), 1);
    assert_eq!(refused(&realm(MOST_BYTES + 1)), ChallengeError::TooLong);
}

#[test]
fn more_challenges_or_parameters_than_are_read_are_refused() {
    let schemes = |count: usize| vec!["Basic"; count].join(", ");
    assert_eq!(parsed(&schemes(MOST_CHALLENGES)).len(), MOST_CHALLENGES);
    assert_eq!(
        refused(&schemes(MOST_CHALLENGES + 1)),
        ChallengeError::TooMany
    );
    let parameters = |count: usize| {
        let named: Vec<String> = (0..count).map(|at| format!("p{at}=v")).collect();
        format!("Bearer {}", named.join(", "))
    };
    assert_eq!(
        parsed(&parameters(MOST_PARAMETERS))[0].parameters().len(),
        MOST_PARAMETERS
    );
    assert_eq!(
        refused(&parameters(MOST_PARAMETERS + 1)),
        ChallengeError::TooMany
    );
}

#[test]
fn an_error_says_why_and_never_what_the_field_held() {
    for (error, kind, said) in [
        (
            ChallengeError::TooLong,
            "too_long",
            "its challenges are longer than are read",
        ),
        (
            ChallengeError::TooMany,
            "too_many",
            "it has more challenges, or parameters on a challenge, than are read",
        ),
        (
            ChallengeError::Malformed,
            "malformed",
            "its challenges are not written as RFC 9110 says",
        ),
    ] {
        assert_eq!(error.to_string(), said);
        assert_eq!(error.kind(), kind);
        let error: Box<dyn std::error::Error> = Box::new(error);
        assert!(error.source().is_none());
    }
}
