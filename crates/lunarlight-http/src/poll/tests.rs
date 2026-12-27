use lunarlight_secret::SecretText;

use super::*;
use crate::headers::Headers;
use crate::method::Method;
use crate::testing::exposed;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// An answer of `status`, with the `ETag` `etag` where there is one, whose
/// body the tests never read: the items it lists are handed beside it.
fn answer(status: u16, etag: Option<&str>) -> Response {
    let headers = etag.map(|etag| ("ETag", etag));
    Response::new(status, Headers::received(headers), "")
}

/// A success with both validators.
fn validated(etag: &str, last_modified: &str) -> Response {
    let headers = [("ETag", etag), ("Last-Modified", last_modified)];
    Response::new(200, Headers::received(headers), "")
}

/// A page answered with success, listing items dated by `times`, each its
/// own id.
fn listing(times: &[&str]) -> Vec<Stamped> {
    times
        .iter()
        .map(|time| Stamped::written(*time, time))
        .collect()
}

fn ok() -> Response {
    answer(200, None)
}

/// A cursor whose poll read up to `mark`, the item at it named by it, as
/// [`listing`] names one.
fn marked(mark: &str) -> Cursor {
    Cursor::new(Validators::none(), Some(at(mark)), vec![mark.to_owned()])
}

/// The cursor a poll leaves where its pages answered `pages`, each the
/// items listed and the page after it, read back from `cursor` up to
/// `most` pages: what it found, and how many pages it read.
fn read_through(cursor: Cursor, most: usize, pages: &[(Vec<Stamped>, After<usize>)]) -> ReadBack {
    let mut read = ReadBack::new(cursor, most);
    let mut at = 0;
    while let Some((items, after)) = pages.get(at) {
        if !read.page(&ok(), items) {
            break;
        }
        match read.onward(after.clone()) {
            Some(next) => at = next,
            None => break,
        }
    }
    read
}

fn request() -> Request {
    Request::new(Method::Get, SecretText::plain("https://api.example/items"))
}

#[test]
fn an_answer_s_validators_are_its_etag_and_its_last_modified() {
    let read = Validators::of(&validated("\"1\"", "Tue, 30 Jun 2026 10:52:46 GMT"));
    assert_eq!(
        read,
        Validators::given(Some("\"1\""), Some("Tue, 30 Jun 2026 10:52:46 GMT"))
    );
    assert_eq!(read.etag(), Some("\"1\""));
    assert_eq!(read.last_modified(), Some("Tue, 30 Jun 2026 10:52:46 GMT"));
    let asked = read.asked(request());
    let header = |name| exposed(asked.headers.get(name));
    assert_eq!(header("If-None-Match").as_deref(), Some("\"1\""));
    assert_eq!(
        header("If-Modified-Since").as_deref(),
        Some("Tue, 30 Jun 2026 10:52:46 GMT")
    );
    assert_eq!(Validators::of(&ok()), Validators::none());
    assert_eq!(Validators::none(), Validators::default());
    assert_eq!(
        Validators::none().asked(request()).headers.iter().count(),
        0
    );
}

#[test]
fn a_validator_a_request_cannot_carry_back_is_not_kept() {
    let unsent = validated("\"caf\u{e9}\"", "Tue \u{1}");
    let read = Validators::of(&unsent);
    assert_eq!(read, Validators::none());
    assert_eq!(read.asked(request()).unsendable(), None);
    // Given again from what a caller stored, each is held to the same rule,
    // and the one a header can carry is kept beside it.
    let modified = "Tue, 30 Jun 2026 10:52:46 GMT";
    let stored = Validators::given(Some("\"caf\u{e9}\""), Some(modified));
    assert_eq!(stored, Validators::given(None, Some(modified)));
    assert_eq!(stored.etag(), None);
    let stored = Validators::given(Some("\"1\""), Some("Tue \u{1}"));
    assert_eq!(stored, Validators::given(Some("\"1\""), None));
    assert_eq!(stored.last_modified(), None);
    let asked = stored.asked(request());
    assert_eq!(asked.unsendable(), None);
    assert_eq!(asked.headers.to_string(), "If-None-Match: \"1\"");
}

