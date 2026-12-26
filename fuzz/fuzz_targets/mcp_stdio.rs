//! `lunarlight_mcp::stdio::Lines` gives the same lines and the same
//! refusals however an input is cut into chunks, holds no more than its
//! bound, and never stops the process; and a message
//! `lunarlight_mcp::stdio::line` writes is read back as itself.
//!
//! The first byte is the bound of a line, the second where the input is
//! cut, and the rest the input.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_mcp::Limits;
use lunarlight_mcp::stdio::{Lines, line, refused};

/// What an input fed in `chunks` gives: each line, or the kind of its
/// refusal, with the line the input ended in.
fn fed(most: usize, chunks: &[&[u8]]) -> Vec<Result<String, &'static str>> {
    let mut lines = Lines::new(Limits::new().bytes(most));
    let mut read = Vec::new();
    for chunk in chunks {
        read.extend(lines.feed(chunk));
        assert!(lines.held() <= most, "no more is held than a line may be");
    }
    read.extend(lines.finish());
    assert_eq!(lines.held(), 0);
    read.into_iter()
        .map(|read| {
            read.map_err(|error| {
                assert!(!refused(&error).contains('\n'));
                error.kind()
            })
        })
        .collect()
}

fuzz_target!(|data: &[u8]| {
    let [most, cut, input @ ..] = data else {
        return;
    };
    let most = usize::from(*most);
    let whole = fed(most, &[input]);
    let (before, after) = input.split_at(usize::from(*cut).min(input.len()));
    assert_eq!(fed(most, &[before, after]), whole);
    let bytes: Vec<&[u8]> = input.chunks(1).collect();
    assert_eq!(fed(most, &bytes), whole);
    for read in &whole {
        let Ok(message) = read else {
            continue;
        };
        assert!(!message.is_empty() && message.len() <= most && !message.contains('\n'));
        // A carriage return within a line is read, and never written.
        match line(message) {
            Ok(written) => assert_eq!(fed(most, &[written.as_bytes()]), [Ok(message.clone())]),
            Err(error) => assert!(message.contains('\r') && error.kind() == "embedded_newline"),
        }
    }
});
