use super::*;

/// What `claims` are read as, each where RFC 9068 has it.
fn read(claims: &str) -> Result<AccessToken, Reason> {
    read_as(&TokenForm::rfc9068(), claims)
}

/// What `claims` are read as, each where `form` has it.
fn read_as(form: &TokenForm, claims: &str) -> Result<AccessToken, Reason> {
    let document = crate::answer::object(claims.as_bytes()).unwrap();
    AccessToken::read(&document.root(), form).map_err(|error| error.reason())
}

fn second(at: i64) -> Timestamp {
    Timestamp::from_second(at).unwrap()
}

/// The claims of RFC 9068, section 3, with rights beside them.
const CLAIMS: &str = r#"{"iss":"https://id.example/","sub":"5ba552d67","aud":"https://rs.example/",
    "exp":1639528912,"iat":1618354090,"nbf":1618354091,"jti":"id-1",
    "client_id":"s6BhdRkqt3","scope":"openid  profile reademail ","acr":"2",
    "groups":[{"value":"e9e30dba","display":"Tour Guides"},"staff"],
    "roles":["admin"],"entitlements":[],"auth_time":1618354080}"#;

#[test]
fn a_token_says_all_it_claims() {
    let token = read(CLAIMS).unwrap();
    assert_eq!(token.issuer(), Some("https://id.example/"));
    assert_eq!(token.audiences(), ["https://rs.example/"]);
    assert_eq!(token.subject(), Some("5ba552d67"));
    assert_eq!(token.client_id(), Some("s6BhdRkqt3"));
    assert_eq!(token.id(), Some("id-1"));
    assert_eq!(token.issued(), Some(second(1_618_354_090)));
    assert_eq!(token.expires(), Some(second(1_639_528_912)));
    assert_eq!(token.scopes(), ["openid", "profile", "reademail"]);
    assert_eq!(token.groups(), ["e9e30dba", "staff"]);
    assert_eq!(token.roles(), ["admin"]);
    assert_eq!(token.entitlements(), [] as [String; 0]);
    assert_eq!(token.claim("acr"), Some("2"));
    assert_eq!(token.claim("auth_time"), None);
    assert_eq!(token.claim("amr"), None);
    assert!(token.is_whole(&TokenForm::rfc9068()));
}

#[test]
fn a_token_that_says_nothing_has_nothing_and_is_not_whole() {
    let token = read("{}").unwrap();
    assert_eq!(
        (token.issuer(), token.subject(), token.client_id()),
        (None, None, None)
    );
    assert_eq!(
        (token.id(), token.issued(), token.expires()),
        (None, None, None)
    );
    assert_eq!(token.audiences(), [] as [String; 0]);
    assert_eq!(token.scopes(), [] as [String; 0]);
    assert_eq!(token.roles(), [] as [String; 0]);
    assert!(!token.is_whole(&TokenForm::rfc9068()));
}

