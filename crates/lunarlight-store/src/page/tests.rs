use lunarlight_testkit::key;

use super::*;
use crate::FailedKind;
use crate::testing::a_credential;

fn size(keys: usize) -> PageSize {
    PageSize::new(keys).unwrap()
}

/// The keys `a` to `e` under `notes`, in no order.
fn notes() -> Vec<Vec<String>> {
    ["d", "b", "e", "a", "c"]
        .map(|note| key(&["notes", note]))
        .to_vec()
}

fn note(name: &str) -> Vec<String> {
    key(&["notes", name])
}

#[test]
fn a_page_holds_at_least_one_key_and_at_most_a_thousand() {
    assert_eq!(PageSize::MOST, 1000);
    assert_eq!(PageSize::new(0), Err(NoPage));
    assert_eq!(PageSize::new(1).map(PageSize::get), Ok(1));
    assert_eq!(PageSize::new(2).map(PageSize::get), Ok(2));
    assert_eq!(PageSize::new(999).map(PageSize::get), Ok(999));
    assert_eq!(PageSize::new(1000).map(PageSize::get), Ok(1000));
    assert_eq!(PageSize::new(1001), Err(NoPage));
    assert_eq!(PageSize::new(usize::MAX), Err(NoPage));
}

#[test]
fn a_size_that_is_refused_says_what_a_page_holds() {
    assert_eq!(NoPage.kind(), "no_page");
    assert_eq!(
        NoPage.to_string(),
        "a page holds at least one key, and no more than 1000 of them"
    );
    assert_eq!(
        lunarlight_said::Says::said(&NoPage).json(),
        r#"{"id":"store.page","arguments":{"most":1000}}"#
    );
}

#[test]
fn neither_a_cursor_nor_a_page_prints_a_key() {
    let credential = a_credential();
    let session = key(&["sessions", credential.as_str()]);
    let cursor = Cursor::after(&key(&["sessions"]), &session).unwrap();
    assert_eq!(format!("{cursor:?}"), "Cursor([REDACTED])");
    let more = Page {
        keys: vec![session.clone()],
        next: Some(cursor),
    };
    assert_eq!(
        format!("{more:?}"),
        "Page { keys: [REDACTED], next: Some(Cursor([REDACTED])) }"
    );
    let done = Page {
        keys: vec![session],
        next: None,
    };
    assert_eq!(format!("{done:?}"), "Page { keys: [REDACTED], next: None }");
}

#[test]
fn a_cursor_answers_its_key_to_its_own_prefix_alone() {
    let cursor = Cursor::after(&key(&["notes"]), &note("b")).unwrap();
    assert_eq!(cursor.under(&key(&["notes"])).unwrap(), note("b"));
    for other in [
        key(&[]),
        key(&["note"]),
        key(&["notes", "b"]),
        key(&["Notes"]),
    ] {
        let refused = cursor.under(&other).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(
            refused.reason(),
            "a cursor is asked of the prefix it was answered for"
        );
    }
}

#[test]
fn a_cursor_stands_after_a_key_under_its_prefix_alone() {
    let notes = key(&["notes"]);
    assert!(Cursor::after(&notes, &note("a")).is_ok());
    assert!(Cursor::after(&notes, &key(&["notes", "a", "b"])).is_ok());
    assert!(Cursor::after(&[], &key(&["a"])).is_ok());
    for elsewhere in [
        key(&[]),
        key(&["notes"]),
        key(&["drafts", "a"]),
        key(&["drafts"]),
        key(&["notesa", "a"]),
    ] {
        let refused = Cursor::after(&notes, &elsewhere).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(
            refused.reason(),
            "a cursor stands after a key under its prefix"
        );
    }
    assert!(Cursor::after(&[], &[]).is_err());
}

#[test]
fn a_page_with_a_next_one_ends_at_a_key_under_its_prefix() {
    let notes = key(&["notes"]);
    let strays = || [key(&["drafts", "a"]), key(&["drafts", "b"])];
    let refused = Page::taken(&notes, strays(), size(1)).unwrap_err();
    assert_eq!(
        refused.reason(),
        "a cursor stands after a key under its prefix"
    );
    let refused = Page::cut(&notes, strays().to_vec(), None, size(1)).unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
}

#[test]
fn a_cursor_is_written_as_a_text_and_read_back() {
    for (prefix, after, text) in [
        (&[] as &[&str], &["a"] as &[&str], ".a~"),
        (&["notes"], &["notes", "a/b"], "notes~.notes~a_2fb~"),
        (&["a", "B-2"], &["a", "B-2", "", "c"], "a~B-2~.a~B-2~~c~"),
        (&[""], &["", "\u{0}"], "~.~_00~"),
    ] {
        let cursor = Cursor::after(&key(prefix), &key(after)).unwrap();
        assert_eq!(cursor.expose(), text);
        let read = Cursor::read(text).unwrap();
        assert_eq!(read, cursor, "{text}");
        assert_eq!(read.under(&key(prefix)).unwrap(), key(after), "{text}");
    }
}

