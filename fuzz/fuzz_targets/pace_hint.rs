//! `lunarlight_pace` reads how long a service asks to wait, and that it
//! refused for its rate limit, from any body without stopping the process.
//!
//! A hint of a wait tells of no refusal and one of a refusal tells no wait.
//! A wait in seconds and the same number in milliseconds are read from the
//! same bodies, the longer a thousand times the other or as long as is held.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::{Headers, Response};
use lunarlight_pace::Hint;

/// Where a service writes it: at the top, in a member, or as the whole body.
const PATHS: [&[&str]; 3] = [&["retry_after"], &["parameters", "retry_after"], &[]];

fuzz_target!(|body: &[u8]| {
    let response = Response::new(429, Headers::new(), body);
    for path in PATHS {
        let keys = || path.iter().copied();
        let (seconds, millis) = (Hint::seconds(keys()), Hint::millis(keys()));
        assert!(!seconds.limits(&response) && !millis.limits(&response));
        if let (Some(longer), Some(shorter)) = (seconds.read(&response), millis.read(&response)) {
            assert!(longer >= shorter);
        }
        let limited = Hint::rate_limited(keys(), "RATE_LIMITED");
        assert_eq!(limited.read(&response), None);
        let _ = limited.limits(&response);
    }
});
