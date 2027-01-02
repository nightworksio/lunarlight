//! What each part answers at its edges, asked of the engine directly.

use lunarlight_said::Says as _;

use super::*;
use crate::heights::Heights;

mod walked;

/// The rows `a`, `b`, `c` and so on, as many as `text` has letters.
fn rows(text: &str) -> Vec<String> {
    text.chars().map(String::from).collect()
}

/// A listbox `l` of the rows `text`, each ten high.
fn list(text: &str) -> List {
    List::new("l", Role::Listbox, rows(text), 10).unwrap()
}

/// The value of the attribute `name` among `attributes`, `-` where the
/// element is to lose it, and nothing where it is not named.
fn value<'a>(attributes: &'a [Attribute], name: &str) -> Option<&'a str> {
    let found = attributes.iter().find(|one| one.name == name)?;
    Some(found.value.as_deref().unwrap_or("-"))
}

/// What a step came to: the key of the row, or the end it led past.
fn came(walked: Walked) -> String {
    match walked {
        Walked::To(moved) => moved.key,
        Walked::Past(edge) => format!("past the {edge:?}"),
    }
}

/// `key` pressed with Shift.
const fn shifted(key: Key) -> Pressed {
    Pressed { key, shift: true }
}

const VIEW: View = View {
    top: 0,
    height: 25,
    beyond: 0,
};

#[test]
fn heights_are_summed_and_found_again() {
    let mut heights = Heights::new(vec![10, 20, 30, 40, 50]);
    let before = |heights: &Heights| (0..=5).map(|at| heights.before(at)).collect::<Vec<_>>();
    assert_eq!(before(&heights), [0, 10, 30, 60, 100, 150]);
    assert_eq!(heights.total(), 150);
    for (offset, at) in [
        (0, 0),
        (9, 0),
        (10, 1),
        (29, 1),
        (30, 2),
        (99, 3),
        (100, 4),
        (149, 4),
        (150, 4),
        (9_999, 4),
    ] {
        assert_eq!(heights.at(offset), at, "{offset}");
    }
    heights.set(1, 5);
    heights.set(4, 60);
    heights.set(9, 7);
    assert_eq!(before(&heights), [0, 10, 15, 45, 85, 145]);
    assert_eq!((heights.of(1), heights.of(4), heights.of(5)), (5, 60, 0));
    assert_eq!((heights.at(14), heights.at(15)), (1, 2));
    let none = Heights::new(Vec::new());
    assert_eq!((none.total(), none.at(5), none.before(0)), (0, 0, 0));
}

#[test]
fn a_step_takes_no_longer_in_a_long_list() {
    // Each level of sums is passed once, and there are as many whatever the
    // rows: this list has the most there may be.
    let keys: Vec<String> = (0..MOST_ROWS).map(|at| at.to_string()).collect();
    let mut long = List::new("l", Role::List, keys.clone(), 10).unwrap();
    assert_eq!(long.height(), 10_485_760);
    assert!(long.measure("0", 20));
    let view = View {
        top: 5_000_010,
        ..VIEW
    };
    let drawn = long.draw(&view);
    assert_eq!((drawn.first, drawn.end), (500_000, 500_003));
    assert_eq!((drawn.before, drawn.after), (5_000_010, 5_485_730));
    assert_eq!(long.top("1048575"), Some(10_485_760));
    let more: Vec<String> = keys.into_iter().chain(["more".to_owned()]).collect();
    let error = List::new("l", Role::List, more, 10).unwrap_err();
    assert_eq!((error.reason(), error.at()), (Kind::Many, None));
}

#[test]
fn a_list_is_refused_where_two_rows_have_one_key() {
    let error = List::new("l", Role::List, rows("aba"), 10).unwrap_err();
    assert_eq!((error.kind(), error.at()), ("twice", Some(2)));
    assert_eq!(error.to_string(), "a key is in the list twice, at 2");
    let many = Error::new(Kind::Many, None);
    assert_eq!(many.to_string(), "the list has more rows than are held");
    let empty = Error::new(Kind::Empty, None);
    assert_eq!(empty.to_string(), "the list has nothing in it");
    assert_eq!(
        error.said().json(),
        r#"{"id":"parts.placed","arguments":{"what":{"id":"parts.kind.twice","arguments":{}},"place":2}}"#
    );
}

