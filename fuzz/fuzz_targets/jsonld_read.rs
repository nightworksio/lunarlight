//! `lunarlight_jsonld` reads any text as a page, a duration and a JSON
//! text to write without stopping the process, and within its bounds.
//!
//! The first byte of the input chooses options that are the defaults or
//! small; the rest is the text.
//!
//! A page past its bytes holds no block and stops at the bound; any other
//! page read holds blocks in order, each within the page and before
//! where reading stopped, and a block's text is its span's own where
//! nothing in it is read or repaired. Every block not read as JSON is
//! named once, with a refusal within its text, and every node is of a
//! block that was read, no deeper than the options allow, and is each of
//! its types.
//!
//! A duration read is no longer than the most, and writes as a text that
//! reads back as itself. A JSON text written into a script holds no `<`
//! and no `&`, is JSON still, and is found again as the one block of its
//! element, whose text says what the JSON given says.

#![no_main]

use std::collections::HashSet;

use libfuzzer_sys::fuzz_target;
use lunarlight_json::{Integers, Limits as JsonLimits, Options as Json, parse};
use lunarlight_jsonld::{
    Limits, MOST_SECONDS, Options, TYPE, read, read_duration, script, script_text, write_duration,
};

fn page(html: &str, options: &Options) {
    let page = read(html, options);
    let limits = options.read_within();
    let end = page.stop().map_or(html.len(), |stop| {
        if stop.kind() == "too_large" {
            assert!(html.len() > limits.most_page_bytes() && page.blocks().is_empty());
            assert_eq!(stop.at(), limits.most_page_bytes());
        } else {
            assert!(matches!(stop.kind(), "too_deep" | "syntax"), "{stop:?}");
            assert!(stop.at() <= html.len());
        }
        stop.at()
    });
    let mut after = 0;
    for block in page.blocks() {
        let span = block.span();
        assert!(after <= span.start && span.start <= span.end && span.end <= end);
        after = span.end;
        let raw = html.get(span).expect("a block's span is on characters");
        if !raw.contains(['&', '\r', '\n', '\t']) {
            assert_eq!(block.text(), raw);
        }
    }
    let data = page.data();
    let mut skipped = HashSet::new();
    for (index, error) in data.skipped() {
        let block = page.blocks().get(index).expect("a skipped block is one");
        assert!(error.at() <= block.text().len());
        assert!(data.document(index).is_none());
        assert!(skipped.insert(index));
    }
    let mut last = 0;
    for node in data.nodes() {
        assert!(node.block() >= last && !skipped.contains(&node.block()));
        last = node.block();
        assert!(node.depth() <= limits.most_depth());
        for name in node.types() {
            // A name that is itself an IRI may be read again as a shorter
            // one, so only a name with no scheme is held to its own match.
            if !name.contains(':') {
                assert!(node.is(name), "{name}");
            }
        }
    }
}

fn duration(text: &str) {
    if let Ok(read) = read_duration(text) {
        assert!(read.as_secs() <= MOST_SECONDS);
        let written = write_duration(read);
        assert!(written.starts_with("PT"));
        assert_eq!(read_duration(&written), Ok(read), "{written}");
    }
}

fn written(json: &str, limits: JsonLimits) {
    let (Ok(text), Ok(element)) = (script_text(json, limits), script(json, limits)) else {
        assert!(script_text(json, limits).is_err() && script(json, limits).is_err());
        return;
    };
    assert!(!text.contains(['<', '&']));
    assert!(
        parse(&text, &Json::new().limits(JsonLimits::new())).is_ok(),
        "{text}"
    );
    let open = format!("<script type=\"{TYPE}\">");
    assert_eq!(element, format!("{open}{text}</script>"));
    let page = read(&element, &Options::new());
    assert!(page.stop().is_none());
    let [block] = page.blocks() else {
        panic!("{element} holds one block");
    };
    let start = open.len();
    assert_eq!(block.span(), start..start + text.len());
    let said = |json: &str| {
        parse(json, &Json::new().limits(JsonLimits::new()))
            .and_then(|document| document.canonical(Integers::Rounded))
            .map_err(|error| error.kind())
    };
    assert_eq!(said(block.text()), said(json), "{element}");
}

fuzz_target!(|data: &[u8]| {
    let Some((&choices, bytes)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    let options = if choices & 1 != 0 {
        Options::new().limits(
            Limits::new()
                .page_bytes(4096)
                .html_depth(4)
                .depth(1)
                .json(JsonLimits::new().bytes(256).depth(4)),
        )
    } else {
        Options::new()
    };
    page(text, &options);
    duration(text);
    written(text, options.read_within().json_limits());
});
