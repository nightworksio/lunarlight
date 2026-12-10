//! `lunarlight_http::Challenge::parse` reads any `WWW-Authenticate` without
//! stopping the process, within its bounds, and shows no value it holds as
//! a secret.
//!
//! What it reads has at most as many challenges and parameters as it says it
//! reads, each scheme and name is a token, a name is in lower case and is
//! there once, and a challenge has a token68 or parameters and never both.
//! A challenge printed for a developer shows its scheme and none of what it
//! holds as a secret, unless the same text is also in what it holds openly.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::challenge::{MOST_BYTES, MOST_CHALLENGES, MOST_PARAMETERS};
use lunarlight_http::{Challenge, is_token};
use lunarlight_secret::Segment;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let challenges = match Challenge::parse(text) {
        Ok(challenges) => challenges,
        Err(error) => {
            let _ = error.to_string();
            return;
        }
    };
    assert!(text.len() <= MOST_BYTES);
    assert!(challenges.len() <= MOST_CHALLENGES);
    for challenge in &challenges {
        assert!(is_token(challenge.scheme()), "{:?}", challenge.scheme());
        assert!(challenge.is(&challenge.scheme().to_ascii_uppercase()));
        assert!(text.contains(challenge.scheme()));

        let parameters: Vec<_> = challenge.parameters().collect();
        assert!(parameters.len() <= MOST_PARAMETERS);
        assert!(challenge.token68().is_none() || parameters.is_empty());
        let shown = format!("{challenge:?}");
        let open = open(challenge);
        for (at, (name, value)) in parameters.iter().enumerate() {
            assert!(is_token(name), "{name:?}");
            assert_eq!(*name, name.to_ascii_lowercase());
            let first = parameters.iter().position(|(other, _)| other == name);
            assert_eq!(first, Some(at), "{name} is there twice");
            assert_eq!(challenge.parameter(&name.to_ascii_uppercase()), Some(value));
            hidden(&shown, &open, value.segments());
        }
        if let Some(token68) = challenge.token68() {
            hidden(&shown, &open, token68.segments());
        }
    }
});

/// What `challenge` holds openly, each on a line of its own: its scheme, the
/// names of its parameters and the values that are known to carry no secret.
fn open(challenge: &Challenge) -> String {
    let mut open = vec![challenge.scheme()];
    for (name, value) in challenge.parameters() {
        open.push(name);
        for segment in value.segments() {
            if let Segment::Plain(plain) = segment {
                open.push(plain);
            }
        }
    }
    open.join("\n")
}

/// No secret of `segments` that is long enough to be told from the words
/// around it is in `shown`, unless `open` has the same text: a scheme may
/// be spelled as the token68 after it is.
fn hidden(shown: &str, open: &str, segments: &[Segment]) {
    for segment in segments {
        if let Segment::Secret(secret) = segment {
            let value = secret.expose();
            assert!(
                value.len() < 12
                    || open.contains(value.as_str())
                    || !shown.contains(value.as_str()),
                "a secret is shown"
            );
        }
    }
}
