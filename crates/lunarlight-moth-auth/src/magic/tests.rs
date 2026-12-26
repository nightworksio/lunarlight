use http::HeaderMap;
use lunarlight_moth::App;

use super::*;
use crate::testing::{bearing, body, get, getting};

#[test]
fn a_handler_takes_what_the_browser_followed_and_shows_none_of_it() {
    // What the engine reads of the one request, held against what a
    // handler was given of each.
    let expected = getting("/sign-in/link?token=a.b.c", bearing("Bearer a"));
    let expected = lunarlight_signin::Followed::new(expected.uri(), expected.headers());
    let app = App::new(())
        .get("/sign-in/link", move |followed: Followed| {
            let same = *followed == expected;
            async move { format!("{followed:?} {same}") }
        })
        .unwrap();
    let asked = |path: &str, headers: HeaderMap| body(&get(&app, path, headers));
    assert_eq!(
        asked("/sign-in/link?token=a.b.c", bearing("Bearer a")),
        "Followed(Followed { .. }) true"
    );
    assert_eq!(
        asked("/sign-in/link?token=a.b.d", bearing("Bearer a")),
        "Followed(Followed { .. }) false"
    );
    assert_eq!(
        asked("/sign-in/link?token=a.b.c", HeaderMap::new()),
        "Followed(Followed { .. }) false"
    );
}
