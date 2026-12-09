//! `lunarlight_http::HostName::new` reads any text without stopping the
//! process, and answers every one as the grammar says.
//!
//! A name it accepts is kept as written, is within its bounds, has labels of
//! letters, digits and hyphens with none at an edge, reads again as the same
//! name in its folded form and in upper case, and is read by a URL parser as
//! the same name in lower case, unless it holds an A-label, which a URL
//! parser decodes and may refuse. A text it refuses is refused at a byte of
//! it, the fault is there, and the message is made of the fault and the place
//! alone, so it never repeats the text. Any text that is answered as a
//! special-use or a customary name is that name, or ends in a dot and it,
//! without regard to case and the root's dot, and a name answers as its text
//! does.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::HostName;
use lunarlight_http::host::{Fault, MOST_BYTES, MOST_LABEL_BYTES, customary, special_use};
use url::Host;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let folded = text.strip_suffix('.').unwrap_or(text).to_ascii_lowercase();
    for listed in [special_use(text), customary(text)].into_iter().flatten() {
        let under = folded.strip_suffix(listed);
        assert!(
            under.is_some_and(|rest| rest.is_empty() || rest.ends_with('.')),
            "{text:?} under {listed}"
        );
    }
    if let Ok(name) = HostName::new(text) {
        assert_eq!(
            (name.special_use(), name.customary()),
            (special_use(text), customary(text))
        );
    }
    match HostName::new(text) {
        Ok(name) => accepted(text, &name),
        Err(refused) => {
            let at = refused.at();
            let unrooted = text.strip_suffix('.').unwrap_or(text);
            assert!(at <= unrooted.len().max(MOST_BYTES), "{at}");
            let byte = text.as_bytes().get(at).copied();
            match refused.reason() {
                Fault::Empty => assert!(unrooted.is_empty()),
                Fault::TooLong => assert!(unrooted.len() > MOST_BYTES),
                Fault::Character => {
                    assert!(byte.is_some_and(|byte| !ldh(byte) && byte != b'.'));
                }
                Fault::Hyphen => assert_eq!(byte, Some(b'-')),
                Fault::EmptyLabel => {
                    let before = at.checked_sub(1).and_then(|at| text.as_bytes().get(at));
                    assert!(at == 0 || before == Some(&b'.'));
                    assert!(matches!(byte, None | Some(b'.')));
                }
                Fault::LabelTooLong => assert!(at >= MOST_LABEL_BYTES),
                Fault::Numeric => {
                    let last = unrooted.get(at..).unwrap_or_default();
                    assert!(!last.is_empty() && !last.contains('.'));
                }
                _ => {}
            }
            // The message is made of the fault and the place alone, so it
            // holds no byte of the text. A text that is itself a message
            // is still in it, which is no repeat.
            let said = refused.to_string();
            let made = format!("{}, at byte {at}", refused.reason());
            assert_eq!(said, made, "the text is shown");
        }
    }
});

/// Whether `byte` is a letter, a digit or a hyphen.
fn ldh(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-'
}

/// Every promise a name `text` was read as keeps.
fn accepted(text: &str, name: &HostName) {
    assert_eq!(name.as_str(), text);
    assert_eq!(name.to_string(), text);
    assert_eq!(name.is_rooted(), text.ends_with('.'));
    let unrooted = text.strip_suffix('.').unwrap_or(text);
    assert!(!unrooted.is_empty() && unrooted.len() <= MOST_BYTES);
    let labels: Vec<&str> = name.labels().collect();
    assert_eq!(labels.join("."), unrooted);
    for label in &labels {
        assert!((1..=MOST_LABEL_BYTES).contains(&label.len()), "{label:?}");
        assert!(label.bytes().all(ldh), "{label:?}");
        assert!(
            !label.starts_with('-') && !label.ends_with('-'),
            "{label:?}"
        );
    }

    let folded = name.folded();
    assert_eq!(folded, unrooted.to_ascii_lowercase());
    assert_eq!(HostName::new(&folded).as_ref(), Ok(name));
    assert_eq!(HostName::new(&text.to_ascii_uppercase()).as_ref(), Ok(name));

    let encoded = labels
        .iter()
        .any(|label| label.to_ascii_lowercase().starts_with("xn--"));
    if !encoded {
        assert_eq!(
            Host::parse(text),
            Ok(Host::Domain(text.to_ascii_lowercase())),
            "{text:?}"
        );
    }
}