#[test]
fn only_what_is_near_the_view_is_drawn() {
    let mut list = list("abcdefghij");
    let drawn = |list: &List, top, height, beyond| {
        let drawn = list.draw(&View {
            top,
            height,
            beyond,
        });
        (
            drawn.first,
            drawn.end,
            drawn.before,
            drawn.after,
            drawn.kept,
        )
    };
    assert_eq!(drawn(&list, 0, 25, 0), (0, 3, 0, 70, None));
    assert_eq!(drawn(&list, 40, 25, 0), (4, 7, 40, 30, Some(0)));
    assert_eq!(drawn(&list, 40, 25, 15), (2, 9, 20, 10, Some(0)));
    assert_eq!(drawn(&list, 5, 25, 15), (0, 5, 0, 50, None));
    assert_eq!(drawn(&list, 90, 25, 0), (9, 10, 90, 0, Some(0)));
    // Scrolled past the end, as when rows were just filtered out.
    assert_eq!(drawn(&list, 900, 25, 0), (9, 10, 90, 0, Some(0)));
    list.go("c");
    assert_eq!(drawn(&list, 40, 25, 0), (4, 7, 40, 30, Some(2)));
    assert_eq!(drawn(&list, 20, 25, 0).4, None);
    list.go("h");
    assert_eq!(drawn(&list, 40, 25, 0).4, Some(7));
    let empty = super::tests::list("");
    assert_eq!(drawn(&empty, 0, 25, 0), (0, 0, 0, 0, None));
}

#[test]
fn a_row_is_never_nothing_high_and_never_too_many_are_drawn() {
    let keys = (0..2_000).map(|at| at.to_string()).collect();
    let mut low = List::new("l", Role::List, keys, 0).unwrap();
    assert_eq!(low.height(), 2_000);
    assert!(!low.measure("0", 0));
    let view = View {
        height: 1_000,
        ..VIEW
    };
    let drawn = low.draw(&view);
    assert_eq!((drawn.first, drawn.end), (0, MOST_DRAWN));
    // However far beyond the view they are, those in it are drawn.
    let near = |top, height, beyond| {
        let drawn = low.draw(&View {
            top,
            height,
            beyond,
        });
        (drawn.first, drawn.end)
    };
    assert_eq!(near(1_000, 10, 100), (900, 1_111));
    assert_eq!(near(1_000, 10, 600), (756, 1_256));
    assert_eq!(near(1_985, 10, 600), (1_500, 2_000));
    assert_eq!(near(1_000, 800, 600), (1_000, 1_500));
    assert_eq!(near(20, 10, 600), (0, 500));
    assert!(low.measure("0", u32::MAX));
    assert_eq!(low.height(), u64::from(MOST_HEIGHT) + 1_999);
}

#[test]
fn rows_differ_in_height() {
    let mut list = list("abcd");
    assert!(list.measure("b", 30));
    assert!(!list.measure("b", 30));
    assert!(!list.measure("x", 30));
    assert_eq!(list.height(), 60);
    assert_eq!((list.top("b"), list.top("c")), (Some(10), Some(40)));
    assert_eq!(list.top("x"), None);
    let drawn = list.draw(&VIEW);
    assert_eq!((drawn.first, drawn.end), (0, 2));
}

#[test]
fn a_list_is_walked_by_its_keys() {
    let mut list = list("abcdefghij");
    let mut at = |key| list.press(key, 25).map(came).unwrap_or_default();
    assert_eq!(at(Key::Down), "a");
    assert_eq!(at(Key::Down), "b");
    assert_eq!(at(Key::Up), "a");
    assert_eq!(at(Key::PageDown), "c");
    assert_eq!(at(Key::PageDown), "e");
    assert_eq!(at(Key::PageUp), "b");
    assert_eq!(at(Key::PageUp), "a");
    assert_eq!(at(Key::End), "j");
    assert_eq!(at(Key::Up), "i");
    assert_eq!(at(Key::PageDown), "j");
    assert_eq!(at(Key::Home), "a");
    for key in [Key::Left, Key::Right, Key::Enter, Key::Space] {
        assert_eq!(at(key), "", "{key:?}");
    }
    // A page shorter than a row goes on by one all the same.
    assert_eq!(list.press(Key::PageDown, 1).map(came).unwrap(), "b");
    assert_eq!(list.press(Key::PageUp, 1).map(came).unwrap(), "a");
    assert_eq!(list.active(), Some("a"));
}

#[test]
fn a_list_that_none_is_active_in_is_gone_into_at_an_end() {
    let first = |step| came(list("abc").step(step, 10));
    assert_eq!(first(Step::Last), "c");
    for step in [
        Step::Previous,
        Step::Next,
        Step::First,
        Step::PageBack,
        Step::PageOn,
    ] {
        assert_eq!(first(step), "a", "{step:?}");
    }
}

#[test]
fn arrows_follow_the_direction_that_is_shown() {
    let step = |key, axis, direction| Step::of(key, axis, direction).map(Step::name);
    let (down, across) = (Axis::Vertical, Axis::Horizontal);
    for direction in Direction::ALL {
        assert_eq!(step(Key::Up, down, direction), Some("previous"));
        assert_eq!(step(Key::Down, down, direction), Some("next"));
        assert_eq!(step(Key::Up, across, direction), None);
        assert_eq!(step(Key::Down, across, direction), None);
        assert_eq!(step(Key::Left, down, direction), None);
        assert_eq!(step(Key::Right, down, direction), None);
        assert_eq!(step(Key::Home, across, direction), Some("first"));
        assert_eq!(step(Key::End, across, direction), Some("last"));
        assert_eq!(step(Key::PageUp, across, direction), Some("page_back"));
        assert_eq!(step(Key::PageDown, across, direction), Some("page_on"));
    }
    assert_eq!(step(Key::Left, across, Direction::Ltr), Some("previous"));
    assert_eq!(step(Key::Right, across, Direction::Ltr), Some("next"));
    assert_eq!(step(Key::Left, across, Direction::Rtl), Some("next"));
    assert_eq!(step(Key::Right, across, Direction::Rtl), Some("previous"));
    let mut row = list("abc").horizontal(Direction::Rtl);
    row.go("a");
    assert_eq!(row.press(Key::Left, 10).map(came).unwrap(), "b");
    let attributes = row.attributes();
    assert_eq!(value(&attributes, "aria-orientation"), Some("horizontal"));
}

