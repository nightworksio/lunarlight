use lunarlight_http::{Headers, Validators};
use lunarlight_testkit::exchange::response;

use super::*;
use crate::Limits;
use crate::feed::{Format, Text};

const ADDRESS: &str = "https://notes.example/feed";

/// An Atom feed of entries with the ids `ids`, naming `next` as its next
/// page where there is one.
fn atom(ids: &[&str], next: Option<&str>) -> String {
    let next = next.map_or(String::new(), |next| {
        format!("<link rel=\"next\" href=\"{next}\"/>")
    });
    let entries: Vec<String> = ids
        .iter()
        .map(|id| format!("<entry><id>{id}</id><link href=\"{id}.html\"/></entry>"))
        .collect();
    let entries = entries.concat();
    format!("<feed xmlns=\"http://www.w3.org/2005/Atom\">{next}{entries}</feed>")
}

fn ok(body: &str) -> Response {
    response(200, &[], body)
}

/// A cursor that has seen `seen`.
fn seen(seen: &[&str]) -> Cursor {
    let seen = seen.iter().map(|id| (*id).to_owned()).collect();
    Cursor::new(Validators::given(Some("\"1\""), None), None, seen)
}

fn url(request: &Request) -> String {
    request.url.expose().to_string()
}

/// What `poll` finds in `answers`, and the URL of each page it asks for.
fn polled(
    mut poll: Poll,
    answers: Vec<Response>,
) -> (Result<Polled<Entry>, PollError>, Vec<String>) {
    let mut asked = vec![url(&poll.start())];
    for answer in answers {
        match poll.answer(answer) {
            Err(error) => return (Err(error), asked),
            Ok(Step::Send(next)) => asked.push(url(&next)),
            Ok(Step::Done(found)) => return (Ok(found.into_polled()), asked),
        }
    }
    panic!("the poll asked for more pages than were given: {asked:?}");
}

fn ids(found: &Polled<Entry>) -> Vec<&str> {
    found.items().iter().filter_map(Entry::id).collect()
}

#[test]
fn a_first_poll_asks_for_the_feed_and_finds_every_entry() {
    let mut poll = Poll::new(ADDRESS, Cursor::default(), 4);
    let first = poll.start();
    assert_eq!(url(&first), ADDRESS);
    let header = |name| {
        first
            .headers
            .get(name)
            .map(|value| value.expose().to_string())
    };
    assert_eq!(header("Accept").as_deref(), Some(ACCEPT));
    assert_eq!(header("If-None-Match"), None);
    assert_eq!(first.most, Some(Limits::default().most_bytes()));
    // An entry known by nothing is found, and weighs nothing.
    let text = "<rss><channel><item><guid>a</guid></item><item><link>/b</link></item>\
         <item><title>Untold</title></item></channel></rss>";
    let answer = response(200, &[("ETag", "\"2\"")], text);
    let Step::Done(found) = poll.answer(answer).unwrap() else {
        panic!("a first poll reads one page");
    };
    // The feed names nothing of itself, and the server no time.
    let head = found.head().unwrap();
    assert_eq!(
        (head.format(), head.title(), head.link()),
        (Format::Rss, None, None)
    );
    assert_eq!(found.date(), None);
    let found = found.polled().clone();
    assert_eq!(found.items().len(), 3);
    assert!(found.changed());
    assert!(!found.cut());
    let cursor = found.cursor();
    assert_eq!(cursor.validators().etag(), Some("\"2\""));
    assert_eq!(cursor.mark(), None);
    // The link is kept as the feed writes it.
    assert_eq!(cursor.seen(), ["a", "/b"]);
    assert_eq!(found.into_items().len(), 3);
}

#[test]
fn a_poll_finds_what_the_poll_before_had_not_read_and_stops_there() {
    let poll = Poll::new(ADDRESS, seen(&["a"]), 4);
    let mut asking = Poll::new(ADDRESS, seen(&["a"]), 4);
    let etag = asking.start();
    let etag = etag
        .headers
        .get("If-None-Match")
        .map(|value| value.expose().to_string());
    assert_eq!(etag.as_deref(), Some("\"1\""));
    let (found, asked) = polled(poll, vec![ok(&atom(&["c", "a"], Some("?page=2")))]);
    let found = found.unwrap();
    assert_eq!(ids(&found), ["c"]);
    assert!(!found.cut());
    assert_eq!(asked, [ADDRESS]);
}

