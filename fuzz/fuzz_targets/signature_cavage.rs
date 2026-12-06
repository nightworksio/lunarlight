//! `cavage::Presented::read` answers any `Signature` header with a
//! signature or a refusal, and never stops the process, and so does the
//! reader of the `Digest` header: both are a stranger's.
//!
//! The input is the two headers, apart by a NUL. A signature that is read
//! is held to what the reader promises: it was read within its bounds, it
//! names a key and covers something, its signing string has one line for
//! each name it covers, whatever a covered header holds, and where its
//! header can be written again it reads back as the same signature.

#![no_main]

use jiff::Timestamp;
use libfuzzer_sys::fuzz_target;
use lunarlight_clock::Clock;
use lunarlight_http::Headers;
use lunarlight_signature::cavage::{self, Bounds, Demands, Presented, Request};

/// Bounds a short input reaches.
const TIGHT: Bounds = Bounds {
    most: 96,
    covered: 2,
};

/// A clock that stands at one time.
struct At(Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let (signature, digest) = text.split_once('\0').unwrap_or((&text, ""));
    let headers = Headers::received([
        ("Host", "inbox.example"),
        ("Date", "Fri, 15 Jan 2027 08:00:00 GMT"),
        ("Digest", digest),
        ("Signature", signature),
    ]);
    let request = Request {
        method: "POST",
        target: "https://inbox.example/inbox?page=2",
        headers: &headers,
    };
    for bounds in [Bounds::new(), TIGHT] {
        let read = Presented::read(signature, bounds);
        assert_eq!(Presented::find(&headers, bounds), read);
        match read {
            Ok(shown) => {
                assert!(
                    signature.len() <= bounds.most,
                    "a header past its bound was read"
                );
                held(&shown, &request, bounds);
            }
            Err(why) => drop(why.to_string()),
        }
    }
    for most in [8192, 64] {
        if let Err(why) = cavage::digest::check(digest, signature.as_bytes(), most) {
            assert!(digest.len() <= most || why.kind() == "too_long");
            drop(why.to_string());
        }
    }
});

/// What a signature that was read is held to.
fn held(shown: &Presented, request: &Request<'_>, bounds: Bounds) {
    let input = shown.input();
    assert!(!input.key_id().is_empty());
    assert!(!shown.signature().is_empty());
    assert!(!input.covered().is_empty() && input.covered().len() <= bounds.covered);
    match shown.signing_string(request) {
        Ok(string) => {
            let lines = string.expose().split(|byte| *byte == b'\n').count();
            assert_eq!(lines, input.covered().len());
        }
        Err(why) => drop(why.to_string()),
    }
    for now in [0, 1_800_000_000, i64::MAX] {
        let clock = At(Timestamp::from_second(now).unwrap_or(Timestamp::MAX));
        if let Err(why) = shown.meets(&Demands::new(&["date"]), request, &clock) {
            drop(why.to_string());
        }
    }
    // A key's id that holds what no header may is read and never written.
    let Ok(header) = input.header(shown.signature()) else {
        return;
    };
    let unbounded = Bounds {
        most: usize::MAX,
        ..bounds
    };
    let again = Presented::read(&header, unbounded);
    assert_eq!(again.as_ref(), Ok(shown), "what is written is read back");
}
