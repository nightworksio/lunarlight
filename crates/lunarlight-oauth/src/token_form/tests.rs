use super::*;

const ISSUER: &str = "https://id.example";

/// What `form` says of the token that claims `claims`: whether it is told
/// to be an access token.
fn told(form: &TokenForm, claims: &str) -> bool {
    let document = crate::answer::object(claims.as_bytes()).unwrap();
    let root = document.root();
    form.tells(&root, &AccessToken::read(&root, form).unwrap())
}

/// That `form` is refused for `issuer`, as no setting that can be.
fn unsuited(form: &TokenForm, issuer: &str) -> bool {
    form.suits(issuer).map_err(|error| error.reason()) == Err(Reason::Setting)
}

#[test]
fn a_form_says_what_its_typ_may_be() {
    let (standard, plain) = (TokenForm::rfc9068(), TokenForm::plain("azp"));
    for typ in [
        "at+jwt",
        "application/at+jwt",
        "AT+JWT",
        "Application/At+Jwt",
    ] {
        assert!(standard.takes(Some(typ)) && plain.takes(Some(typ)), "{typ}");
    }
    for typ in [Some("JWT"), Some("jwt"), Some("application/jwt"), None] {
        assert!(!standard.takes(typ) && plain.takes(typ), "{typ:?}");
    }
    for typ in [
        "",
        "at",
        "text/at+jwt",
        "application/",
        "at+jwt ",
        "logout+jwt",
        "secevent+jwt",
    ] {
        assert!(
            !standard.takes(Some(typ)) && !plain.takes(Some(typ)),
            "{typ}"
        );
    }
}

#[test]
fn a_plain_form_is_refused_until_it_tells_an_id_token_apart() {
    assert_eq!(TokenForm::rfc9068().suits(ISSUER), Ok(()));
    let plain = || TokenForm::plain("azp");
    assert!(unsuited(&plain(), ISSUER));
    for form in [
        plain().told_by_claim("scp"),
        plain().told_by_text("typ", "Bearer"),
        plain().told_by_audience(),
    ] {
        assert_eq!(form.suits(ISSUER), Ok(()), "{form:?}");
    }
    for claim in IN_AN_ID_TOKEN.into_iter().chain([""]) {
        assert!(unsuited(&plain().told_by_claim(claim), ISSUER), "{claim}");
        // Another that is enough alone does not make up for it, as either
        // lets a token pass.
        let both = plain().told_by_audience().told_by_text(claim, "a");
        assert!(unsuited(&both, ISSUER), "{claim}");
    }
}

#[test]
fn every_claim_that_marks_an_id_token_is_one_an_id_token_makes() {
    for claim in OF_AN_ID_TOKEN {
        assert!(IN_AN_ID_TOKEN.contains(&claim), "{claim}");
    }
}

#[test]
fn a_claim_is_named_by_more_than_nothing() {
    for form in [
        TokenForm::plain("").told_by_audience(),
        TokenForm::rfc9068().id_in(""),
        TokenForm::rfc9068().scopes_in(""),
        TokenForm::rfc9068().scopes_listed_in(""),
        TokenForm::rfc9068().roles_in(&["realm_access", ""]),
    ] {
        assert!(unsuited(&form, ISSUER), "{form:?}");
    }
    let without = TokenForm::rfc9068().without_id().roles_in(&[]);
    assert_eq!(without.suits(ISSUER), Ok(()));
}

#[test]
fn a_form_is_of_its_issuer_and_no_template_is_an_issuer() {
    let form = TokenForm::rfc9068().of_issuer(ISSUER);
    assert_eq!(form.suits(ISSUER), Ok(()));
    assert!(unsuited(&form, "https://id.example/"));
    for template in [
        "https://id.example/{tenantid}/v2.0",
        "https://id.example/{",
        "https://id.example/}",
    ] {
        assert!(unsuited(&TokenForm::rfc9068(), template), "{template}");
    }
}

#[test]
fn an_access_token_is_told_by_any_one_thing_the_form_names() {
    let form = TokenForm::plain("azp")
        .told_by_claim("scp")
        .told_by_text("use", "access")
        .told_by_audience();
    for claims in [
        r#"{"scp":[],"azp":"a","aud":"a"}"#,
        r#"{"use":"access","azp":"a","aud":"a"}"#,
        r#"{"azp":"a","aud":["b","c"]}"#,
    ] {
        assert!(told(&form, claims), "{claims}");
    }
    for claims in [
        r#"{"azp":"a","aud":"a"}"#,
        r#"{"azp":"a","aud":["b","a"]}"#,
        r#"{"azp":"","aud":"b"}"#,
        r#"{"aud":"b"}"#,
        r#"{"use":"id","azp":"a","aud":"a"}"#,
        r#"{"use":["access"],"azp":"a","aud":"a"}"#,
        r#"{"scp":null,"azp":"a","aud":"a"}"#,
    ] {
        assert!(!told(&form, claims), "{claims}");
    }
}

#[test]
fn a_token_that_makes_a_claim_of_an_id_token_alone_is_one() {
    let form = TokenForm::plain("azp").told_by_claim("scp");
    assert!(told(&form, r#"{"scp":"a","nonce":null}"#));
    for claim in OF_AN_ID_TOKEN {
        let claims = format!(r#"{{"scp":"a","{claim}":"n"}}"#);
        assert!(!told(&form, &claims), "{claim}");
        // One whose `typ` had to say what it is has said it.
        assert!(told(&TokenForm::rfc9068(), &claims), "{claim}");
    }
}

#[test]
fn an_audience_that_is_apart_is_told_among_several() {
    let form = TokenForm::rfc9068().never_for("a").never_for("b");
    let named = |audiences: &[&str]| -> Vec<String> {
        audiences.iter().map(|&one| one.to_owned()).collect()
    };
    assert!(form.is_apart(&named(&["c", "b"])));
    assert!(!form.is_apart(&named(&["c"])) && !form.is_apart(&[]));
}
