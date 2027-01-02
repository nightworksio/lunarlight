//! `lunarlight_xml::Reader` never stops the process, with any of its
//! options, in XML and in HTML, and keeps what it promises of each event.
//!
//! The first byte of the input chooses the options, as `xml_check` says;
//! the second chooses the element a second reader reads whole with
//! `Reader::complete`. The rest is the text.
//!
//! The events lie end to end from the byte order mark to the end of the
//! text, every part of each where it says, and there are at most two for
//! each byte. Elements open and close in pairs, never deeper than the
//! options allow, and the reader says how many are open. Flat HTML gives
//! an element that would nest past the depth inside the deepest, one
//! deeper: it holds nothing but its raw text, and ends straight after. The end is given
//! again when reading on, and so is an error, which is held to
//! `xml_check::refused` and stands where the reader had come to.
//!
//! XML refused for its depth is read on past what nests too deep, and no
//! other text is.
//!
//! The reader and `parse` agree: a document one reads whole the other does,
//! with the same root, and what one refuses the other refuses as well. An
//! element read whole is the one its events say, from its start tag to its
//! end, and the reader goes on after it with the event after its end.

#![no_main]

#[path = "xml_check.rs"]
mod check;

use std::ops::Range;

use libfuzzer_sys::fuzz_target;
use lunarlight_xml::{Event, Kind, Reader, parse};

fuzz_target!(|data: &[u8]| {
    let [choice, pick, rest @ ..] = data else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let chosen = check::chosen(*choice);
    let mut reader = Reader::new(text, chosen.options);
    let mut events = Vec::new();
    // For each start, in order, where its end is among the events.
    let mut ends: Vec<Option<usize>> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    // Flat HTML gives an element past the depth inside the deepest, one
    // deeper than the depth, and it holds nothing but its raw text.
    let deepest = chosen.depth + usize::from(chosen.html && chosen.flat);
    // Where among the events the element past the depth that is open starts.
    let mut past: Option<usize> = None;
    let mut at = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let failed = loop {
        let event = match reader.read() {
            Ok(event) => event,
            Err(error) => break Some(error),
        };
        assert!(
            events.len() <= 2 * text.len() + 2,
            "{} events",
            events.len()
        );
        if let Some(start) = past {
            // An element past the depth gives its raw text, if any, and ends.
            let held = events.len() == start + 1 && matches!(event, Event::Text(_));
            assert!(
                held || matches!(event, Event::End(_)),
                "{event:?} in an element past the depth"
            );
        }
        if let Some(span) = span(&event) {
            assert_eq!(span.start, at, "{event:?} does not follow {at}");
            check::inside(text, &span, &(0..text.len()));
            at = span.end;
        }
        match &event {
            Event::Start(element) => {
                check::element(text, element);
                assert!(element.end_tag().is_none() && element.content().is_empty());
                open.push(ends.len());
                ends.push(None);
                assert!(open.len() <= deepest, "{} open", open.len());
                if open.len() > chosen.depth {
                    past = Some(events.len());
                }
            }
            Event::End(_) => {
                let start = open.pop().expect("an end closes an open element");
                ends[start] = Some(events.len());
                past = None;
            }
            Event::Text(part) | Event::CData(part) => check::text_part(text, part),
            Event::Comment(part) | Event::Instruction(part) | Event::Doctype(part) => {
                check::markup(text, part);
            }
            Event::Stray(_) => assert!(chosen.html, "XML has no stray tag"),
            Event::Eof => {}
        }
        assert_eq!(reader.depth(), open.len());
        let ended = event == Event::Eof;
        events.push(event);
        if ended {
            assert!(open.is_empty());
            assert_eq!(at, text.len());
            assert_eq!(reader.read(), Ok(Event::Eof));
            break None;
        }
    };
    if let Some(error) = failed {
        check::refused(text, &error, &chosen);
        assert!(
            !chosen.html
                || matches!(
                    error.reason(),
                    Kind::Syntax | Kind::TooDeep { .. } | Kind::TooLong { .. }
                ),
            "{error:?}"
        );
        assert!(error.at() >= at, "{error:?} is before {at}");
        assert_eq!(reader.read(), Err(error));
        passed_over(reader, &error, chosen.html);
    }

    // `parse` reads the same events, and refuses beside them a document
    // without one element at its top.
    let whole = parse(text, chosen.options);
    match (&whole, failed) {
        (Ok(_), Some(error)) => panic!("parse reads what the reader refuses: {error:?}"),
        (Err(theirs), Some(ours)) => assert!(
            *theirs == ours
                || (matches!(theirs.reason(), Kind::NoRoot | Kind::SecondRoot)
                    && theirs.at() <= ours.at()),
            "{theirs:?} where the reader says {ours:?}"
        ),
        (Err(theirs), None) => assert!(
            matches!(theirs.reason(), Kind::NoRoot | Kind::SecondRoot),
            "{theirs:?} where the reader reads it all"
        ),
        (Ok(_), None) => {}
    }

    // A second reader reads one element whole.
    if ends.is_empty() {
        return;
    }
    let wanted = usize::from(*pick) % ends.len();
    let mut again = Reader::new(text, chosen.options);
    let mut index = 0;
    let mut starts = 0;
    let element = loop {
        let event = again.read().expect("the reader reads as it did");
        assert_eq!(event, events[index]);
        if let Event::Start(element) = event {
            if starts == wanted {
                break element;
            }
            starts += 1;
        }
        index += 1;
    };
    let tag = element.start_tag();
    let completed = again.complete(element);
    let Some(end) = ends[wanted] else {
        assert_eq!(
            completed,
            Err(failed.expect("an element is left open only by an error"))
        );
        return;
    };
    let tree = completed.expect("an element that ends reads whole");
    let Event::End(closed) = &events[end] else {
        panic!("{:?} is no end", events[end]);
    };
    assert_eq!(tree.outer(), tag.start..closed.end);
    if tree.is_self_closing() || tree.is_void() {
        assert_eq!(tree.end_tag(), None);
    } else {
        assert_eq!(tree.end_tag(), Some(closed.clone()));
    }
    check::tree(text, &tree, chosen.html);
    if let (Ok(document), 0) = (&whole, wanted) {
        assert_eq!(&tree, document.root());
    }
    match events.get(end + 1) {
        Some(next) => assert_eq!(again.read().as_ref(), Ok(next)),
        None => assert_eq!(
            again.read(),
            Err(failed.expect("the events stopped at an error"))
        ),
    }
});

/// Where an event is in the text. The end has no place.
fn span(event: &Event<'_>) -> Option<Range<usize>> {
    match event {
        Event::Start(element) => Some(element.start_tag()),
        Event::End(range) | Event::Stray(range) => Some(range.clone()),
        Event::Text(part) | Event::CData(part) => Some(part.outer()),
        Event::Comment(part) | Event::Instruction(part) | Event::Doctype(part) => {
            Some(part.outer())
        }
        Event::Eof => None,
    }
}

/// A reader that stopped at `error` goes on past the root element where it
/// was of the depth, in XML alone.
fn passed_over(mut reader: Reader<'_>, error: &lunarlight_xml::Error, html: bool) {
    let deep = !html && matches!(error.reason(), Kind::TooDeep { .. });
    match reader.pass_over(0) {
        Ok(()) => {
            assert!(deep, "{error:?}");
            assert_eq!(reader.depth(), 0);
        }
        Err(past) => {
            assert!(deep || past == *error, "{past:?} past {error:?}");
            assert!(!deep || !matches!(past.reason(), Kind::TooDeep { .. }));
            assert_eq!(reader.read(), Err(past));
        }
    }
}