#[test]
fn a_paged_feed_is_read_back_page_by_page_each_read_against_its_own_address() {
    let poll = Poll::new(ADDRESS, seen(&["x"]), 4);
    let first = ok(&atom(&["c", "b"], Some("/feed?page=2")));
    // The entry that moved to the second page while they were read is
    // found once.
    let second = ok(&atom(&["b", "x"], Some("/feed?page=3")));
    let (found, asked) = polled(poll, vec![first, second]);
    let found = found.unwrap();
    assert_eq!(ids(&found), ["c", "b"]);
    assert!(!found.cut());
    assert_eq!(found.cursor().seen(), ["c", "b", "x"]);
    assert_eq!(asked, [ADDRESS, "https://notes.example/feed?page=2"]);
    // Its links are read against the page they are on.
    let poll = Poll::new("https://notes.example/a/feed", seen(&["x"]), 4);
    let first = ok(&atom(&["c"], Some("/b/feed")));
    let second = ok(&atom(&["d", "x"], None));
    let (found, _) = polled(poll, vec![first, second]);
    let links: Vec<_> = found
        .unwrap()
        .items()
        .iter()
        .map(|e| e.link().map(str::to_owned))
        .collect();
    assert_eq!(
        links,
        [
            Some("https://notes.example/a/c.html".to_owned()),
            Some("https://notes.example/b/d.html".to_owned())
        ]
    );
}

#[test]
fn a_next_page_elsewhere_is_not_followed_and_cuts_the_read() {
    for next in [
        "https://other.example/feed?page=2",
        "http://notes.example/feed?page=2",
        "https://user@notes.example/feed?page=2",
    ] {
        let poll = Poll::new(ADDRESS, seen(&["x"]), 4);
        let (found, asked) = polled(poll, vec![ok(&atom(&["c"], Some(next)))]);
        let found = found.unwrap();
        assert!(found.cut(), "{next}");
        assert_eq!(ids(&found), ["c"]);
        assert_eq!(asked.len(), 1);
    }
    // An address that is no URL follows no page.
    let poll = Poll::new("not an address", seen(&["x"]), 4);
    let (found, _) = polled(
        poll,
        vec![ok(&atom(&["c"], Some("https://notes.example/2")))],
    );
    assert!(found.unwrap().cut());
    // A feed that names no next page ends.
    let poll = Poll::new(ADDRESS, seen(&["x"]), 4);
    let (found, _) = polled(poll, vec![ok(&atom(&["c"], None))]);
    assert!(!found.unwrap().cut());
}

#[test]
fn a_poll_stops_at_its_most_pages_and_is_cut() {
    let poll = Poll::new(ADDRESS, seen(&["x"]), 2);
    let pages = vec![
        ok(&atom(&["e"], Some("?page=2"))),
        ok(&atom(&["d"], Some("?page=3"))),
    ];
    let (found, asked) = polled(poll, pages);
    let found = found.unwrap();
    assert!(found.cut());
    assert_eq!(ids(&found), ["e", "d"]);
    assert_eq!(asked.len(), 2);
}

#[test]
fn an_answer_that_nothing_changed_finds_nothing_and_keeps_the_cursor() {
    let before = seen(&["a"]);
    let poll = Poll::new(ADDRESS, before.clone(), 4);
    let (found, _) = polled(poll, vec![response(304, &[], "")]);
    let found = found.unwrap();
    assert_eq!(found.items().len(), 0);
    assert!(!found.changed());
    assert!(!found.cut());
    assert_eq!(found.cursor(), &before);
    // Where the cursor holds nothing to ask with, nobody asked for it.
    let mut first = Poll::new(ADDRESS, Cursor::default(), 4);
    first.start();
    let refused = first.answer(response(304, &[], ""));
    assert!(matches!(refused, Err(PollError::Refused(304))));
    // A later page that says so is refused.
    let poll = Poll::new(ADDRESS, seen(&["x"]), 4);
    let first = ok(&atom(&["c"], Some("?page=2")));
    let (found, _) = polled(poll, vec![first, response(304, &[], "")]);
    assert_eq!(found.unwrap_err(), PollError::Refused(304));
}