#[test]
fn an_item_is_dated_where_its_time_reads_and_weighed_by_its_id_where_it_does_not() {
    let dated = Stamped::written("7", "2026-01-03T00:00:00Z");
    assert_eq!(dated.id(), "7");
    assert_eq!(dated.at(), Some(at("2026-01-03T00:00:00Z")));
    assert_eq!(Stamped::written("7", "not a time").at(), None);
    assert_eq!(Stamped::new("7", None), Stamped::written("7", ""));
}

#[test]
fn a_cursor_knows_an_item_before_its_mark_one_at_it_by_its_id_and_else_by_its_id() {
    let cursor = Cursor::new(
        Validators::none(),
        Some(at("2026-01-02T00:00:00Z")),
        vec!["seen".to_owned()],
    );
    // An item made in the second of the last one read is told from it by
    // its id.
    assert!(!cursor.knows(&Stamped::written("new", "2026-01-02T00:00:00Z")));
    assert!(cursor.knows(&Stamped::written("seen", "2026-01-02T00:00:00Z")));
    assert!(cursor.knows(&Stamped::written("new", "2026-01-01T00:00:00Z")));
    // A changed item keeps its id: its time says it is new.
    assert!(!cursor.knows(&Stamped::written("seen", "2026-01-03T00:00:00Z")));
    assert!(cursor.knows(&Stamped::new("seen", None)));
    assert!(!cursor.knows(&Stamped::new("new", None)));
    let unmarked = Cursor::new(Validators::none(), None, vec!["seen".to_owned()]);
    assert!(unmarked.knows(&Stamped::written("seen", "2026-01-03T00:00:00Z")));
    assert!(!unmarked.knows(&Stamped::written("new", "2020-01-01T00:00:00Z")));
}

#[test]
fn a_cursor_reads_back_where_it_has_a_mark_or_has_seen_an_id() {
    assert!(!Cursor::default().reads_back());
    assert!(marked("2026-01-01T00:00:00Z").reads_back());
    assert!(Cursor::new(Validators::none(), None, vec!["a".to_owned()]).reads_back());
    let cursor = Cursor::new(
        Validators::given(Some("\"e\""), Some("then")),
        Some(at("2026-01-01T00:00:00Z")),
        vec!["a".to_owned()],
    );
    assert_eq!(cursor.validators().etag(), Some("\"e\""));
    assert_eq!(cursor.mark(), Some(at("2026-01-01T00:00:00Z")));
    assert_eq!(cursor.seen(), ["a"]);
    let asked = ReadBack::new(cursor, 4).asked(request());
    let header = exposed(asked.headers.get("If-Modified-Since"));
    assert_eq!(header.as_deref(), Some("then"));
}

#[test]
fn a_first_poll_reads_the_first_page_alone_and_dates_it() {
    let pages = [(listing(&["2026-01-03T00:00:00Z"]), After::Page(1))];
    let read = read_through(Cursor::default(), 4, &pages);
    assert_eq!(read.pages(), 1);
    assert_eq!(read.newest(), Some(at("2026-01-03T00:00:00Z")));
    assert!(!read.cut());
    assert!(read.changed());
    let cursor = read.cursor(500);
    assert_eq!(cursor.mark(), Some(at("2026-01-03T00:00:00Z")));
    assert_eq!(cursor.seen(), ["2026-01-03T00:00:00Z"]);
}

#[test]
fn a_poll_reads_back_until_a_page_holds_what_the_poll_before_had_read() {
    let pages = [
        (
            listing(&["2026-01-06T00:00:00Z", "2026-01-05T00:00:00Z"]),
            After::Page(1),
        ),
        (
            listing(&["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"]),
            After::Page(2),
        ),
        (
            listing(&["2026-01-02T00:00:00Z", "2026-01-01T00:00:00Z"]),
            After::Page(3),
        ),
        (listing(&["2025-12-31T00:00:00Z"]), After::End),
    ];
    let read = read_through(marked("2026-01-01T00:00:00Z"), 4, &pages);
    assert_eq!(read.pages(), 3);
    assert_eq!(read.newest(), Some(at("2026-01-06T00:00:00Z")));
    assert!(!read.cut());
}