#[test]
fn the_active_row_is_brought_into_view() {
    let mut list = list("abcdefghij");
    let reveal = |list: &List, top, height| {
        list.reveal(&View {
            top,
            height,
            beyond: 0,
        })
    };
    assert_eq!(reveal(&list, 50, 25), None);
    list.go("c");
    assert_eq!(reveal(&list, 0, 25), Some(5));
    assert_eq!(reveal(&list, 5, 25), None);
    assert_eq!(reveal(&list, 0, 30), None);
    assert_eq!(reveal(&list, 20, 25), None);
    assert_eq!(reveal(&list, 21, 25), Some(20));
    // One higher than the view is seen from its top.
    assert_eq!(reveal(&list, 0, 5), Some(20));
    assert_eq!(reveal(&list, 20, 5), None);
    assert_eq!(reveal(&list, 20, 10), None);
}

#[test]
fn a_row_that_stays_is_still_the_active_one() {
    let mut list = list("abcdef");
    list.measure("b", 30);
    list.go("d");
    // Scrolled four into `c`, whose top is at 40.
    let changed = list.change(rows("xbdca"), 44).unwrap();
    assert_eq!((changed.moved, changed.emptied), (None, false));
    assert_eq!(list.active(), Some("d"));
    // `x` is as high as was guessed, and `b` as it was measured.
    assert_eq!(list.top("c"), Some(50));
    assert_eq!(changed.top, 54);
}

#[test]
fn a_row_that_is_gone_hands_it_to_its_neighbour() {
    let heir = |to: &str| {
        let mut list = list("abcdef");
        list.go("c");
        let changed = list.change(rows(to), 0).unwrap();
        let moved = changed.moved.map(|to| (to.key, to.id, to.focus));
        (moved, changed.emptied)
    };
    let row = |key: &str| (Some((key.to_owned(), format!("l-{key}"), true)), false);
    assert_eq!(heir("abdef"), row("d"));
    assert_eq!(heir("fba"), row("f"));
    assert_eq!(heir("ab"), row("b"));
    assert_eq!(heir("xyz"), row("x"));
    assert_eq!(heir(""), (None, true));
    let mut idle = list("abc");
    let changed = idle.change(rows(""), 0).unwrap();
    assert_eq!((changed.moved, changed.emptied), (None, false));
    assert_eq!(idle.active(), None);
}

#[test]
fn what_was_seen_stays_where_it_was() {
    let top = |to: &str, top| list("abcdef").change(rows(to), top).unwrap().top;
    assert_eq!(top("abcdef", 23), 23);
    assert_eq!(top("cdef", 23), 3);
    // The row at the top is gone: the next is seen from its own top.
    assert_eq!(top("abdef", 23), 20);
    assert_eq!(top("ab", 23), 10);
    assert_eq!(top("xyz", 23), 0);
    assert_eq!(top("", 23), 0);
}

/// A mark of the rows `text`, each ten high, scrolled `into` the first.
fn mark(active: Option<(&str, usize)>, first: usize, into: u32, text: &str) -> Mark {
    Mark {
        active: active.map(|(key, _)| key.to_owned()),
        at: active.map_or(0, |(_, at)| at),
        first,
        into,
        rows: rows(text).into_iter().map(|key| (key, 10)).collect(),
    }
}

#[test]
fn a_list_says_where_a_person_is_in_it() {
    let mut list = list("abcdefghij");
    let at = |list: &List, top, height| {
        list.mark(&View {
            top,
            height,
            beyond: 900,
        })
    };
    assert_eq!(at(&list, 23, 25), mark(None, 2, 3, "cde"));
    list.go("i");
    assert_eq!(at(&list, 20, 20), mark(Some(("i", 8)), 2, 0, "cd"));
    assert_eq!(at(&list, 20, 21), mark(Some(("i", 8)), 2, 0, "cde"));
    assert_eq!(at(&list, 60, 0), mark(Some(("i", 8)), 6, 0, "g"));
    assert_eq!(at(&list, 900, 25), mark(Some(("i", 8)), 9, 810, "j"));
    list.measure("c", 900);
    let seen = [("b".to_owned(), 10), ("c".to_owned(), 900)];
    assert_eq!(at(&list, 15, 25).rows, seen);
    let keys = (0..2_000).map(|row| row.to_string()).collect();
    let low = List::new("l", Role::List, keys, 0).unwrap();
    let drawn: Vec<_> = at(&low, 7, 1_000)
        .rows
        .into_iter()
        .map(|row| row.0)
        .collect();
    assert_eq!(drawn.len(), MOST_DRAWN);
    assert_eq!(drawn.first().map(String::as_str), Some("7"));
}

