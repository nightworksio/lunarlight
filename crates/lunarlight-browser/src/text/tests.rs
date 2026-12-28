use lunarlight_textmark::mark;
use serde_json::{Value as Json, json};

use super::*;

/// The marker before a text named `name`.
fn marker(name: &str) -> String {
    let both = mark("", name).unwrap();
    let last = both.rfind('\u{200C}').unwrap();
    both[..last].to_owned()
}

/// `items` read as what a page 1000 by 800 answered with, 4 at most, 10
/// pixels around each.
fn all(items: &[Json]) -> Result<(Vec<Text>, PassedOver), Reason> {
    let wrote = json!({ "texts": items, "frames": 2 }).to_string();
    found(&wrote, (1000, 800), 4, 10, Limits::default())
}

fn rect(x: i64, y: i64, width: u64, height: u64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn a_text_is_its_name_its_place_and_where_it_is() {
    let item = json!([marker("a b/é"), "aria-label", 20, 30, 40, 50, true, false]);
    let (texts, passed) = all(&[item]).unwrap();
    let [text] = texts.as_slice() else {
        panic!("{texts:?}")
    };
    assert_eq!((text.name(), text.place()), ("a b/é", Place::AriaLabel));
    assert_eq!(text.rect(), rect(20, 30, 40, 50));
    assert_eq!(text.around(), rect(10, 20, 60, 70));
    assert!(!text.is_whole());
    assert_eq!(text.shot(), Ok(&[][..]));
    assert_eq!(
        format!("{text:?}"),
        "Text { name: \"a b/é\", place: AriaLabel, rect: Rect { x: 20, y: 30, width: 40, height: 50 }, \
         whole: false, skipped: None, png: 0 bytes, .. }"
    );
    assert_eq!(
        (passed.frames, passed.closed_roots, passed.unreadable),
        (2, None, 0)
    );
    let places = Place::ALL.map(Place::name);
    assert_eq!(
        places,
        ["text", "placeholder", "title", "aria-label", "alt", "value"]
    );
}

#[test]
fn what_is_around_a_text_ends_where_the_page_does() {
    let at = |x: i64, y: i64, wide: u64, high: u64| {
        let item = json!([marker("a"), "text", x, y, wide, high, true, true]);
        let (texts, _) = all(&[item]).unwrap();
        (texts[0].rect(), texts[0].around(), texts[0].shot().err())
    };
    assert_eq!(at(3, 4, 5, 6), (rect(3, 4, 5, 6), rect(0, 0, 18, 20), None));
    assert_eq!(
        at(990, 795, 20, 20),
        (rect(990, 795, 10, 5), rect(980, 785, 20, 15), None)
    );
    let off = rect(0, 900, 5, 5);
    assert_eq!(at(0, 900, 5, 5), (off, off, Some(Skipped::OffPage)));
    let none = rect(1, 1, 0, 5);
    assert_eq!(at(1, 1, 0, 5), (none, none, Some(Skipped::ZeroSize)));
}

#[test]
fn a_text_nobody_sees_is_kept_and_not_shot() {
    for (x, wide) in [(1, 5), (1, 0), (5000, 5)] {
        let item = json!([marker("a"), "text", x, 1, wide, 5, false, true]);
        let (texts, _) = all(&[item]).unwrap();
        assert_eq!(texts[0].shot(), Err(Skipped::Hidden));
        assert_eq!(texts[0].around(), texts[0].rect());
    }
}

#[test]
fn a_marker_that_names_nothing_is_counted() {
    let broken = marker("abc").replace('\u{E0062}', "");
    let one = |marker: &str| json!([marker, "text", 1, 1, 5, 5, true, true]);
    let (texts, passed) = all(&[one(&broken), one(&marker("b")), one("")]).unwrap();
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0].name(), "b");
    assert_eq!(passed.unreadable, 2);
}

#[test]
fn what_the_page_answers_is_held_to_what_the_function_writes() {
    let good = json!([marker("a"), "text", 1, 1, 5, 5, true, true]);
    assert!(all(&vec![good.clone(); 4]).is_ok());
    assert_eq!(all(&vec![good.clone(); 5]).unwrap_err(), Reason::TooMany);
    let with = |at: usize, value: Json| {
        let mut item = good.clone();
        item[at] = value;
        all(&[item]).unwrap_err()
    };
    for (at, value) in [
        (0, json!(1)),
        (1, json!("href")),
        (1, json!(null)),
        (2, json!("1")),
        (4, json!(-5)),
        (6, json!(1)),
        (7, json!(null)),
    ] {
        assert_eq!(with(at, value), Reason::BadMeasure, "{at}");
    }
    assert_eq!(with(3, json!(1_u64 << 25)), Reason::BadRect);
    let mut long = good.as_array().unwrap().clone();
    long.push(json!(1));
    let short = long[..7].to_vec();
    for item in [json!(long), json!(short), json!("a")] {
        assert_eq!(all(&[item]).unwrap_err(), Reason::BadMeasure);
    }
    let read = |text: &str| found(text, (10, 10), 4, 0, Limits::default());
    for wrong in [
        "no json",
        "{}",
        r#"{"texts":[]}"#,
        r#"{"frames":1}"#,
        r#"{"texts":[],"frames":-1}"#,
    ] {
        assert_eq!(read(wrong).unwrap_err(), Reason::BadMeasure, "{wrong}");
    }
}