#[test]
fn a_poll_reading_back_stops_at_its_most_pages_and_is_cut() {
    let pages = [
        (listing(&["2026-01-05T00:00:00Z"]), After::Page(1)),
        (listing(&["2026-01-04T00:00:00Z"]), After::Page(2)),
        (listing(&["2026-01-03T00:00:00Z"]), After::Page(3)),
    ];
    let read = read_through(marked("2026-01-01T00:00:00Z"), 2, &pages);
    assert_eq!(read.pages(), 2);
    assert!(read.cut());
    // It reads one page where it is asked for none.
    let read = read_through(marked("2026-01-01T00:00:00Z"), 0, &pages);
    assert_eq!(read.pages(), 1);
    assert!(read.cut());
}

#[test]
fn a_next_page_the_caller_does_not_follow_cuts_the_read_and_a_listing_that_ends_does_not() {
    let first = listing(&["2026-01-05T00:00:00Z"]);
    let unfollowed = [(first.clone(), After::Unfollowed)];
    let read = read_through(marked("2026-01-01T00:00:00Z"), 4, &unfollowed);
    assert_eq!(read.pages(), 1);
    assert!(read.cut());
    let ended = [(first, After::End)];
    let read = read_through(marked("2026-01-01T00:00:00Z"), 4, &ended);
    assert_eq!(read.pages(), 1);
    assert!(!read.cut());
}

#[test]
fn a_page_that_holds_what_was_read_names_no_next_page_however_it_is_asked() {
    let mut read = ReadBack::new(marked("2026-01-02T00:00:00Z"), 4);
    assert!(!read.page(&ok(), &listing(&["2026-01-01T00:00:00Z"])));
    assert_eq!(read.onward(After::Page(1)), None);
    assert!(!read.cut());
    // A page asked for is asked once.
    let mut read = ReadBack::new(marked("2026-01-01T00:00:00Z"), 4);
    assert!(read.page(&ok(), &listing(&["2026-01-02T00:00:00Z"])));
    assert_eq!(read.onward(After::Page(1)), Some(1));
    assert_eq!(read.onward(After::Page(2)), None);
}

#[test]
fn a_later_page_that_is_no_success_cuts_the_read_and_keeps_the_cursor() {
    let before = marked("2026-01-01T00:00:00Z");
    let mut read = ReadBack::new(before.clone(), 4);
    assert!(read.page(
        &answer(200, Some("\"2\"")),
        &listing(&["2026-01-05T00:00:00Z"])
    ));
    // Its items are passed over, and nothing is asked after it.
    assert!(!read.page(&answer(502, None), &listing(&["2026-01-09T00:00:00Z"])));
    assert_eq!(read.onward(After::Page(2)), None);
    assert_eq!(read.pages(), 2);
    assert!(read.cut());
    assert!(read.changed());
    assert_eq!(read.newest(), Some(at("2026-01-05T00:00:00Z")));
    // The first page's validators would answer the next poll that nothing
    // changed, and its time would pass for what the failed page held.
    assert_eq!(read.cursor(500), before);
    // A later page that answers that nothing changed is a refusal like any
    // other, whatever the read holds: only the first is asked so.
    let before = Cursor::new(
        Validators::given(Some("\"1\""), None),
        before.mark(),
        vec!["a".to_owned()],
    );
    let mut read = ReadBack::new(before.clone(), 4);
    let unchanged = answer(status::NOT_MODIFIED, None);
    assert!(read.unchanged(&unchanged));
    assert!(read.page(&ok(), &listing(&["2026-01-05T00:00:00Z"])));
    assert!(!read.unchanged(&unchanged));
    assert!(!read.page(&unchanged, &[]));
    assert!(read.changed());
    assert!(read.cut());
    assert_eq!(read.cursor(500), before);
}

