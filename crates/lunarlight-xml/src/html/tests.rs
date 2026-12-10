//! HTML read through a `Reader`. Every helper here holds the events to
//! covering the text end to end, so each test also shows that nothing is
//! lost.

use std::ops::Range;

use crate::{Element, Error, Event, Kind, Options, Reader};

mod elements;
mod ends;
mod foreign;
mod raw;
mod round;
mod templates;

fn options() -> Options {
    Options::new(128).html()
}

/// Where an event stands in the text.
fn span(event: &Event<'_>) -> Option<Range<usize>> {
    match event {
        Event::Start(element) => Some(element.start_tag()),
        Event::End(range) | Event::Stray(range) => Some(range.clone()),
        Event::Text(text) | Event::CData(text) => Some(text.outer()),
        Event::Comment(markup) | Event::Instruction(markup) | Event::Doctype(markup) => {
            Some(markup.outer())
        }
        Event::Eof => None,
    }
}

/// Every event of `text`, each starting where the one before it ended, the
/// last ending where the text does, and every start ended.
fn events_within(text: &str, options: Options) -> Result<Vec<Event<'_>>, Error> {
    let mut reader = Reader::new(text, options);
    let mut found = Vec::new();
    let mut at = text
        .len()
        .saturating_sub(text.strip_prefix('\u{feff}').unwrap_or(text).len());
    let mut open = 0usize;
    loop {
        let event = reader.read()?;
        if let Some(range) = span(&event) {
            assert_eq!(range.start, at, "{text:?}: {event:?} follows on");
            at = range.end;
        }
        match &event {
            Event::Start(_) => open = open.saturating_add(1),
            Event::End(_) => open = open.saturating_sub(1),
            _ => {}
        }
        assert_eq!(reader.depth(), open, "{text:?}: the depth");
        if event == Event::Eof {
            assert_eq!(at, text.len(), "{text:?}: the events reach the end");
            assert_eq!(open, 0, "{text:?}: every element ends");
            found.push(event);
            return Ok(found);
        }
        found.push(event);
    }
}

fn events(text: &str) -> Vec<Event<'_>> {
    events_within(text, options()).expect("it is read")
}

/// Each event as a mark and what it says or the bytes it stands at: `<`
/// a start tag, `>` an end tag, `>@n` an end implied at byte `n`, `t`
/// text, `c` CDATA, `!` a comment, `d` a document type, `x` a stray tag.
fn steps(text: &str) -> Vec<String> {
    events(text)
        .iter()
        .map(|event| match event {
            Event::Start(element) => format!("<{}", &text[element.start_tag()]),
            Event::End(range) if range.is_empty() => format!(">@{}", range.start),
            Event::End(range) => format!(">{}", &text[range.clone()]),
            Event::Stray(range) => format!("x{}", &text[range.clone()]),
            Event::Text(said) => format!("t{}", said.as_str()),
            Event::CData(said) => format!("c{}", said.as_str()),
            Event::Comment(markup) => format!("!{}", markup.as_str()),
            Event::Instruction(markup) => format!("?{}", markup.as_str()),
            Event::Doctype(markup) => format!("d{}", markup.as_str()),
            Event::Eof => "eof".to_owned(),
        })
        .collect()
}

/// The elements of `text` in the order they start, each as its name and
/// the bytes from its start to its end.
fn outers(text: &str) -> Vec<(String, String)> {
    let mut reader = Reader::new(text, options());
    let mut found = Vec::new();
    loop {
        match reader.read().expect("it is read") {
            Event::Start(element) => {
                let whole = reader.complete(element).expect("it is read");
                collect(text, &whole, &mut found);
            }
            Event::Eof => return found,
            _ => {}
        }
    }
}

fn collect(text: &str, element: &Element<'_>, found: &mut Vec<(String, String)>) {
    found.push((element.name().to_owned(), text[element.outer()].to_owned()));
    for child in element.children() {
        collect(text, child, found);
    }
}

fn refused(text: &str, options: Options) -> (Kind, usize, usize) {
    let error = events_within(text, options).expect_err("it is refused");
    (error.reason(), error.at(), error.line())
}

/// The first element of `text`, read whole.
fn tree(text: &str) -> Element<'_> {
    let mut reader = Reader::new(text, options());
    loop {
        if let Event::Start(element) = reader.read().expect("it is read") {
            return reader.complete(element).expect("it is read");
        }
    }
}

#[test]
fn a_name_html_gives_a_character_is_told_from_one_it_does_not() {
    for name in [
        "amp",
        "AMP",
        "copy",
        "nbsp",
        "lt",
        "notin",
        "CounterClockwiseContourIntegral",
    ] {
        assert!(crate::html::is_reference_name(name), "{name}");
    }
    for name in ["", "Amp", "mystery", "amp;", "&amp", "copyx", "#38", "x26"] {
        assert!(!crate::html::is_reference_name(name), "{name}");
    }
}