#[test]
fn a_list_made_anew_is_come_back_to_before_a_row_is_measured() {
    let keys: Vec<String> = (0..5_000).map(|row| row.to_string()).collect();
    let made = || List::new("l", Role::List, keys.clone(), 20).unwrap();
    let mut left = made();
    // Rows of unlike heights, from 20 to 109.
    for (row, key) in (0_u32..).zip(&keys) {
        left.measure(key, 20 + row * 37 % 90);
    }
    left.go("4991");
    let view = |top| View {
        top,
        height: 600,
        beyond: 0,
    };
    let top = left.top("4991").unwrap() - 311;
    let mark = left.mark(&view(top));
    assert!(mark.rows.len() < 20, "a mark is of the rows in view alone");

    let mut anew = made();
    let back = anew.resume(&mark, 600);
    assert_eq!((back.moved, back.emptied), (None, false));
    assert_eq!(anew.active(), Some("4991"));
    assert_eq!(anew.top("4991"), Some(back.top + 311));
    assert_eq!(anew.mark(&view(back.top)), mark);
    let (then, now) = (left.draw(&view(top)), anew.draw(&view(back.top)));
    assert_eq!((now.first, now.end, now.kept), (then.first, then.end, None));
    // There is room below for the row to stand there.
    assert!(back.top + 600 <= anew.height());
}

#[test]
fn a_neighbour_stands_where_a_row_that_is_gone_stood() {
    let stood = mark(Some(("e", 4)), 3, 4, "def");
    let back = |text: &str, mark: &Mark, height| {
        let mut list = list(text);
        let back = list.resume(mark, height);
        (back.top, back.moved.map(|to| to.key), back.emptied)
    };
    let to = |key: &str| Some(key.to_owned());
    assert_eq!(back("abcdefghij", &stood, 25), (34, None, false));
    assert_eq!(back("abcdfghij", &stood, 25), (34, to("f"), false));
    // With none after it, and with none of them there.
    assert_eq!(back("abcdghij", &stood, 25), (24, to("d"), false));
    assert_eq!(back("abcghijk", &stood, 25), (34, to("h"), false));
    assert_eq!(back("ab", &stood, 25), (0, to("b"), false));
    assert_eq!(back("a", &stood, 25), (0, to("a"), false));
    assert_eq!(back("", &stood, 25), (0, None, true));
    assert_eq!(back("", &mark(None, 0, 0, ""), 25), (0, None, false));
    // Partly past the top of the view, which another in its place is not.
    let past = mark(Some(("d", 3)), 3, 4, "def");
    assert_eq!(back("abcdefghij", &past, 25), (34, None, false));
    assert_eq!(back("abcefghijk", &past, 25), (30, to("e"), false));
    assert_eq!(back("xabcefghij", &past, 25), (40, to("e"), false));
    let none = mark(None, 3, 4, "def");
    assert_eq!(back("abcefghijk", &none, 25), (30, None, false));
    // Out of view, where the rows that were in it are kept.
    let away = mark(Some(("b", 1)), 5, 4, "fgh");
    assert_eq!(back("abcdefghij", &away, 25), (54, None, false));
    assert_eq!(back("acdefghijk", &away, 25), (44, to("c"), false));
    assert_eq!(
        back("fgh", &mark(Some(("b", 9)), 0, 4, "fgh"), 25),
        (4, to("h"), false)
    );
    let low = mark(Some(("e", 4)), 2, 0, "cdefg");
    assert_eq!(back("abcd", &low, 25), (10, to("d"), false));
    assert_eq!(back("efghij", &low, 25), (0, None, false));
    // In a view too low for the place it stood at.
    assert_eq!(back("abcdefghij", &low, 21), (20, None, false));
    assert_eq!(back("abcdefghij", &low, 20), (30, None, false));
    assert_eq!(back("abcdefghij", &low, 5), (40, None, false));
}

#[test]
fn a_mark_with_no_active_row_leaves_none_active() {
    let mut list = list("abcdefghij");
    list.go("c");
    let back = list.resume(&mark(None, 3, 4, "def"), 25);
    assert_eq!((back.top, back.moved, list.active()), (34, None, None));
}

#[test]
fn a_change_that_is_refused_changes_nothing() {
    let mut list = list("abc");
    list.go("b");
    assert_eq!(list.change(rows("aa"), 0).unwrap_err().at(), Some(1));
    assert_eq!((list.active(), list.keys().len()), (Some("b"), 3));
    assert_eq!((list.place("c"), list.place("x")), (Some(2), None));
}