#[test]
fn a_new_item_at_the_mark_s_time_is_read_and_the_ids_at_the_newest_time_are_kept_first() {
    let before = Cursor::new(
        Validators::none(),
        Some(at("2026-01-03T00:00:00Z")),
        vec!["a".to_owned()],
    );
    let mut read = ReadBack::new(before, 4);
    // Made in the second of `a`, after it was read.
    assert!(read.page(&ok(), &[Stamped::written("b", "2026-01-03T00:00:00Z")]));
    assert_eq!(read.onward(After::Page(())), Some(()));
    let items = [
        Stamped::written("z", "2026-01-02T00:00:00Z"),
        Stamped::written("a", "2026-01-03T00:00:00Z"),
        Stamped::new("u", None),
    ];
    assert!(!read.page(&ok(), &items));
    assert!(!read.cut());
    let cursor = read.cursor(500);
    assert_eq!(cursor.mark(), Some(at("2026-01-03T00:00:00Z")));
    assert_eq!(cursor.seen(), ["b", "a", "z", "u"]);
    // Those at the newest time are kept whatever is remembered.
    assert_eq!(read.cursor(1).seen(), ["b", "a"]);
    assert_eq!(read.cursor(3).seen(), ["b", "a", "z"]);
    // A newer item starts them over, and an older one after it is not
    // among them.
    let mut read = ReadBack::new(Cursor::default(), 4);
    let items = [
        Stamped::written("x", "2026-01-03T00:00:00Z"),
        Stamped::written("y", "2026-01-04T00:00:00Z"),
        Stamped::written("w", "2026-01-02T00:00:00Z"),
        Stamped::written("x", "2026-01-04T00:00:00Z"),
    ];
    assert!(!read.page(&ok(), &items));
    assert_eq!(read.cursor(0).seen(), ["y", "x"]);
}

#[test]
fn a_first_page_that_answers_that_nothing_changed_keeps_the_cursor() {
    let before = Cursor::new(
        Validators::given(Some("\"e\""), None),
        Some(at("2026-01-01T00:00:00Z")),
        vec!["a".to_owned()],
    );
    let mut read = ReadBack::new(before.clone(), 4);
    let unchanged = answer(status::NOT_MODIFIED, Some("\"f\""));
    assert!(!read.page(&unchanged, &[]));
    assert!(!read.changed());
    assert_eq!(read.pages(), 1);
    assert_eq!(read.newest(), None);
    assert!(!read.cut());
    assert_eq!(read.cursor(500), before);
}

#[test]
fn a_first_page_that_is_no_listing_keeps_the_cursor() {
    let before = marked("2026-01-01T00:00:00Z");
    let mut read = ReadBack::new(before.clone(), 4);
    assert!(!read.page(&answer(500, Some("\"f\"")), &[]));
    assert!(read.changed());
    // A page after it is no first page, and lists nothing the cursor keeps.
    assert!(read.page(&ok(), &listing(&["2026-01-05T00:00:00Z"])));
    assert_eq!(read.cursor(500), before);
}

#[test]
fn an_advanced_cursor_keeps_the_ids_newest_first_once_each_with_the_new_validators() {
    let before = Cursor::new(
        Validators::given(Some("old"), None),
        Some(at("2026-01-01T00:00:00Z")),
        vec!["b".to_owned(), "a".to_owned()],
    );
    let mut read = ReadBack::new(before, 4);
    let first = validated("new", "then");
    let items = [
        Stamped::written("d", "2026-01-04T00:00:00Z"),
        Stamped::written("c", "2026-01-03T00:00:00Z"),
    ];
    assert!(read.page(&first, &items));
    assert_eq!(read.onward(After::Page(())), Some(()));
    // The next page's own validators are not kept, and an item that moved
    // to it while the pages were read is kept once.
    let second = answer(200, Some("later"));
    let items = [
        Stamped::written("c", "2026-01-03T00:00:00Z"),
        Stamped::written("b", "2026-01-01T00:00:00Z"),
    ];
    assert!(!read.page(&second, &items));
    let cursor = read.cursor(500);
    assert_eq!(
        cursor.validators(),
        &Validators::given(Some("new"), Some("then"))
    );
    assert_eq!(cursor.mark(), Some(at("2026-01-04T00:00:00Z")));
    assert_eq!(cursor.seen(), ["d", "c", "b", "a"]);
}

#[test]
fn a_cursor_remembers_a_bounded_number_of_ids() {
    let items: Vec<Stamped> = (0..30)
        .map(|index| Stamped::new(index.to_string(), None))
        .collect();
    let mut read = ReadBack::new(Cursor::default(), 4);
    assert!(!read.page(&ok(), &items));
    let cursor = read.cursor(20);
    assert_eq!(cursor.seen().len(), 20);
    assert_eq!(cursor.seen().first().map(String::as_str), Some("0"));
    assert_eq!(cursor.seen().last().map(String::as_str), Some("19"));
}

