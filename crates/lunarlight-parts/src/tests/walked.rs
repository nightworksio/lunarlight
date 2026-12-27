//! What a step through a list comes to, which rows it chooses, and what a
//! row that holds a link is.

use super::*;

#[test]
fn a_step_past_an_end_says_so_and_goes_nowhere() {
    let mut list = list("abc");
    list.go("a");
    for step in [Step::Previous, Step::PageBack] {
        assert_eq!(list.step(step, 25), Walked::Past(Edge::Start), "{step:?}");
    }
    // The first is where the person is, and past nothing.
    assert_eq!(came(list.step(Step::First, 25)), "a");
    list.go("c");
    for step in [Step::Next, Step::PageOn] {
        assert_eq!(list.step(step, 25), Walked::Past(Edge::End), "{step:?}");
    }
    assert_eq!(came(list.step(Step::Last, 25)), "c");
    assert_eq!(list.active(), Some("c"));
    let to = list.step(Step::Previous, 25).moved().unwrap();
    assert_eq!((to.key.as_str(), to.id.as_str()), ("b", "l-b"));
    assert_eq!(Walked::Past(Edge::End).moved(), None);
    let mut empty = super::list("");
    for step in Step::ALL {
        assert_eq!(empty.step(step, 25), Walked::Past(step.towards()));
    }
    assert_eq!(empty.go("a"), None);
}

#[test]
fn a_step_from_a_row_that_is_filtered_out_goes_to_the_nearest_there_is() {
    let order = rows("abcdefg");
    let from = |key: &str, step| {
        let mut list = list("bcf");
        list.go("b");
        came(list.step_from(key, &order, step, 10))
    };
    for (key, step, to) in [
        ("d", Step::Next, "f"),
        ("d", Step::PageOn, "f"),
        ("d", Step::Previous, "c"),
        ("d", Step::PageBack, "c"),
        ("d", Step::First, "b"),
        ("d", Step::Last, "f"),
        ("a", Step::Next, "b"),
        ("a", Step::Previous, "past the Start"),
        ("g", Step::Next, "past the End"),
        ("g", Step::Previous, "f"),
        // One that is in the list is walked on from.
        ("c", Step::Next, "f"),
        ("c", Step::Previous, "b"),
        ("f", Step::Next, "past the End"),
        // One that nobody knows is no place to go on from.
        ("x", Step::Next, "c"),
        ("x", Step::Previous, "past the Start"),
    ] {
        assert_eq!(from(key, step), to, "{key} {step:?}");
    }
    let mut list = list("bcf");
    list.go("b");
    list.step_from("g", &order, Step::Next, 10);
    assert_eq!(list.active(), Some("b"));
    list.step_from("d", &order, Step::Next, 10);
    assert_eq!(list.active(), Some("f"));
}

#[test]
fn shift_chooses_the_rows_that_are_walked_over() {
    let mut list = list("abcdefgh").several();
    let mut walk = |keys: &[Pressed]| {
        for pressed in keys {
            list.press(*pressed, 25).unwrap();
        }
        list.chosen().concat()
    };
    let (up, down) = (shifted(Key::Up), shifted(Key::Down));
    // From a list in which none is active, the row that is gone to.
    assert_eq!(walk(&[down]), "a");
    assert_eq!(walk(&[down, down]), "abc");
    // A step back lets go of a row, and the row it began at stays.
    assert_eq!(walk(&[up]), "ab");
    assert_eq!(walk(&[up]), "a");
    // Past an end nothing changes.
    assert_eq!(walk(&[up]), "a");
    // Walked on without it, and begun anew.
    assert_eq!(
        walk(&[Key::Down.into(), Key::Down.into(), Key::Down.into()]),
        "a"
    );
    assert_eq!(walk(&[down]), "ade");
    assert_eq!(walk(&[up, up]), "acd");
    assert_eq!(walk(&[shifted(Key::End)]), "adefgh");
    assert_eq!(walk(&[Key::Home.into()]), "adefgh");
    assert_eq!(walk(&[shifted(Key::PageDown)]), "abcdefgh");
    assert_eq!(walk(&[shifted(Key::Home)]), "adefgh");
    // At an end there is no row to walk over, and none is chosen.
    list.choose(None);
    list.go("h");
    assert_eq!(list.press(down, 25), Some(Walked::Past(Edge::End)));
    assert_eq!(list.chosen().len(), 0);
}