#[test]
fn a_row_says_its_place_among_all() {
    let mut list = list("abc");
    let of = |list: &List, key: &str, name: &str| {
        let row = list.row(key).unwrap();
        value(&row, name).map(str::to_owned)
    };
    let row = list.row("b").unwrap();
    assert_eq!(value(&row, "id"), Some("l-b"));
    assert_eq!(value(&row, "role"), Some("option"));
    assert_eq!(value(&row, "aria-posinset"), Some("2"));
    assert_eq!(value(&row, "aria-setsize"), Some("3"));
    assert_eq!(value(&row, "aria-selected"), Some("false"));
    // Tab reaches one row: the first, until another is active.
    assert_eq!(of(&list, "a", "tabindex").as_deref(), Some("0"));
    assert_eq!(value(&row, "tabindex"), Some("-1"));
    list.go("b");
    assert_eq!(of(&list, "a", "tabindex").as_deref(), Some("-1"));
    assert_eq!(of(&list, "b", "tabindex").as_deref(), Some("0"));
    list.choose(Some("c"));
    assert_eq!(of(&list, "c", "aria-selected").as_deref(), Some("true"));
    list.choose(None);
    assert_eq!(of(&list, "c", "aria-selected").as_deref(), Some("false"));
    assert_eq!(list.row("x"), None);

    let own = list.attributes();
    assert_eq!(value(&own, "id"), Some("l"));
    assert_eq!(value(&own, "role"), Some("listbox"));
    assert_eq!(value(&own, "aria-orientation"), Some("vertical"));
    assert_eq!(value(&own, "aria-multiselectable"), Some("-"));
    let own = list.several().attributes();
    assert_eq!(value(&own, "aria-multiselectable"), Some("true"));
    let plain = List::new("p", Role::List, rows("a"), 1).unwrap();
    assert_eq!(value(&plain.attributes(), "aria-orientation"), Some("-"));
    assert_eq!(value(&plain.row("a").unwrap(), "aria-selected"), None);
}

#[test]
fn a_list_that_is_pointed_into_leaves_the_focus_where_it_is() {
    let mut list = list("abc").focus(Focus::Pointed);
    assert_eq!(value(&list.holder(), "aria-controls"), Some("l"));
    assert_eq!(value(&list.holder(), "aria-activedescendant"), Some("-"));
    let far = View { top: 20, ..VIEW };
    assert_eq!(list.draw(&far).kept, None);
    let walked = list.press(Key::Down, 10);
    let moved = walked.and_then(Walked::moved).unwrap();
    assert_eq!((moved.id.as_str(), moved.focus), ("l-a", false));
    assert_eq!(value(&list.holder(), "aria-activedescendant"), Some("l-a"));
    assert_eq!(value(&list.row("a").unwrap(), "tabindex"), Some("-"));
    // What names it finds it in the page, wherever the list is scrolled to.
    assert_eq!(list.draw(&far).kept, Some(0));
}

#[test]
fn two_keys_never_share_an_id() {
    assert_eq!(id("l", "row-1"), "l-row-1");
    assert_eq!(id("l", "a b"), "l-a_20_b");
    assert_eq!(id("l", "a_20_b"), "l-a_5f_20_5f_b");
    assert_eq!(id("l", "é"), "l-_e9_");
    assert_eq!(id("l", ""), "l-");
}

#[test]
fn the_focus_goes_to_the_first_place_that_is_there() {
    let plan = Plan::new("main").or("opener").or("toolbar");
    let settle = |there: &[&str]| plan.settle(&|id| there.contains(&id)).map(str::to_owned);
    assert_eq!(settle(&["main", "toolbar", "opener"]).unwrap(), "opener");
    assert_eq!(settle(&["main", "toolbar"]).unwrap(), "toolbar");
    assert_eq!(settle(&["main"]).unwrap(), "main");
    assert_eq!(settle(&[]), None);
}

#[test]
fn a_dialog_is_named_and_gives_the_focus_back() {
    let back = || Plan::new("main").or("opener");
    let plain = Dialog::new("d", Name::By("title".to_owned()), back());
    let attributes = plain.attributes();
    assert_eq!(value(&attributes, "id"), Some("d"));
    assert_eq!(value(&attributes, "role"), Some("-"));
    assert_eq!(value(&attributes, "aria-labelledby"), Some("title"));
    assert_eq!(value(&attributes, "aria-label"), Some("-"));
    assert_eq!(value(&attributes, "aria-describedby"), Some("-"));
    assert_eq!(plain.opened(), None);
    let urgent = Dialog::new("d", Name::Text("Delete?".to_owned()), back())
        .help("why")
        .urgent()
        .first("cancel");
    let attributes = urgent.attributes();
    assert_eq!(value(&attributes, "role"), Some("alertdialog"));
    assert_eq!(value(&attributes, "aria-labelledby"), Some("-"));
    assert_eq!(value(&attributes, "aria-label"), Some("Delete?"));
    assert_eq!(value(&attributes, "aria-describedby"), Some("why"));
    assert_eq!(urgent.opened(), Some("cancel"));
    assert_eq!(urgent.closed(&|_| true), Some("opener"));
    assert_eq!(urgent.closed(&|id| id == "main"), Some("main"));
}

