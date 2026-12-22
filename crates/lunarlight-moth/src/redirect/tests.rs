use super::*;
use crate::answer::Outcome;
use crate::testing::response;

/// The origins the tests' application lists.
fn listed() -> Destinations {
    Destinations::listed(["https://id.example", "http://localhost:8080/"]).unwrap()
}

#[test]
fn a_redirect_to_a_path_is_a_303_with_the_path_as_its_location() {
    for path in [
        "/",
        "/notes/7",
        "/notes?next=//evil.example#top",
        "/a%20b",
        "/a/../b",
        "/a//b",
    ] {
        let redirect = Redirect::to(path).unwrap();
        assert_eq!(
            (redirect.status().as_u16(), redirect.location()),
            (303, path)
        );
        let response = response(redirect);
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers().get(LOCATION).unwrap(), path);
        assert_eq!(response.headers().len(), 1);
        assert_eq!(response.body(), b"");
    }
}

#[test]
fn a_redirect_is_named_by_its_status() {
    let to = || Redirect::to("/a").unwrap();
    assert_eq!(to().status(), StatusCode::SEE_OTHER);
    assert_eq!(to().found().status(), StatusCode::FOUND);
    assert_eq!(to().temporary().status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(to().permanent().status(), StatusCode::PERMANENT_REDIRECT);
    for (redirect, status) in [
        (to().found(), 302),
        (to().temporary(), 307),
        (to().permanent(), 308),
    ] {
        assert_eq!(redirect.location(), "/a");
        let response = response(redirect);
        assert_eq!(response.status().as_u16(), status);
        assert_eq!(response.headers().get(LOCATION).unwrap(), "/a");
    }
}

#[test]
fn a_path_a_browser_would_read_as_another_place_is_no_redirect() {
    for (path, refused) in [
        ("", RedirectError::Relative),
        ("notes", RedirectError::Relative),
        ("./notes", RedirectError::Relative),
        ("?next=/", RedirectError::Relative),
        ("https://evil.example/", RedirectError::Relative),
        ("javascript:alert(1)", RedirectError::Relative),
        ("//evil.example", RedirectError::Authority),
        ("//", RedirectError::Authority),
        ("///evil.example", RedirectError::Authority),
        ("/\\evil.example", RedirectError::Character { at: 1 }),
        ("\\\\evil.example", RedirectError::Character { at: 0 }),
        ("/a\\b", RedirectError::Character { at: 2 }),
        ("/\t/evil.example", RedirectError::Character { at: 1 }),
        ("/a\r\nSet-Cookie: x=1", RedirectError::Character { at: 2 }),
        ("/a\0", RedirectError::Character { at: 2 }),
        ("/a\x7f", RedirectError::Character { at: 2 }),
        ("/a b", RedirectError::Character { at: 2 }),
        ("/é", RedirectError::Character { at: 1 }),
        (" /a", RedirectError::Character { at: 0 }),
        // A character is said before what the path starts with.
        ("//a b", RedirectError::Character { at: 3 }),
        ("a b", RedirectError::Character { at: 1 }),
    ] {
        assert_eq!(Redirect::to(path), Err(refused), "{path:?}");
    }
    // The first and the last characters a URL writes as they are.
    assert!(Redirect::to("/!~").is_ok());
}

#[test]
fn a_redirect_away_is_to_an_origin_the_application_listed() {
    let listed = listed();
    for url in [
        "https://id.example",
        "https://id.example/sign-in?next=/notes#top",
        "HTTPS://ID.Example:443/",
        "http://localhost:8080/callback",
    ] {
        let redirect = Redirect::away(url, &listed).unwrap();
        assert_eq!(
            (redirect.status().as_u16(), redirect.location()),
            (303, url)
        );
        assert_eq!(response(redirect).headers().get(LOCATION).unwrap(), url);
    }
    for (url, refused) in [
        ("https://evil.example/", RedirectError::Unlisted),
        ("http://id.example/", RedirectError::Unlisted),
        ("https://id.example:8443/", RedirectError::Unlisted),
        ("https://id.example.evil.example/", RedirectError::Unlisted),
        ("http://localhost/", RedirectError::Unlisted),
        ("https://user@id.example/", RedirectError::Login),
        ("https://id.example@evil.example/", RedirectError::Login),
        ("/notes", RedirectError::Url),
        ("//id.example/", RedirectError::Url),
        ("ftp://id.example/", RedirectError::Url),
        ("javascript:alert(1)", RedirectError::Url),
        ("", RedirectError::Url),
        (
            "https://evil.example\\@id.example/",
            RedirectError::Character { at: 20 },
        ),
        (
            "https://id.example/a b",
            RedirectError::Character { at: 20 },
        ),
        ("https://id.example/\n", RedirectError::Character { at: 19 }),
        // A character is said before a login, and a login before the origin.
        (
            "https://u@evil.example/\t",
            RedirectError::Character { at: 23 },
        ),
        ("https://u@evil.example/", RedirectError::Login),
    ] {
        assert_eq!(Redirect::away(url, &listed), Err(refused), "{url:?}");
    }
    let none = Destinations::default();
    assert_eq!(
        Redirect::away("https://id.example/", &none),
        Err(RedirectError::Unlisted)
    );
}

#[test]
fn the_origins_listed_are_origins_alone() {
    let listed = listed();
    assert!(listed.hold("https://id.example/any/path"));
    assert!(listed.hold("http://LOCALHOST:8080"));
    assert!(!listed.hold("https://localhost:8080/"));
    assert!(!listed.hold("/notes"));
    assert!(!Destinations::default().hold("https://id.example/"));
    assert_eq!(Destinations::listed([]), Ok(Destinations::default()));
    for none in [
        "https://id.example/path",
        "id.example",
        "ftp://id.example",
        "https://u@id.example",
        "",
    ] {
        let refused = Destinations::listed(["https://id.example", none]);
        assert_eq!(refused, Err(RedirectError::Origin), "{none:?}");
    }
}

#[test]
fn each_refusal_of_a_redirect_has_its_kind_and_its_sentence_and_answers_a_400() {
    for (refused, kind, sentence) in [
        (
            RedirectError::Character { at: 4 },
            "character",
            "a redirect's place holds a character a URL does not write as it is, at byte 4",
        ),
        (
            RedirectError::Relative,
            "relative",
            "a redirect's path does not start with a `/`",
        ),
        (
            RedirectError::Authority,
            "authority",
            "a redirect's path starts with `//`, which is read as a host",
        ),
        (
            RedirectError::Login,
            "login",
            "a redirect's URL carries a login",
        ),
        (
            RedirectError::Url,
            "url",
            "a redirect's URL is no http or https URL whose origin every reader finds",
        ),
        (
            RedirectError::Unlisted,
            "unlisted",
            "a redirect's URL is at an origin the application does not list",
        ),
        (
            RedirectError::Origin,
            "origin",
            "an origin listed for redirects is no origin alone",
        ),
    ] {
        assert_eq!(refused.kind(), kind);
        assert_eq!(refused.to_string(), sentence);
        let Outcome::Refused(refusal) = refused.answer().0 else {
            panic!("a redirect not made is a refusal");
        };
        assert_eq!(refusal, Refusal::from(refused));
        assert_eq!(
            (refusal.kind(), refusal.status().as_u16()),
            ("redirect", 400)
        );
        assert_eq!(refusal.to_string(), sentence);
        let Refusal::Feature { refused: feature } = refusal else {
            panic!("a redirect's refusal is a feature's");
        };
        assert_eq!(feature.cause(), Some(kind));
        assert_eq!(feature.refused::<RedirectError>(), Some(&refused));
        assert_eq!(
            feature.explanation(),
            [
                "The place the request asks to be sent on to is not one the application sends to.",
                "The request was not acted on.",
                "Ask for a path of the application's own, or a URL at an origin it lists.",
            ]
        );
    }
}

#[test]
fn a_redirect_shows_its_status_alone() {
    let redirect = Redirect::to("/callback?token=hunter2").unwrap();
    assert_eq!(format!("{redirect:?}"), "Redirect { status: 303, .. }");
}