#[test]
fn what_shift_chose_stays_as_the_list_changes() {
    let mut list = list("abcdef").several();
    list.go("b");
    list.press(shifted(Key::Down), 25);
    // The focus came to the row that was walked to, which begins nothing.
    list.go("c");
    list.press(shifted(Key::Up), 25);
    assert_eq!(list.chosen(), ["b"]);
    list.press(shifted(Key::Down), 25);
    list.press(shifted(Key::Down), 25);
    assert_eq!(list.chosen(), ["b", "c", "d"]);
    assert!(!list.is_chosen("x"));
    // `c` is filtered out: it stays chosen, and is not in the list.
    list.change(rows("fdba"), 0).unwrap();
    assert_eq!(list.chosen(), ["d", "b"]);
    assert_eq!(list.active(), Some("d"));
    assert!(list.is_chosen("c"));
    assert!(!list.is_chosen("a"));
    assert!(!list.is_chosen("x"));
    list.press(shifted(Key::Up), 25);
    assert_eq!(list.chosen(), ["f", "d", "b"]);
    let mark = list.mark(&VIEW);
    list.resume(&mark, 25);
    list.step_choosing(Step::Last, 25);
    assert_eq!(list.chosen(), ["f", "d", "b", "a"]);
    list.step_choosing(Step::First, 25);
    assert_eq!(list.chosen(), ["f", "d", "b"]);
}

#[test]
fn what_shift_chose_stays_where_nothing_is_active_on_coming_back() {
    let mut list = list("abcdef").several();
    let mut mark = list.mark(&VIEW);
    mark.active = None;
    list.go("b");
    list.press(shifted(Key::Down), 25);
    list.resume(&mark, 25);
    assert_eq!((list.active(), list.chosen()), (None, vec!["b", "c"]));
    // Choosing begins anew at the row that is gone to.
    list.press(shifted(Key::Down), 25);
    assert_eq!(list.chosen(), ["a", "b", "c"]);
}

#[test]
fn a_row_is_chosen_and_let_go_of() {
    let mut one = list("abcd");
    one.toggle("b");
    one.toggle("c");
    assert_eq!(one.chosen(), ["c"]);
    one.toggle("c");
    assert!(one.chosen().is_empty(), "the row was let go of");
    // Shift is not a key of a list in which one row is chosen.
    one.go("a");
    assert_eq!(one.press(shifted(Key::Down), 25), None);
    assert_eq!(one.active(), Some("a"));
    one.choose(Some("d"));
    assert_eq!(came(one.step_choosing(Step::Next, 25)), "b");
    assert_eq!(one.chosen(), ["b"]);
    assert_eq!(came(one.step_choosing(Step::Next, 25)), "c");
    assert_eq!(one.chosen(), ["c"]);

    let mut many = list("abcd").several();
    many.toggle("a");
    many.go("b");
    many.step_choosing(Step::Next, 25);
    many.toggle("b");
    assert_eq!(many.chosen(), ["a", "c"]);
    many.step_choosing(Step::Next, 25);
    assert_eq!(many.chosen(), ["a", "c", "d"]);
    many.choose(Some("b"));
    assert_eq!(many.chosen(), ["b"]);
    many.choose(None);
    assert!(many.chosen().is_empty(), "none is chosen");
}

#[test]
fn rows_that_hold_links_leave_them_links() {
    let mut links = List::new("l", Role::Links, rows("ab"), 10).unwrap();
    let own = links.attributes();
    assert_eq!(value(&own, "role"), Some("list"));
    assert_eq!(value(&own, "aria-orientation"), Some("-"));
    assert_eq!(value(&own, "aria-multiselectable"), None);
    links.go("b");
    let row = links.row("b").unwrap();
    assert_eq!(value(&row, "role"), Some("listitem"));
    assert_eq!(value(&row, "aria-posinset"), Some("2"));
    assert_eq!(value(&row, "aria-setsize"), Some("2"));
    for name in ["id", "tabindex", "aria-selected"] {
        assert_eq!(value(&row, name), None, "{name} is not the row's");
    }
    let link = links.link("b").unwrap();
    assert_eq!(value(&link, "id"), Some("l-b"));
    assert_eq!(value(&link, "tabindex"), Some("0"));
    assert_eq!(value(&link, "role"), None);
    let other = links.link("a").unwrap();
    assert_eq!(value(&other, "tabindex"), Some("-1"));
    assert_eq!(links.link("x"), None);
    let pointed = links.focus(Focus::Pointed).link("b").unwrap();
    assert_eq!(value(&pointed, "tabindex"), Some("-"));
    assert_eq!(list("a").link("a"), None);
}
