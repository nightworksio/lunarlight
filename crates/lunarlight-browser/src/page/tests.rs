use lunarlight_encoding::encode_base64;

use super::*;
use crate::plan::Plan;

fn read(text: &str, most: usize) -> Result<Page, Reason> {
    let plan = Plan::new(["https://a.example/x?token=t-1"]).unwrap();
    measured(3, &plan.urls()[0], text, most, Limits::default())
}

fn page(elements: &str) -> Page {
    read(
        &format!(r#"{{"width":1280,"height":800,"elements":[{elements}]}}"#),
        64,
    )
    .unwrap()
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
fn a_capture_is_strict_base64_of_bytes_that_begin_as_a_png_does() {
    let mut bytes = SIGNATURE.to_vec();
    assert_eq!(png(&encode_base64(&bytes)), Some(bytes.clone()));
    bytes.push(7);
    assert_eq!(png(&encode_base64(&bytes)), Some(bytes.clone()));
    assert_eq!(png(&encode_base64(&bytes[..7])), None);
    assert_eq!(png(&encode_base64(&bytes[1..])), None);
    assert_eq!(png(&format!("{}\n", encode_base64(&bytes))), None);
    assert_eq!(png(""), None);
    assert_eq!(png("not base64"), None);
}

#[test]
fn a_page_is_as_large_as_it_says_up_to_what_a_capture_holds() {
    let small = page("");
    assert_eq!(
        (
            small.index(),
            small.width(),
            small.height(),
            small.truncated()
        ),
        (3, 1280, 800, false)
    );
    assert_eq!(small.url().as_str(), "https://a.example/x?token=t-1");
    assert_eq!(small.whole(), rect(0, 0, 1280, 800));
    assert_eq!(small.png(), b"");
    assert_eq!(small.elements().len(), 0);
    let sized = |width: u64, height: u64| {
        let text = format!(r#"{{"width":{width},"height":{height},"elements":[]}}"#);
        read(&text, 0).map(|page| (page.width(), page.height(), page.truncated()))
    };
    let side = u64::from(MOST_SIDE);
    assert_eq!(sized(side, side), Ok((MOST_SIDE, MOST_SIDE, false)));
    assert_eq!(sized(side + 1, 1), Ok((MOST_SIDE, 1, true)));
    assert_eq!(sized(1, side + 1), Ok((1, MOST_SIDE, true)));
    assert_eq!(sized(MOST_COORDINATE, 1), Ok((MOST_SIDE, 1, true)));
    assert_eq!(sized(MOST_COORDINATE + 1, 1), Err(Reason::BadRect));
    assert_eq!(sized(1, MOST_COORDINATE + 1), Err(Reason::BadRect));
    assert_eq!(sized(0, 1), Err(Reason::BadMeasure));
    assert_eq!(sized(1, 0), Err(Reason::BadMeasure));
}

#[test]
fn an_element_is_cut_to_the_page_or_kept_with_why_it_is_not_shot() {
    let page = page(concat!(
        r#"["in",10,20,30,40],["zero-wide",10,20,0,40],["zero-high",10,20,30,0],"#,
        r#"["left",-30,0,30,10],["above",0,-10,30,10],["right",1280,0,1,1],["below",0,800,1,1],"#,
        r#"["cut",-5,-6,10,10],["over",1275,795,10,10]"#
    ));
    let read: Vec<_> = page
        .elements()
        .iter()
        .map(|element| (element.name(), element.rect(), element.shot()))
        .collect();
    let shot: Result<&[u8], Skipped> = Ok(b"");
    assert_eq!(
        read,
        [
            ("in", rect(10, 20, 30, 40), shot),
            ("zero-wide", rect(10, 20, 0, 40), Err(Skipped::ZeroSize)),
            ("zero-high", rect(10, 20, 30, 0), Err(Skipped::ZeroSize)),
            ("left", rect(-30, 0, 30, 10), Err(Skipped::OffPage)),
            ("above", rect(0, -10, 30, 10), Err(Skipped::OffPage)),
            ("right", rect(1280, 0, 1, 1), Err(Skipped::OffPage)),
            ("below", rect(0, 800, 1, 1), Err(Skipped::OffPage)),
            ("cut", rect(0, 0, 5, 4), shot),
            ("over", rect(1275, 795, 5, 5), shot),
        ]
    );
    assert_eq!(page.next(0), Some((0, rect(10, 20, 30, 40))));
    assert_eq!(page.next(1), Some((7, rect(0, 0, 5, 4))));
    assert_eq!(page.next(8), Some((8, rect(1275, 795, 5, 5))));
    assert_eq!(page.next(9), None);
    assert_eq!(
        Skipped::ALL.map(Skipped::name),
        ["zero_size", "off_page", "hidden"]
    );
}

#[test]
fn a_shot_is_kept_by_its_element_and_shown_by_its_length() {
    let mut page = page(r#"["a",0,0,1,1]"#);
    page.shoot(None, vec![1, 2, 3]);
    page.shoot(Some(0), vec![4]);
    // The page has no second element, so this is nobody's.
    page.shoot(Some(1), vec![5, 6]);
    assert_eq!(page.png(), [1, 2, 3]);
    assert_eq!(page.elements()[0].shot(), Ok([4].as_slice()));
    let debug = format!("{page:?}");
    assert_eq!(
        debug,
        concat!(
            "Page { index: 3, url: Address(https://a.example/x), width: 1280, height: 800, ",
            "truncated: false, png: 3 bytes, elements: [Element { name: \"a\", ",
            "rect: Rect { x: 0, y: 0, width: 1, height: 1 }, skipped: None, png: 1 bytes }], texts: [], passed_over: None }"
        )
    );
}

#[test]
fn what_a_page_wrote_is_held_to_what_the_function_writes() {
    let elements = |elements: &str| {
        read(
            &format!(r#"{{"width":1280,"height":800,"elements":{elements}}}"#),
            2,
        )
        .err()
    };
    let far = MOST_COORDINATE + 1;
    let cases = [
        ("7".to_owned(), Reason::BadMeasure),
        ("[7]".to_owned(), Reason::BadMeasure),
        (r#"[["a",0,0,1]]"#.to_owned(), Reason::BadMeasure),
        (r#"[["a",0,0,1,1,1]]"#.to_owned(), Reason::BadMeasure),
        ("[[1,0,0,1,1]]".to_owned(), Reason::BadMeasure),
        (r#"[["a",0.5,0,1,1]]"#.to_owned(), Reason::BadMeasure),
        (r#"[["a",0,0,-1,1]]"#.to_owned(), Reason::BadMeasure),
        (r#"[["a",0,0,1,-1]]"#.to_owned(), Reason::BadMeasure),
        (r#"[["a",0,"0",1,1]]"#.to_owned(), Reason::BadMeasure),
        (r#"[["a/b",0,0,1,1]]"#.to_owned(), Reason::BadName),
        (
            r#"[["a",0,0,1,1],["a",5,5,1,1]]"#.to_owned(),
            Reason::DuplicateName,
        ),
        (
            r#"[["a",0,0,1,1],["b",0,0,1,1],["c",0,0,1,1]]"#.to_owned(),
            Reason::TooMany,
        ),
        (format!(r#"[["a",{far},0,1,1]]"#), Reason::BadRect),
        (format!(r#"[["a",0,-{far},1,1]]"#), Reason::BadRect),
        (format!(r#"[["a",0,0,{far},1]]"#), Reason::BadRect),
        (format!(r#"[["a",0,0,1,{far}]]"#), Reason::BadRect),
        (
            r#"[["a",0,0,1,99999999999999999999]]"#.to_owned(),
            Reason::BadRect,
        ),
    ];
    for (text, reason) in cases {
        assert_eq!(elements(&text), Some(reason), "{text}");
    }
    assert_eq!(elements(r#"[["a",0,0,1,1],["b",-0,0,1,1]]"#), None);
    let bound = MOST_COORDINATE;
    assert_eq!(
        elements(&format!(r#"[["a",-{bound},{bound},{bound},{bound}]]"#)),
        None
    );
    for text in [
        "",
        "[]",
        "{",
        r#"{"width":1,"height":1}"#,
        r#"{"height":1,"elements":[]}"#,
    ] {
        assert_eq!(read(text, 2).err(), Some(Reason::BadMeasure), "{text}");
    }
}
