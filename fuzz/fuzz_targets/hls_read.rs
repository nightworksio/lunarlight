//! `lunarlight_hls::read` never stops the process, every place an error
//! gives is within the text, and what it gives keeps its promises: every
//! address is where it says, in the order of the text; a rewrite that
//! replaces nothing gives the text back byte for byte; and a rewrite that
//! replaces every address reads back as the same playlist with those
//! addresses in their places.
//!
//! The first byte chooses whether the playlist has an address to resolve
//! against and read `QUERYPARAM` from, and variables to import, so each
//! way is explored.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_hls::{Limits, Options, Variables, read};

fuzz_target!(|data: &[u8]| {
    let Some((choice, bytes)) = data.split_first() else {
        return;
    };
    let limits = Limits::default()
        .bytes(64 * 1024)
        .lines(4096)
        .expanded(64 * 1024);
    let mut options = Options::new().limits(limits);
    if choice & 1 == 1 {
        options = options
            .address("https://user:pass@origin.example/a/b/main.m3u8?token=hush&v=%7B%24a%7D");
    }
    if choice & 2 == 2 {
        let imported = Variables::new()
            .with("a", "x/")
            .and_then(|variables| variables.with("token", ""))
            .expect("the variables are well formed");
        options = options.imported(imported);
    }
    let playlist = match read(bytes, &options) {
        Ok(playlist) => playlist,
        Err(error) => {
            assert!(error.at() <= bytes.len(), "{error:?}");
            assert!(error.line() >= 1, "{error:?}");
            return;
        }
    };
    let text = playlist.text();
    let mut end = 0;
    for address in playlist.addresses() {
        let span = address.span();
        assert!(span.start >= end && span.start < span.end, "{address:?}");
        assert!(text.get(span.clone()).is_some(), "{address:?}");
        assert!(!address.reference().is_empty());
        end = span.end;
    }
    assert_eq!(playlist.rewrite(|_| None).as_deref(), Ok(text));
    let Ok(written) = playlist.rewrite(|_| Some("x".to_owned())) else {
        return;
    };
    let again = read(written.as_bytes(), &options).expect("a rewrite reads back");
    assert_eq!(again.addresses().len(), playlist.addresses().len());
    for (before, after) in playlist.addresses().iter().zip(again.addresses()) {
        assert_eq!(&written[after.span()], "x");
        assert_eq!(after.role(), before.role());
        assert_eq!(after.line(), before.line());
    }
    assert_eq!(again.tags().len(), playlist.tags().len());
    let reasons = |skipped: &[lunarlight_hls::Skipped]| {
        skipped
            .iter()
            .map(|skipped| (skipped.line(), skipped.reason()))
            .collect::<Vec<_>>()
    };
    assert_eq!(reasons(again.skipped()), reasons(playlist.skipped()));
    assert_eq!(again.kind(), playlist.kind());
});