#[test]
fn a_text_that_is_no_cursor_is_refused_and_not_quoted() {
    let credential = a_credential();
    let unseamed = format!("{credential}~");
    for text in [
        "",
        ".",
        "a~",
        "a~.",
        // The key is the prefix, or is not under it, or is above it.
        "a~.a~",
        "a~.b~c~",
        "a~b~.a~",
        "a~b~.a~c~",
        // A name that no key is written as, on either side.
        "a.a~b~",
        "A_2F~.A_2F~b~",
        "a~.a~b",
        "a~.a~_2F~",
        "a~.a~b~.c~",
        unseamed.as_str(),
    ] {
        let refused = Cursor::read(text).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused, "{text}");
        assert_eq!(refused.reason(), "the text is no cursor", "{text}");
    }
}

#[test]
fn the_keys_a_listing_has_left_are_taken_up_to_the_page_s_size() {
    let prefix = key(&["notes"]);
    let left = || ["a", "b", "c"].map(note);
    let fewer = Page::taken(&prefix, left(), size(4)).unwrap();
    assert_eq!(fewer.keys, left());
    assert_eq!(fewer.next, None);
    let all = Page::taken(&prefix, left(), size(3)).unwrap();
    assert_eq!(all.keys, left());
    assert_eq!(all.next, None);
    let some = Page::taken(&prefix, left(), size(2)).unwrap();
    assert_eq!(some.keys, [note("a"), note("b")]);
    assert_eq!(some.next, Cursor::after(&prefix, &note("b")).ok());
    let one = Page::taken(&prefix, left(), size(1)).unwrap();
    assert_eq!(one.keys, [note("a")]);
    assert_eq!(one.next, Cursor::after(&prefix, &note("a")).ok());
    assert!(one.next.is_some());
    let none = Page::taken(&prefix, [], size(1)).unwrap();
    assert_eq!(none.keys, Vec::<Vec<String>>::new());
    assert_eq!(none.next, None);
}

#[test]
fn no_more_than_one_key_past_the_page_is_taken() {
    let mut read = 0_u32;
    let keys = ["a", "b", "c", "d", "e"].into_iter().map(|name| {
        read = read.saturating_add(1);
        note(name)
    });
    let page = Page::taken(&key(&["notes"]), keys, size(2)).unwrap();
    assert_eq!(page.keys.len(), 2);
    assert_eq!(read, 3);
}

#[test]
fn every_key_is_cut_into_pages_in_the_order_of_its_parts() {
    let prefix = key(&["notes"]);
    let first = Page::cut(&prefix, notes(), None, size(2)).unwrap();
    assert_eq!(first.keys, [note("a"), note("b")]);
    let second = Page::cut(&prefix, notes(), first.next.as_ref(), size(2)).unwrap();
    assert_eq!(second.keys, [note("c"), note("d")]);
    let third = Page::cut(&prefix, notes(), second.next.as_ref(), size(2)).unwrap();
    assert_eq!(third.keys, [note("e")]);
    assert_eq!(third.next, None);
    let whole = Page::cut(&prefix, notes(), None, size(5)).unwrap();
    assert_eq!(whole.keys, ["a", "b", "c", "d", "e"].map(note));
    assert_eq!(whole.next, None);
}

#[test]
fn a_page_goes_on_after_its_cursor_s_key_whether_it_is_still_there() {
    let prefix = key(&["notes"]);
    let after = |name: &str| Cursor::after(&prefix, &note(name)).unwrap();
    let cut = |cursor: &Cursor| Page::cut(&prefix, notes(), Some(cursor), size(5)).unwrap();
    assert_eq!(cut(&after("c")).keys, [note("d"), note("e")]);
    // A key deleted since the page it ended is a place between two others.
    assert_eq!(cut(&after("bb")).keys, [note("c"), note("d"), note("e")]);
    assert_eq!(cut(&after("")).keys.len(), 5);
    let past = cut(&after("e"));
    assert_eq!(past.keys, Vec::<Vec<String>>::new());
    assert_eq!(past.next, None);
}

#[test]
fn a_cursor_of_another_prefix_cuts_no_page() {
    let cursor = Cursor::after(&key(&["drafts"]), &key(&["drafts", "a"])).unwrap();
    let refused = Page::cut(&key(&["notes"]), notes(), Some(&cursor), size(2)).unwrap_err();
    assert_eq!(
        refused.reason(),
        "a cursor is asked of the prefix it was answered for"
    );
}