#[test]
fn a_page_refused_too_long_or_no_feed_is_refused() {
    let poll = Poll::new(ADDRESS, Cursor::default(), 4);
    let (found, _) = polled(poll, vec![response(410, &[], "gone")]);
    let refused = found.unwrap_err();
    assert_eq!(refused, PollError::Refused(410));
    assert_eq!(refused.kind(), "refused");
    assert_eq!(
        refused.to_string(),
        "a page of the feed was refused with 410"
    );
    let tight = Limits::default().bytes(64).depth(8);
    let poll = Poll::new(ADDRESS, Cursor::default(), 4).options(Options::new().limits(tight));
    let long = Response {
        body: None,
        ..Response::new(200, Headers::new(), "")
    };
    let mut asking = Poll::new(ADDRESS, Cursor::default(), 4).options(Options::new().limits(tight));
    assert_eq!(asking.start().most, Some(64));
    let (found, _) = polled(poll, vec![long]);
    let refused = found.unwrap_err();
    assert_eq!(refused.kind(), "too_large");
    assert!(
        matches!(refused, PollError::Unread(error) if error.reason() == Kind::TooLarge { limit: 64 })
    );
    // A page cut shorter than the request asked, as an egress policy cuts
    // it, names the limit that held.
    let poll = Poll::new(ADDRESS, Cursor::default(), 4).options(Options::new().limits(tight));
    let cut = Response::new(200, Headers::new(), " ".repeat(40)).within(32);
    let (found, _) = polled(poll, vec![cut]);
    assert!(
        matches!(found.unwrap_err(), PollError::Unread(error) if error.reason() == Kind::TooLarge { limit: 32 })
    );
    let poll = Poll::new(ADDRESS, Cursor::default(), 4);
    let (found, _) = polled(poll, vec![ok("<html/>")]);
    let refused = found.unwrap_err();
    assert_eq!(refused.kind(), "not_a_feed");
    assert!(
        refused
            .to_string()
            .starts_with("a page of the feed is unread: "),
        "{refused}"
    );
}

#[test]
fn nothing_answering_is_the_client_s_kind() {
    let http = HttpError::new(
        UnansweredKind::TimedOut,
        &SecretText::plain(ADDRESS),
        "slow",
    );
    let error = PollError::from(http);
    assert_eq!(error, PollError::Unanswered(UnansweredKind::TimedOut));
    assert_eq!(error.kind(), "unanswered");
    assert_eq!(
        error.to_string(),
        "a page of the feed was not answered: TimedOut"
    );
    assert_eq!(
        lunarlight_said::Says::said(&error).json(),
        r#"{"id":"feed.poll.unanswered","arguments":{"reason":"TimedOut"}}"#
    );
}

#[test]
fn the_next_cursor_remembers_twice_the_ids_the_read_listed() {
    let poll = Poll::new(ADDRESS, seen(&["k", "o1", "o2", "o3"]), 4);
    let (found, _) = polled(poll, vec![ok(&atom(&["n", "k"], None))]);
    assert_eq!(found.unwrap().cursor().seen(), ["n", "k", "o1", "o2"]);
}

#[test]
fn a_feed_that_answers_no_entries_keeps_what_the_cursor_had_seen() {
    let poll = Poll::new(ADDRESS, seen(&["c", "b", "a"]), 4);
    let (found, _) = polled(poll, vec![ok(&atom(&[], None))]);
    let found = found.unwrap();
    assert_eq!(found.items().len(), 0);
    assert_eq!(found.cursor().seen(), ["c", "b", "a"]);
    // So the entries it lists again are not found again.
    let poll = Poll::new(ADDRESS, found.cursor().clone(), 4);
    let (found, _) = polled(poll, vec![ok(&atom(&["c", "b"], None))]);
    assert_eq!(found.unwrap().items().len(), 0);
}

#[test]
fn what_the_cursor_had_seen_is_kept_up_to_twice_the_most_entries_a_page_holds() {
    let poll =
        Poll::new(ADDRESS, seen(&["e", "d", "c", "b", "a"]), 4).options(Options::new().entries(2));
    let (found, _) = polled(poll, vec![ok(&atom(&["f"], None))]);
    assert_eq!(found.unwrap().cursor().seen(), ["f", "e", "d", "c"]);
    let poll = Poll::new(ADDRESS, seen(&["c", "b", "a"]), 4).options(Options::new().entries(1));
    let (found, _) = polled(poll, vec![ok(&atom(&["a"], None))]);
    assert_eq!(found.unwrap().cursor().seen(), ["a", "c"]);
}

#[test]
fn starting_again_reads_from_the_address_afresh() {
    let mut poll = Poll::new(ADDRESS, seen(&["x"]), 4);
    poll.start();
    let next = poll.answer(ok(&atom(&["c"], Some("?page=2")))).unwrap();
    assert!(matches!(next, Step::Send(_)));
    assert_eq!(url(&poll.start()), ADDRESS);
    let Step::Done(found) = poll.answer(ok(&atom(&["d", "x"], None))).unwrap() else {
        panic!("the page holds what was read");
    };
    let found = found.into_polled();
    assert_eq!(ids(&found), ["d"]);
    assert_eq!(found.cursor().seen(), ["d", "x"]);
}

/// An answer of `status` dated `date`, of `body`.
fn dated(status: u16, date: &str, body: &str) -> Response {
    response(status, &[("Date", date)], body)
}

