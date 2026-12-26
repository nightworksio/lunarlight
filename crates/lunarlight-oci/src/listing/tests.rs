//! A listing followed past the pages that hold no entry.

use lunarlight_testkit::exchange::response;
use lunarlight_version::Tag;

use super::*;
use crate::registry::Limits;
use crate::testing::{driven, listing, session};

const BASE: &str = "https://registry.example/v2/acme/app";

fn tag_names(tags: &Listing<Tag>) -> Vec<String> {
    tags.entries().iter().map(ToString::to_string).collect()
}

/// A page with no tag whose `Link` leads to the page after `last`.
fn empty_before(last: usize) -> Response {
    let link = format!(r#"<?n=2&last={last}>; rel="next""#);
    response(200, &[("Link", &link)], listing(&[]))
}

#[test]
fn a_page_with_no_entry_is_followed_where_its_link_leads() {
    let mut session = session(Limits::default().page(2));
    let (found, asked) = driven(
        session.tags(),
        vec![empty_before(1), response(200, &[], listing(&["a"]))],
    );
    let found = found.unwrap().unwrap();
    assert!(!found.more());
    assert_eq!(tag_names(&found), ["a"]);
    assert_eq!(
        asked,
        [
            format!("{BASE}/tags/list?n=2"),
            format!("{BASE}/tags/list?n=2&last=1"),
        ]
    );
    // One that leads to itself is followed by nothing.
    let (found, asked) = driven(session.tags(), vec![empty_before(1), empty_before(1)]);
    let found = found.unwrap().unwrap();
    assert!(!found.more());
    assert_eq!(tag_names(&found), Vec::<String>::new());
    assert_eq!(asked.len(), 2);
    // Read alone, it says that more follows.
    let (found, asked) = driven(session.tags().first_page(2), vec![empty_before(1)]);
    assert!(found.unwrap().unwrap().more());
    assert_eq!(asked.len(), 1);
    // Its links are held as any page's are.
    let nonsense = response(200, &[("Link", "nonsense")], listing(&[]));
    let (found, _) = driven(session.tags(), vec![nonsense]);
    assert_eq!(found.map(|_| ()), Err(Kind::BadLink));
}

#[test]
fn a_listing_of_pages_with_no_entry_has_an_end() {
    let mut session = session(Limits::default().page(2));
    let mut pages: Vec<Response> = (1..=100).map(empty_before).collect();
    pages.push(response(200, &[], listing(&["a"])));
    let (found, asked) = driven(session.tags(), pages);
    assert_eq!(tag_names(&found.unwrap().unwrap()), ["a"]);
    assert_eq!(asked.len(), 101);
    let (found, asked) = driven(session.tags(), (1..=101).map(empty_before).collect());
    assert_eq!(found.map(|_| ()), Err(Kind::TooMany));
    assert_eq!(asked.len(), 101);
}
