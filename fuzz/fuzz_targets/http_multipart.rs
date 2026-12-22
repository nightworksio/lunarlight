//! `lunarlight_http::multipart::Multipart::read` reads any bytes as a form
//! in parts without stopping the process, within its limits, and refuses at
//! a byte of the body.
//!
//! What it reads has at most as many parts as the limits read, each with a
//! name and content within them, headers whose names are tokens in lower
//! case, and content that is the bytes of the body between its headers and
//! the line of the boundary after it, so no part holds that line. A file's
//! name it calls safe holds no separator and no control character. A body
//! it refuses is refused at a byte no further than its end, in a part no
//! further than the limits read, and the message is made of the fault and
//! the place alone, so it never repeats the body.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::is_token;
use lunarlight_http::multipart::{Boundary, Limits, Multipart};

/// The line that parts the parts of every body the target reads.
const DELIMITER: &[u8] = b"\r\n--b";

fuzz_target!(|data: &[u8]| {
    let Some(boundary) = Boundary::new("b") else {
        return;
    };
    // Bounds a short input reaches, so that each refusal is found.
    let limits = Limits::new()
        .bytes(4096)
        .parts(4)
        .header_bytes(128)
        .part_bytes(256)
        .name_bytes(16);
    let form = match Multipart::read(data, &boundary, limits) {
        Ok(form) => form,
        Err(refused) => {
            assert!(refused.at() <= data.len(), "{refused}");
            assert!(
                refused
                    .part()
                    .is_none_or(|part| part <= limits.most_parts())
            );
            let place = match refused.part() {
                Some(part) => format!(" of the body, in part {part}"),
                None => " of the body".to_owned(),
            };
            let made = format!("{}, at byte {}{place}", refused.reason(), refused.at());
            assert_eq!(refused.to_string(), made, "the body is shown");
            return;
        }
    };
    assert!(data.len() <= limits.most_bytes());
    assert!(form.parts().len() <= limits.most_parts());
    let mut before = 0;
    for part in form.parts() {
        assert!(part.name().len() <= limits.most_name_bytes());
        assert!(part.content().len() <= limits.most_part_bytes());
        assert!(part.at() >= before && part.at() <= data.len());
        before = part.at();
        let holds_delimiter = part
            .content()
            .windows(DELIMITER.len())
            .any(|window| window == DELIMITER);
        assert!(!holds_delimiter, "a part holds the line that ends it");
        let mut header_bytes = 0;
        for (name, value) in part.headers() {
            assert!(is_token(name), "{name:?}");
            assert_eq!(name, name.to_ascii_lowercase());
            assert_eq!(value, value.trim_matches([' ', '\t']));
            header_bytes += name.len() + value.len();
        }
        assert!(header_bytes <= limits.most_header_bytes());
        // The content is where the body holds it: after the headers, and
        // before the line of the boundary.
        let from = data.get(part.at()..).unwrap_or_default();
        let held = from
            .windows(part.content().len().max(1))
            .any(|window| window == part.content());
        assert!(part.content().is_empty() || held);
        if let Some(safe) = part.safe_name() {
            assert_eq!(Some(safe), part.file_name());
            assert!(!safe.contains(['/', '\\']) && !safe.contains(char::is_control));
            assert!(safe.chars().any(|c| c != '.'));
        }
        assert_eq!(part.text(), std::str::from_utf8(part.content()).ok());
    }
    for part in form.parts() {
        let named = form.all(part.name()).count();
        assert_eq!(form.get(part.name()).is_ok(), named == 1);
    }
    assert_eq!(form.repeated().is_some(), {
        let names: Vec<&str> = form.parts().iter().map(|part| part.name()).collect();
        names
            .iter()
            .enumerate()
            .any(|(at, name)| names[at + 1..].contains(name))
    });
});