#[test]
fn tabs_go_round_and_show_one_panel() {
    let mut tabs = Tabs::new("t", rows("abc"), Activation::Automatic).unwrap();
    let mut press = |key| {
        tabs.press(key)
            .map(|turn| (turn.focus, turn.shown))
            .unwrap_or_default()
    };
    let to = |key: &str| (format!("t-{key}"), key.to_owned());
    assert_eq!(press(Key::Left), to("c"));
    assert_eq!(press(Key::Right), to("a"));
    assert_eq!(press(Key::Right), to("b"));
    assert_eq!(press(Key::Left), to("a"));
    assert_eq!(press(Key::End), to("c"));
    assert_eq!(press(Key::Home), to("a"));
    for key in [Key::Up, Key::Down, Key::PageUp, Key::PageDown] {
        assert_eq!(press(key), (String::new(), String::new()), "{key:?}");
    }
    assert_eq!(tabs.shown(), "a");
    assert_eq!(tabs.go("b").unwrap().shown, "b");
    assert_eq!(tabs.go("x"), None);
    let mut column = tabs.along(Axis::Vertical, Direction::Ltr);
    assert_eq!(column.press(Key::Down).unwrap().shown, "c");
    let attributes = column.attributes();
    assert_eq!(value(&attributes, "id"), Some("t"));
    assert_eq!(value(&attributes, "role"), Some("tablist"));
    assert_eq!(value(&attributes, "aria-orientation"), Some("vertical"));
    let mut arabic = column.along(Axis::Horizontal, Direction::Rtl);
    assert_eq!(arabic.press(Key::Right).unwrap().shown, "b");
    // With Shift an arrow is none of theirs.
    assert_eq!(arabic.press(shifted(Key::Right)), None);
    assert_eq!(arabic.shown(), "b");
}

#[test]
fn a_tab_that_waits_shows_its_panel_when_it_is_pressed() {
    let mut tabs = Tabs::new("t", rows("abc"), Activation::Manual).unwrap();
    let turn = tabs.press(Key::Right).unwrap();
    assert_eq!((turn.focus.as_str(), turn.shown.as_str()), ("t-b", "a"));
    let of = |tabs: &Tabs, key: &str, name: &str| {
        let tab = tabs.tab(key).unwrap();
        value(&tab, name).map(str::to_owned).unwrap()
    };
    assert_eq!(of(&tabs, "b", "tabindex"), "0");
    assert_eq!(of(&tabs, "b", "aria-selected"), "false");
    assert_eq!(of(&tabs, "a", "tabindex"), "-1");
    assert_eq!(of(&tabs, "a", "aria-selected"), "true");
    // Tab comes back to the one whose panel shows.
    tabs.left();
    assert_eq!(of(&tabs, "a", "tabindex"), "0");
    tabs.press(Key::Right);
    assert_eq!(tabs.press(Key::Enter).unwrap().shown, "b");
    tabs.press(Key::Right);
    assert_eq!(tabs.press(Key::Space).unwrap().shown, "c");
    // A press on a tab shows it at once.
    assert_eq!(tabs.go("a").unwrap().focus, "t-a");
    assert_eq!(tabs.shown(), "a");
}

#[test]
fn no_panel_has_the_id_of_a_tab() {
    let keys = ["a", "a-panel", "a_panel"].map(str::to_owned).to_vec();
    let tabs = Tabs::new("t", keys, Activation::Automatic).unwrap();
    let panel = tabs.panel("a", true).unwrap();
    for key in ["a", "a-panel", "a_panel"] {
        let tab = tabs.tab(key).unwrap();
        assert_ne!(value(&tab, "id"), value(&panel, "id"), "{key}");
    }
}

#[test]
fn a_tab_and_its_panel_name_each_other() {
    let tabs = Tabs::new("t", rows("ab"), Activation::Automatic).unwrap();
    let tab = tabs.tab("a").unwrap();
    assert_eq!(value(&tab, "id"), Some("t-a"));
    assert_eq!(value(&tab, "role"), Some("tab"));
    assert_eq!(value(&tab, "aria-controls"), Some("t-a_panel"));
    let shown = tabs.panel("a", false).unwrap();
    assert_eq!(value(&shown, "id"), Some("t-a_panel"));
    assert_eq!(value(&shown, "role"), Some("tabpanel"));
    assert_eq!(value(&shown, "aria-labelledby"), Some("t-a"));
    assert_eq!(value(&shown, "tabindex"), Some("0"));
    assert_eq!(value(&shown, "hidden"), Some("-"));
    let hidden = tabs.panel("b", true).unwrap();
    assert_eq!(value(&hidden, "tabindex"), Some("-"));
    assert_eq!(value(&hidden, "hidden"), Some(""));
    assert_eq!((tabs.tab("x"), tabs.panel("x", true)), (None, None));
    let refused = |keys: &str| {
        let error = Tabs::new("t", rows(keys), Activation::Manual).unwrap_err();
        (error.kind(), error.at())
    };
    assert_eq!(refused(""), ("empty", None));
    assert_eq!(refused("abb"), ("twice", Some(2)));
}