#[test]
fn a_listing_whose_items_say_no_time_keeps_its_mark_and_reads_back_by_its_ids() {
    let before = Cursor::new(
        Validators::none(),
        Some(at("2026-01-01T00:00:00Z")),
        vec!["v1".to_owned()],
    );
    let mut read = ReadBack::new(before, 4);
    assert!(read.page(&ok(), &[Stamped::new("v3", None)]));
    assert_eq!(read.onward(After::Page(())), Some(()));
    assert!(!read.page(&ok(), &[Stamped::new("v2", None), Stamped::new("v1", None)]));
    let cursor = read.cursor(500);
    assert_eq!(cursor.mark(), Some(at("2026-01-01T00:00:00Z")));
    assert_eq!(cursor.seen(), ["v3", "v2", "v1"]);
}

#[test]
fn a_mark_follows_the_newest_item_read_even_where_it_is_older_than_the_last() {
    // The newest item the poll before read was taken away.
    let mut read = ReadBack::new(marked("2026-01-05T00:00:00Z"), 4);
    assert!(!read.page(&ok(), &listing(&["2026-01-03T00:00:00Z"])));
    assert_eq!(read.cursor(500).mark(), Some(at("2026-01-03T00:00:00Z")));
}

#[test]
fn a_cursor_a_stamped_item_and_a_read_show_no_id() {
    let link = "https://notes.example/post?token=hush";
    let before = Cursor::new(
        Validators::given(Some("\"v1\""), None),
        Some(at("2026-01-01T00:00:00Z")),
        vec![link.to_owned(), "b".to_owned()],
    );
    let shown = format!("{before:?}");
    assert_eq!(
        shown,
        "Cursor { validators: Validators { etag: Some(\"\\\"v1\\\"\"), last_modified: None }, \
         mark: Some(2026-01-01T00:00:00Z), seen: 2 }"
    );
    let mut read = ReadBack::new(before, 4);
    let stamped = Stamped::written(link, "2026-01-02T00:00:00Z");
    assert_eq!(
        format!("{stamped:?}"),
        "Stamped { at: Some(2026-01-02T00:00:00Z), .. }"
    );
    read.page(&ok(), &[stamped]);
    let shown = format!("{read:?}");
    assert!(!shown.contains("hush"), "{shown}");
    assert!(shown.contains("seen: 2"), "{shown}");
    assert!(shown.contains("at_newest: 1"), "{shown}");
    assert!(shown.contains("listed: 1"), "{shown}");
    assert!(shown.contains("pages: 1"), "{shown}");
}

#[test]
fn an_item_is_fresh_where_the_poll_before_had_not_read_it_and_once() {
    let mut read = ReadBack::new(marked("2026-01-02T00:00:00Z"), 4);
    let new = Stamped::written("n", "2026-01-03T00:00:00Z");
    let old = Stamped::written("o", "2026-01-01T00:00:00Z");
    read.page(&ok(), &[new.clone(), old.clone()]);
    assert!(read.fresh(&new));
    assert!(!read.fresh(&new));
    assert!(!read.fresh(&old));
    assert!(read.listed("n"));
    assert!(read.listed("o"));
    assert!(!read.listed("x"));
}

#[test]
fn a_whole_read_of_dated_items_reads_past_a_page_that_holds_what_was_read() {
    let pages = [
        (listing(&["2026-01-02T00:00:00Z"]), After::Page(1)),
        (listing(&["2026-01-03T00:00:00Z"]), After::Page(2)),
        (Vec::new(), After::End),
    ];
    let read = read_through(marked("2026-01-02T00:00:00Z"), 4, &pages);
    assert_eq!(read.pages(), 1);
    let mut read = ReadBack::whole(marked("2026-01-02T00:00:00Z"), 4);
    assert!(read.page(&ok(), &pages[0].0));
    assert_eq!(read.onward(After::Page(())), Some(()));
    assert!(read.page(&ok(), &pages[1].0));
    assert_eq!(read.onward(After::<()>::End), None);
    assert!(!read.cut());
    // It is cut where it stops at the most pages before the end.
    let mut read = ReadBack::whole(marked("2026-01-02T00:00:00Z"), 1);
    assert!(read.page(&ok(), &pages[0].0));
    assert_eq!(read.onward(After::Page(())), None);
    assert!(read.cut());
}