#[test]
fn a_token_lacking_any_claim_it_has_to_make_is_not_whole() {
    let whole = r#"{"iss":"i","sub":"s","client_id":"c","jti":"j","iat":1,"exp":2}"#;
    assert!(read(whole).unwrap().is_whole(&TokenForm::rfc9068()));
    for (claim, without) in [
        (r#""iss":"i","#, ""),
        (r#""iss":"i""#, r#""iss":"""#),
        (r#""sub":"s","#, ""),
        (r#""client_id":"c","#, ""),
        (r#""jti":"j","#, ""),
        (r#""iat":1,"#, ""),
        (r#","exp":2"#, ""),
    ] {
        let lacking = whole.replace(claim, without);
        assert!(
            !read(&lacking).unwrap().is_whole(&TokenForm::rfc9068()),
            "{lacking}"
        );
    }
}

#[test]
fn a_claim_is_read_where_the_form_has_it() {
    let form = TokenForm::plain("azp")
        .id_in("uti")
        .scopes_in("scp")
        .roles_in(&["realm_access", "roles"]);
    let claims = r#"{"iss":"i","sub":"s","iat":1,"exp":2,"azp":"a","uti":"u",
        "scp":"b  c","realm_access":{"roles":["d"]},
        "client_id":"no","jti":"no","scope":"no","roles":["no"]}"#;
    let token = read_as(&form, claims).unwrap();
    assert_eq!(token.client_id(), Some("a"));
    assert_eq!(token.id(), Some("u"));
    assert_eq!(token.scopes(), ["b", "c"]);
    assert_eq!(token.roles(), ["d"]);
    assert!(token.is_whole(&form));

    let listed = form.clone().scopes_listed_in("scp");
    let token = read_as(&listed, r#"{"scp":["b c","d"]}"#).unwrap();
    assert_eq!(token.scopes(), ["b c", "d"]);
    assert_eq!(token.roles(), [] as [String; 0]);
    let none = read_as(&listed, "{}").unwrap();
    assert_eq!(none.scopes(), [] as [String; 0]);
    let unread = read_as(&form.clone().roles_in(&[]), claims).unwrap();
    assert_eq!(unread.roles(), [] as [String; 0]);

    // Scopes written the other way, and roles that are no list.
    for (form, claims) in [
        (&listed, r#"{"scp":"b"}"#),
        (&form, r#"{"scp":["b"]}"#),
        (&form, r#"{"realm_access":{"roles":"d"}}"#),
    ] {
        assert_eq!(read_as(form, claims), Err(Reason::Malformed), "{claims}");
    }
    let flat = read_as(&form, r#"{"realm_access":"d"}"#).unwrap();
    assert_eq!(flat.roles(), [] as [String; 0]);
}

#[test]
fn a_token_needs_an_id_only_where_its_form_has_one() {
    let claims = r#"{"iss":"i","sub":"s","iat":1,"exp":2,"azp":"a"}"#;
    let form = TokenForm::plain("azp");
    assert!(!read_as(&form, claims).unwrap().is_whole(&form));
    let without = form.without_id();
    let token = read_as(&without, claims).unwrap();
    assert!(token.is_whole(&without));
    assert_eq!(token.id(), None);
}

#[test]
fn an_audience_is_one_text_or_a_list_of_them() {
    let ours = ["a".to_owned(), "b".to_owned()];
    for (claims, meant) in [
        (r#"{"aud":"a"}"#, true),
        (r#"{"aud":["c","b"]}"#, true),
        (r#"{"aud":["c"]}"#, false),
        (r#"{"aud":"ab"}"#, false),
        (r#"{"aud":[]}"#, false),
        (r#"{"aud":null}"#, false),
        ("{}", false),
    ] {
        assert_eq!(read(claims).unwrap().is_for(&ours), meant, "{claims}");
    }
}

#[test]
fn a_time_is_a_number_of_seconds_and_its_fraction_is_passed_over() {
    for (written, at) in [
        ("0", 0),
        ("12.75", 12),
        ("12.0", 12),
        ("253402207200", 253_402_207_200),
    ] {
        let token = read(&format!(r#"{{"exp":{written}}}"#)).unwrap();
        assert_eq!(token.expires(), Some(second(at)), "{written}");
    }
    for written in [
        "-1",
        "1e3",
        "1.5e3",
        "\"12\"",
        "true",
        "253402207201",
        "99999999999999999999",
    ] {
        let refused = read(&format!(r#"{{"exp":{written}}}"#));
        assert_eq!(refused, Err(Reason::Malformed), "{written}");
    }
}

#[test]
fn a_claim_of_another_type_is_refused() {
    for claims in [
        r#"{"iss":1}"#,
        r#"{"aud":1}"#,
        r#"{"aud":["a",1]}"#,
        r#"{"sub":[]}"#,
        r#"{"client_id":{}}"#,
        r#"{"jti":1}"#,
        r#"{"iat":"1"}"#,
        r#"{"nbf":"1"}"#,
        r#"{"scope":["a"]}"#,
        r#"{"roles":"admin"}"#,
        r#"{"groups":[1]}"#,
        r#"{"groups":[{"display":"a"}]}"#,
        r#"{"entitlements":[{"value":1}]}"#,
    ] {
        assert_eq!(read(claims), Err(Reason::Malformed), "{claims}");
    }
}

#[test]
fn a_token_holds_from_its_beginning_to_its_end_give_or_take_the_leeway() {
    let token = read(r#"{"iat":100,"nbf":110,"exp":200}"#).unwrap();
    let minute = Duration::from_mins(1);
    for (at, leeway, held) in [
        (110, Duration::ZERO, Ok(())),
        (109, Duration::ZERO, Err(AccessTokenError::NotYet)),
        (199, Duration::ZERO, Ok(())),
        (200, Duration::ZERO, Err(AccessTokenError::Expired)),
        (50, minute, Ok(())),
        (49, minute, Err(AccessTokenError::NotYet)),
        (259, minute, Ok(())),
        (260, minute, Err(AccessTokenError::Expired)),
    ] {
        assert_eq!(token.timely(second(at), leeway), held, "{at} {leeway:?}");
    }
    let issued = read(r#"{"iat":100}"#).unwrap();
    assert_eq!(
        issued.timely(second(99), Duration::ZERO),
        Err(AccessTokenError::NotYet)
    );
    assert_eq!(issued.timely(second(100), Duration::ZERO), Ok(()));
    let endless = read("{}").unwrap();
    assert_eq!(endless.timely(second(0), Duration::ZERO), Ok(()));
}

#[test]
fn every_scope_that_is_asked_for_has_to_be_granted() {
    let token = read(r#"{"scope":"notes:read notes:write"}"#).unwrap();
    assert_eq!(token.granted(&[]), Ok(()));
    assert_eq!(token.granted(&["notes:write"]), Ok(()));
    assert_eq!(token.granted(&["notes:write", "notes:read"]), Ok(()));
    for lacking in [&["notes"][..], &["notes:read", "admin"], &[""]] {
        assert_eq!(
            token.granted(lacking),
            Err(AccessTokenError::Scope),
            "{lacking:?}"
        );
    }
}

#[test]
fn a_token_bound_to_a_key_is_told_by_its_confirmation() {
    for (claims, answer) in [
        ("{}", Ok(())),
        (r#"{"cnf":null}"#, Ok(())),
        (r#"{"cnf":{"jkt":"a"}}"#, Err(AccessTokenError::Bound)),
        (r#"{"cnf":{}}"#, Err(AccessTokenError::Bound)),
        (r#"{"cnf":"a"}"#, Err(AccessTokenError::Bound)),
    ] {
        let document = crate::answer::object(claims.as_bytes()).unwrap();
        assert_eq!(unbound(&document.root()), answer, "{claims}");
    }
}

#[test]
fn a_token_is_shown_with_nothing_of_a_person() {
    let shown = format!("{:?}", read(CLAIMS).unwrap());
    assert!(shown.contains("https://id.example/"), "{shown}");
    assert!(shown.contains("s6BhdRkqt3"), "{shown}");
    assert!(shown.contains("reademail"), "{shown}");
    assert!(shown.contains(REDACTED), "{shown}");
    for hidden in ["5ba552d67", "admin", "e9e30dba"] {
        assert!(!shown.contains(hidden), "{shown}");
    }
}
