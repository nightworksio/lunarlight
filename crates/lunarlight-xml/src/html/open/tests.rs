use super::*;
use crate::{Event, Options, Reader};

/// The names the elements here are opened with: some HTML treats apart,
/// some it does not, one written in two cases, and one too long to fold.
const WRITTEN: &[&str] = &[
    "p",
    "P",
    "b",
    "div",
    "address",
    "li",
    "dd",
    "ol",
    "button",
    "td",
    "tr",
    "table",
    "template",
    "html",
    "body",
    "head",
    "select",
    "colgroup",
    "mi",
    "annotation-xml",
    "foreignObject",
    "title",
    "x",
    "my-element-past-the-longest-name",
];

const SPACES: [Space; 3] = [Space::Html, Space::Svg, Space::Math];

/// Where the innermost element `test` accepts is open, walked back over.
fn walked(elements: &Elements<'_>, test: impl Fn(&Open<'_>) -> bool) -> Option<usize> {
    elements.open.iter().rposition(test)
}

/// What each answer the elements keep is, walked back over them as a
/// search would be, against what they keep.
fn agree(elements: &Elements<'_>, step: usize) {
    let mode = elements
        .open
        .iter()
        .rev()
        .filter(|open| open.space == Space::Html)
        .find_map(|open| Mode::of(open.name))
        .unwrap_or_default();
    assert_eq!(elements.mode(), mode, "step {step}: the mode");
    let html = walked(elements, |open| open.space == Space::Html);
    assert_eq!(elements.html(), html, "step {step}: the innermost HTML");
    let boundary = walked(elements, |open| names::is_boundary(open.name, open.space));
    assert_eq!(elements.boundary(), boundary, "step {step}: the boundary");
    let special = walked(elements, |open| names::is_special(open.name, open.space));
    assert_eq!(elements.special(), special, "step {step}: the special");
    let item = walked(elements, |open| {
        names::is_special(open.name, open.space)
            && !(open.is("address") || open.is("div") || open.is("p"))
    });
    assert_eq!(elements.item(), item, "step {step}: the item's bound");
    for space in SPACES {
        for name in WRITTEN
            .iter()
            .chain(&["Td", "MY-ELEMENT-PAST-THE-LONGEST-NAME", "y"])
        {
            let found = walked(elements, |open| {
                open.space == space && open.written.eq_ignore_ascii_case(name)
            });
            assert_eq!(
                elements.named(space, name),
                found,
                "step {step}: {space:?} {name}"
            );
        }
    }
    for name in ["mi", "title", "x", "P", "y"] {
        // An end tag in SVG or `MathML` looks as far as the nearest HTML
        // element.
        let found = elements
            .open
            .iter()
            .enumerate()
            .rev()
            .take_while(|(_, open)| open.space != Space::Html)
            .find(|(_, open)| open.written.eq_ignore_ascii_case(name))
            .map(|(index, _)| index);
        assert_eq!(elements.foreign(name), found, "step {step}: foreign {name}");
    }
    let any = walked(elements, |open| open.is("dd") || open.is("li"));
    assert_eq!(elements.any_named(&["li", "dd"]), any, "step {step}: any");
}

#[test]
fn what_the_elements_keep_is_what_a_walk_over_them_finds() {
    let mut elements = Elements::default();
    // A fixed sequence, from a linear congruential generator, of elements
    // opened and closed, each answer checked after each step.
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut draw = |below: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(state.wrapping_shr(33))
            .unwrap_or_default()
            .checked_rem(below)
            .unwrap_or_default()
    };
    agree(&elements, 0);
    let mut popped = 0_usize;
    for step in 1..4000 {
        // Half the steps open an element, so the elements grow deep and
        // fall back again more than once.
        if draw(2) == 0 || elements.is_empty() {
            let written = WRITTEN[draw(WRITTEN.len())];
            let space = SPACES[draw(SPACES.len())];
            elements.push(written, Name::of(written), space, false);
        } else {
            let open = elements.pop().expect("an element is open");
            assert_eq!(open.held, 0);
            popped = popped.saturating_add(1);
        }
        agree(&elements, step);
    }
    assert!(popped > 1500, "{popped} closed");
    while elements.pop().is_some() {}
    agree(&elements, 4000);
    assert!(elements.named.is_empty(), "no name is left once all close");
}

#[test]
fn an_element_opened_again_is_found_until_it_closes_and_then_the_one_before() {
    let mut elements = Elements::default();
    elements.push("p", Name::of("p"), Space::Html, false);
    elements.push("b", Name::of("b"), Space::Html, false);
    elements.push("P", Name::of("P"), Space::Html, false);
    assert_eq!(elements.named(Space::Html, "p"), Some(2));
    assert_eq!(elements.named(Space::Svg, "p"), None);
    assert!(elements.pop().is_some());
    assert_eq!(elements.named(Space::Html, "P"), Some(0));
    assert!(elements.pop().is_some());
    assert!(elements.pop().is_some());
    assert_eq!(elements.named(Space::Html, "p"), None);
    assert!(elements.pop().is_none());
    assert_eq!(elements.mode(), Mode::Body);
}

#[test]
fn a_name_is_ordered_without_regard_to_ascii_case() {
    assert_eq!(Folded("TaBle").cmp(&Folded("table")), Ordering::Equal);
    assert_eq!(Folded("a").cmp(&Folded("B")), Ordering::Less);
    assert_eq!(
        Folded("b").partial_cmp(&Folded("A")),
        Some(Ordering::Greater)
    );
    assert_eq!(Folded("\u{e9}"), Folded("\u{e9}"));
    assert_ne!(Folded("\u{e9}"), Folded("\u{c9}"));
}

/// The events of `text` read as HTML as deep as 512, counted by kind:
/// starts, ends and stray tags.
fn counted(text: &str) -> (usize, usize, usize) {
    let mut reader = Reader::new(text, Options::new(512).html());
    let (mut starts, mut ends, mut strays) = (0_usize, 0_usize, 0_usize);
    loop {
        match reader.read().expect("it is read") {
            Event::Start(_) => starts = starts.saturating_add(1),
            Event::End(_) => ends = ends.saturating_add(1),
            Event::Stray(_) => strays = strays.saturating_add(1),
            Event::Eof => return (starts, ends, strays),
            _ => {}
        }
    }
}

#[test]
fn tags_that_end_nothing_under_elements_left_open_cost_no_walk_over_them() {
    // 511 elements left open, none of which bounds a search, and then tags
    // that each ask for an element none of them is: each answer is a
    // lookup, where a walk back over the elements open for each would take
    // hundreds of millions of steps.
    let times: usize = 200_000;
    let mut page = "<b>".repeat(511);
    page.push_str(&"</x><hr></p></div></h2><br>".repeat(times));
    let (starts, ends, strays) = counted(&page);
    assert_eq!(starts, times.saturating_mul(2).saturating_add(511));
    assert_eq!(ends, starts);
    assert_eq!(strays, times.saturating_mul(4));
}