#[test]
fn the_same_notice_again_is_another() {
    let mut notices = Notices::new();
    assert_eq!(notices.say("Saved"), "Saved");
    assert_eq!(notices.say("Saved"), "Saved\u{a0}");
    assert_eq!(notices.say("Saved"), "Saved");
    assert_eq!(notices.say("Sent"), "Sent");
    // The region is empty from the start, so nothing is no change there.
    assert_eq!(Notices::new().say(""), "\u{a0}");
    let polite = Urgency::Polite.region();
    assert_eq!(value(&polite, "role"), Some("status"));
    assert_eq!(value(&polite, "aria-live"), Some("polite"));
    assert_eq!(value(&polite, "aria-atomic"), Some("true"));
    let urgent = Urgency::Assertive.region();
    assert_eq!(value(&urgent, "role"), Some("alert"));
    assert_eq!(value(&urgent, "aria-live"), Some("assertive"));
}

#[test]
fn a_field_is_read_with_its_help_and_its_error() {
    let plain = Field::new("name");
    let control = plain.control();
    assert_eq!(value(&control, "id"), Some("name"));
    assert_eq!(value(&control, "aria-describedby"), Some("-"));
    assert_eq!(value(&control, "aria-invalid"), Some("false"));
    assert_eq!(value(&control, "required"), Some("-"));
    assert_eq!(value(&plain.label(), "for"), Some("name"));
    assert_eq!(value(&plain.help(), "id"), Some("name-help"));
    assert_eq!(value(&plain.error(), "id"), Some("name-error"));
    let described = |field: Field| {
        let control = field.control();
        value(&control, "aria-describedby").map(str::to_owned)
    };
    let helped = plain.clone().helped();
    assert_eq!(described(helped.clone()).unwrap(), "name-help");
    assert_eq!(described(plain.clone().wrong(true)).unwrap(), "name-error");
    let both = helped.wrong(true).required();
    assert_eq!(value(&both.control(), "aria-invalid"), Some("true"));
    assert_eq!(value(&both.control(), "required"), Some(""));
    assert_eq!(described(both).unwrap(), "name-error name-help");
}

#[test]
fn a_text_says_its_language_and_its_direction() {
    let arabic = Writing::Known {
        language: "ar".to_owned(),
        direction: Direction::Rtl,
    };
    let attributes = arabic.attributes();
    assert_eq!(value(&attributes, "lang"), Some("ar"));
    assert_eq!(value(&attributes, "dir"), Some("rtl"));
    let unknown = Writing::Unknown.attributes();
    assert_eq!(value(&unknown, "lang"), Some(""));
    assert_eq!(value(&unknown, "dir"), Some("auto"));
}

/// The question to drop, the one to ask and the state to read, of `does`.
fn told(does: Does) -> (Option<u64>, Option<(u64, String)>, Option<&'static str>) {
    (does.drops, does.asks, does.says.map(State::name))
}

#[test]
fn a_text_is_asked_about_once_the_person_pauses() {
    let mut asking = Asking::new(300);
    assert_eq!((asking.state(), asking.due_ms()), (State::Idle, None));
    assert_eq!(told(asking.tick(1_000)), (None, None, None));
    assert_eq!(told(asking.typed("a", 1_000)), (None, None, None));
    assert_eq!(asking.due_ms(), Some(1_300));
    asking.typed("ab", 1_200);
    // The same text again, as a key that changes nothing tells of it.
    asking.typed("ab", 1_400);
    assert_eq!(asking.due_ms(), Some(1_500));
    assert_eq!(asking.state(), State::Waiting);
    assert_eq!(told(asking.tick(1_499)), (None, None, None));
    let asked = Some((1, "ab".to_owned()));
    assert_eq!(told(asking.tick(1_500)), (None, asked, Some("checking")));
    assert_eq!((asking.state(), asking.due_ms()), (State::Checking, None));
    assert_eq!(told(asking.tick(1_600)), (None, None, None));
    assert_eq!(
        told(asking.answered(1, "good")),
        (None, None, Some("checked"))
    );
    assert_eq!(asking.state(), State::Checked);
    assert_eq!(asking.good(), Some(("ab", &"good")));
    assert_eq!(told(asking.answered(1, "late")), (None, None, None));
    assert_eq!(asking.good(), Some(("ab", &"good")));
}