#[test]
fn a_whole_read_reads_past_an_id_seen_and_asks_with_no_validators() {
    let before = Cursor::new(
        Validators::given(Some("\"1\""), Some("then")),
        None,
        vec!["v1".to_owned()],
    );
    let mut read = ReadBack::whole(before.clone(), 2);
    assert_eq!(read.asked(request()).headers.iter().count(), 0);
    // Tags listed by name: the one made since sorts behind one seen.
    let first = [Stamped::new("v1", None)];
    let second = [Stamped::new("v2", None)];
    assert!(read.page(&validated("\"2\"", "now"), &first));
    assert!(!read.fresh(&first[0]));
    assert_eq!(read.onward(After::Page(())), Some(()));
    assert!(read.page(&ok(), &second));
    assert!(read.fresh(&second[0]));
    // The listing goes on past the most pages, so the read is cut.
    assert_eq!(read.onward(After::Page(())), None);
    assert!(read.cut());
    let next = read.cursor(500);
    assert_eq!(
        next.validators(),
        &Validators::given(Some("\"2\""), Some("now"))
    );
    assert_eq!(next.seen(), ["v1", "v2"]);
    // A first poll reads on all the same, and is not cut at the end.
    let mut first_poll = ReadBack::whole(Cursor::default(), 4);
    assert!(first_poll.page(&ok(), &first));
    assert_eq!(first_poll.onward(After::<()>::End), None);
    assert!(!first_poll.cut());
}

#[test]
fn a_whole_read_that_is_conditional_ends_where_nothing_changed() {
    let before = Cursor::new(
        Validators::given(Some("\"1\""), Some("then")),
        None,
        vec!["v1".to_owned()],
    );
    let mut read = ReadBack::whole(before.clone(), 4).conditional();
    assert_eq!(read.asked(request()), before.asked(request()));
    assert!(!read.page(&answer(304, None), &[]));
    assert!(!read.changed());
    assert_eq!(read.cursor(500), before);
    // It is whole all the same.
    let mut read = ReadBack::whole(before, 4).conditional();
    assert!(read.page(&ok(), &[Stamped::new("v1", None)]));
}

#[test]
fn an_answer_that_nothing_changed_which_nobody_asked_for_is_a_refusal() {
    let unasked = answer(status::NOT_MODIFIED, Some("\"f\""));
    assert!(!Validators::none().unchanged(&unasked));
    for held in [
        Validators::given(Some("\"e\""), None),
        Validators::given(None, Some("then")),
    ] {
        assert!(held.unchanged(&unasked));
        assert!(!held.unchanged(&ok()));
    }
    // One holds no validators, and one asks with none.
    let marked = marked("2026-01-01T00:00:00Z");
    let held = Cursor::new(
        Validators::given(Some("\"e\""), None),
        None,
        vec!["a".to_owned()],
    );
    for (before, mut read) in [
        (marked.clone(), ReadBack::new(marked, 4)),
        (held.clone(), ReadBack::whole(held, 4)),
    ] {
        assert!(!read.unchanged(&unasked));
        assert!(!read.page(&unasked, &[]));
        assert!(read.changed());
        assert!(!read.cut());
        assert_eq!(read.cursor(500), before);
    }
}

#[test]
fn what_a_poll_found_is_its_items_its_next_cursor_and_how_the_read_went() {
    let mut read = ReadBack::new(marked("2026-01-02T00:00:00Z"), 4);
    read.page(
        &validated("\"2\"", "then"),
        &listing(&["2026-01-03T00:00:00Z"]),
    );
    let polled = read.polled(vec![3], 500);
    assert_eq!(polled.items(), [3]);
    assert_eq!(polled.cursor(), &read.cursor(500));
    assert!(polled.changed());
    assert!(!polled.cut());
    assert_eq!(polled.clone().into_items(), [3]);
    read.cut_short();
    assert!(read.cut());
    assert!(read.polled(Vec::<u8>::new(), 500).cut());
    let held = Cursor::new(Validators::given(Some("\"1\""), None), None, Vec::new());
    let mut unchanged = ReadBack::new(held, 4);
    unchanged.page(&answer(304, None), &[]);
    assert!(!unchanged.polled(Vec::<u8>::new(), 500).changed());
}