#[test]
fn a_poll_hands_back_what_the_first_page_says_of_the_feed_and_when_it_was_answered() {
    let first = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>Notes</title>\
         <link rel=\"alternate\" href=\"/\"/><link rel=\"next\" href=\"?page=2\"/>\
         <entry><id>c</id></entry></feed>";
    let second = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>Notes, page 2</title>\
         <entry><id>x</id></entry></feed>";
    let mut poll = Poll::new(ADDRESS, seen(&["x"]), 4);
    poll.start();
    let page = dated(200, "Sun, 06 Dec 2026 10:00:00 GMT", first);
    assert!(matches!(poll.answer(page), Ok(Step::Send(_))));
    let page = dated(200, "Sun, 06 Dec 2026 10:00:09 GMT", second);
    let Ok(Step::Done(found)) = poll.answer(page) else {
        panic!("the second page holds what was read");
    };
    // The first page's, and not the second's.
    let head = found.head().unwrap();
    assert_eq!(head.format(), Format::Atom);
    assert_eq!(head.title().map(Text::as_str), Some("Notes"));
    assert_eq!(head.link(), Some("https://notes.example/"));
    let date: Timestamp = "2026-12-06T10:00:00Z".parse().unwrap();
    assert_eq!(found.date(), Some(date));
    assert_eq!(ids(found.polled()), ["c"]);
    // Started again, it hands back what the new read's first page says.
    poll.start();
    let page = response(200, &[("Date", "yesterday")], atom(&["x"], None));
    let Ok(Step::Done(found)) = poll.answer(page) else {
        panic!("the page holds what was read");
    };
    assert_eq!(found.head().map(|head| head.title()), Some(None));
    assert_eq!(found.date(), None);
}

#[test]
fn an_answer_that_nothing_changed_is_dated_and_says_nothing_of_the_feed() {
    let mut poll = Poll::new(ADDRESS, seen(&["x"]), 4);
    poll.start();
    let page = dated(304, "Sun, 06 Dec 2026 10:00:00 GMT", "");
    let Ok(Step::Done(found)) = poll.answer(page) else {
        panic!("nothing changed");
    };
    assert_eq!(found.head(), None);
    let date: Timestamp = "2026-12-06T10:00:00Z".parse().unwrap();
    assert_eq!(found.date(), Some(date));
    assert!(!found.polled().changed());
    // A refusal finds nothing, and a poll started again dates its own.
    poll.start();
    let refused = poll.answer(dated(503, "Sun, 06 Dec 2026 10:00:00 GMT", ""));
    assert!(matches!(refused, Err(PollError::Refused(503))));
    poll.start();
    let Ok(Step::Done(found)) = poll.answer(response(304, &[], "")) else {
        panic!("nothing changed");
    };
    assert_eq!(found.date(), None);
}

#[test]
fn neither_a_poll_nor_what_it_found_shows_an_address_or_an_id() {
    let address = "https://notes.example/feed?token=hunter1";
    let mut poll = Poll::new(address, seen(&["https://notes.example/p?token=hunter2"]), 4);
    poll.start();
    let shown = format!("{poll:?}");
    assert_eq!(shown, "Poll { most: 4, pages: 0, found: 0, .. }");
    let Step::Done(found) = poll.answer(ok(&atom(&["hunter3"], None))).unwrap() else {
        panic!("a page without a next one ends the read");
    };
    let shown = format!("{found:?}");
    assert!(!shown.contains("hunter"), "{shown}");
    assert!(shown.contains("seen: 2"), "{shown}");
    // Nor does the feed's link, as it tells its head.
    let private = "<rss><channel><title>Mine</title>\
         <link>https://notes.example/?token=hunter4</link></channel></rss>";
    poll.start();
    let Step::Done(found) = poll.answer(ok(private)).unwrap() else {
        panic!("a page without a next one ends the read");
    };
    let head = found.head().unwrap();
    assert_eq!(head.link(), Some("https://notes.example/?token=hunter4"));
    let shown = format!("{found:?}");
    assert!(!shown.contains("hunter"), "{shown}");
    assert!(
        shown.contains("Head { format: Rss, title: Some(Text"),
        "{shown}"
    );
}

#[test]
fn a_poll_counts_the_entries_of_its_pages_that_are_passed_over() {
    let deep = "<entry><id>deep</id><content><p><b/></p></content></entry></feed>";
    let page = |ids: &[&str], next: Option<&str>| atom(ids, next).replace("</feed>", deep);
    let options = Options::new().limits(Limits::default().depth(4));
    // Only a poll that has read something before reads past the first page.
    let mut poll = Poll::new(ADDRESS, seen(&["x"]), 5).options(options);
    for _ in 0..2 {
        drop(poll.start());
        let next = poll.answer(ok(&page(&["a"], Some("https://notes.example/2"))));
        assert!(matches!(next, Ok(Step::Send(_))));
        let Ok(Step::Done(found)) = poll.answer(ok(&page(&["b"], None))) else {
            panic!("the last page ends the poll");
        };
        assert_eq!(found.unreadable(), 2);
        assert_eq!(ids(found.polled()), ["a", "b"]);
    }
}