#[test]
fn an_older_question_is_dropped_and_its_answer_passed_over() {
    let mut asking = Asking::new(300);
    asking.typed("a", 0);
    asking.tick(300);
    asking.answered(1, "first");
    asking.typed("ab", 1_000);
    assert_eq!(asking.good(), Some(("a", &"first")));
    let two = Some((2, "ab".to_owned()));
    assert_eq!(told(asking.tick(1_300)), (None, two, Some("checking")));
    assert_eq!(told(asking.typed("abc", 1_400)), (Some(2), None, None));
    assert_eq!(told(asking.answered(2, "second")), (None, None, None));
    assert_eq!(told(asking.failed(2)), (None, None, None));
    assert_eq!(asking.state(), State::Waiting);
    assert_eq!(asking.good(), Some(("a", &"first")));
    // It is being checked still, which was said.
    let three = Some((3, "abc".to_owned()));
    assert_eq!(told(asking.tick(1_700)), (None, three, None));
    assert_eq!(told(asking.failed(3)), (None, None, Some("failed")));
    assert_eq!(asking.state(), State::Failed);
    assert_eq!(asking.good(), Some(("a", &"first")));
    assert_eq!(told(asking.failed(3)), (None, None, None));
    let four = Some((4, "abc".to_owned()));
    assert_eq!(told(asking.again(2_000)), (None, four, Some("checking")));
    let five = Some((5, "abc".to_owned()));
    assert_eq!(told(asking.again(2_100)), (Some(4), five, None));
}

#[test]
fn a_field_that_is_emptied_asks_nothing() {
    let mut asking = Asking::new(10);
    asking.typed("a", 0);
    asking.tick(10);
    asking.answered(1, ());
    asking.typed("b", 20);
    asking.tick(30);
    assert_eq!(told(asking.clear()), (Some(2), None, None));
    assert_eq!((asking.state(), asking.due_ms()), (State::Idle, None));
    assert_eq!(asking.good(), None);
    let empty = Some((3, String::new()));
    assert_eq!(told(asking.again(35)), (None, empty, Some("checking")));
    asking.clear();
    // A number is used once, whatever was cleared since.
    asking.typed("b", 40);
    assert_eq!(asking.due_ms(), Some(50));
    let four = Some((4, "b".to_owned()));
    assert_eq!(told(asking.tick(50)), (None, four, Some("checking")));
    assert_eq!(told(asking.typed("", 60)), (Some(4), None, None));
    assert_eq!(asking.state(), State::Waiting);
}

#[test]
fn an_empty_text_that_is_typed_is_asked_about_too() {
    let mut asking: Asking<()> = Asking::new(10);
    asking.typed("", 0);
    assert_eq!(asking.due_ms(), Some(10));
}

#[test]
fn a_page_that_is_saved_is_left_by_any_way() {
    let mut leaving = Leaving::new();
    for way in Way::ALL {
        assert_eq!(leaving.leave(way), Leave::Go, "{way:?}");
    }
    leaving.changed("title");
    leaving.changed("body");
    leaving.saved("title");
    assert!(leaving.is_unsaved());
    assert_eq!(leaving.leave(Way::Close), Leave::Browser);
    leaving.saved("body");
    assert!(!leaving.is_unsaved());
    assert_eq!(leaving.leave(Way::Close), Leave::Go);
    let names = [
        Leave::Go,
        Leave::Stay {
            back: true,
            ask: true,
        },
        Leave::Browser,
    ]
    .map(Leave::name);
    assert_eq!(names, ["go", "stay", "browser"]);
}

#[test]
fn a_person_is_asked_once_and_goes_the_way_they_were_going() {
    let mut leaving = Leaving::new();
    leaving.changed("body");
    let stay = |back, ask| Leave::Stay { back, ask };
    assert_eq!(leaving.leave(Way::Link), stay(false, true));
    assert_eq!(leaving.leave(Way::Link), stay(false, false));
    assert_eq!(leaving.leave(Way::Back), stay(true, false));
    assert_eq!(leaving.leave(Way::Close), Leave::Browser);
    assert_eq!(leaving.answered(false), None);
    assert!(leaving.is_unsaved());
    assert_eq!(leaving.leave(Way::Back), stay(true, true));
    assert_eq!(leaving.answered(true), Some(Way::Back));
    assert!(!leaving.is_unsaved());
    assert_eq!(leaving.leave(Way::Back), Leave::Go);
    assert_eq!(leaving.answered(true), None);
}

#[test]
fn a_question_ends_as_it_is_answered_or_as_the_person_leaves() {
    let mut leaving = Leaving::new();
    let stay = |ask| Leave::Stay { back: false, ask };
    leaving.changed("body");
    assert_eq!(leaving.leave(Way::Link), stay(true));
    leaving.saved("body");
    // The dialog is still open, and the person goes the way they were going.
    assert_eq!(leaving.answered(true), Some(Way::Link));
    leaving.changed("body");
    assert_eq!(leaving.leave(Way::Link), stay(true));
    leaving.saved("body");
    assert_eq!(leaving.leave(Way::Back), Leave::Go);
    leaving.changed("body");
    assert_eq!(leaving.leave(Way::Link), stay(true));
}

#[test]
fn a_shelf_names_the_prefix_it_keeps_under() {
    let shelf = Shelf::new("editor").unwrap();
    assert_eq!(shelf.prefix(), "editor");
    assert_eq!(Shelf::new("notes-2").unwrap().prefix(), "notes-2");
}
