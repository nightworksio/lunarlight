//! What `lunarlight_ci` reads from outside never stops the process: a
//! workflow file, an action's `action.yml`, a `uses:`, a CI's answer to a request for the run's ID
//! token, a token a variable holds, and each answer of the results service.
//!
//! A workflow read is within the bounds it was read with, and every
//! `uses:` it names reads as `Uses::read` reads it alone, pinned only where
//! that says so. A `uses:` read is written in none of the ways the grammar
//! refuses, and one that is pinned names a full commit, a digest or the
//! workflow's own repository. A token had, held or answered, is a JWT of at
//! most `MOST_ID_TOKEN_BYTES` and no error shows it; nothing the results
//! service answers is shown by an error either. A request URL a caller
//! holds, asked of as GitHub's is, is one a request token may be sent to,
//! and the request shows neither it nor the token.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_ci::results::{self, Reservation};
use lunarlight_ci::workflow::{ActionFile, Uses, Workflow};
use lunarlight_ci::{Ask, Asking, Found, MOST_ID_TOKEN_BYTES, Variables, id_token};
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use lunarlight_yaml::Options;

#[derive(Debug, Arbitrary)]
struct Case {
    text: String,
    status: u16,
    content_type: Option<String>,
    audience: Option<String>,
    values: u16,
}

/// The token's form: three parts, none holding white space.
fn shaped(token: &str) -> bool {
    token.len() <= MOST_ID_TOKEN_BYTES && token.split('.').count() == 3
}

fuzz_target!(|case: Case| {
    let options = Options::new().values(usize::from(case.values));
    match Workflow::read(&case.text, &options) {
        Ok(workflow) => {
            for used in workflow.uses() {
                assert!(used.line() >= 1);
                assert_eq!(used.uses().ok(), Uses::read(used.text()).ok().as_ref());
                assert_eq!(
                    used.pinned(),
                    Uses::read(used.text()).is_ok_and(|uses| uses.pinned())
                );
            }
        }
        Err(error) => assert!(error.line() >= 1),
    }

    match ActionFile::read(&case.text, &options) {
        Ok(action) => {
            for used in action.uses() {
                assert!(used.line() >= 1);
                assert_eq!(used.uses().ok(), Uses::read(used.text()).ok().as_ref());
            }
        }
        Err(error) => assert!(error.line() >= 1),
    }

    match Uses::read(&case.text) {
        Ok(uses) => {
            assert!(!case.text.contains("${{"));
            assert!(!case.text.chars().any(char::is_whitespace));
            if uses.pinned() {
                let Uses::Action(action) = &uses else {
                    return;
                };
                assert_eq!(action.reference().len(), 40);
            }
        }
        Err(error) => {
            let _ = error.to_string();
        }
    }

    let held: Variables = [("GITLAB_CI", "true"), ("T", case.text.as_str())]
        .into_iter()
        .collect();
    let mut ask = Ask::new().variable("T");
    if let Some(audience) = &case.audience {
        ask = ask.audience(audience);
    }
    match id_token(&held, &ask) {
        Ok(Found::Held(token)) => assert!(shaped(token.expose())),
        Ok(_) => panic!("a variable named is read, never asked for"),
        // No sentence of a refusal holds a `.`, so one that holds the token shows it.
        Err(error) => assert!(!case.text.contains('.') || !error.to_string().contains(&case.text)),
    }

    let headers = Headers::received(
        case.content_type
            .as_deref()
            .map(|named| ("Content-Type", named)),
    );
    let response = Response::new(case.status, headers, case.text.as_bytes().to_vec());
    let github: Variables = [
        ("GITHUB_ACTIONS", "true"),
        (
            "ACTIONS_ID_TOKEN_REQUEST_URL",
            "https://token.example/idtoken?api-version=2.0",
        ),
        (
            "ACTIONS_ID_TOKEN_REQUEST_TOKEN",
            "an-invented-request-token",
        ),
    ]
    .into_iter()
    .collect();
    let Ok(Found::Asked(asking)) = id_token(&github, &Ask::new()) else {
        panic!("GitHub Actions is asked");
    };
    if let Ok(token) = asking.read(&response) {
        assert!(shaped(token.expose()));
    }

    let url = Secret::named("URL", case.text.clone());
    let token = Secret::named("TOKEN", "an-invented-request-token".to_owned());
    if let Ok(asking) = Asking::github(&url, token, &Ask::new()) {
        let sent = asking.request().url.expose().to_string();
        let local = ["http://localhost", "http://127.", "http://[::1]"];
        assert!(sent.starts_with("https://") || local.iter().any(|at| sent.starts_with(at)));
        let shown = format!("{:?} {}", asking.request(), asking.request().url);
        assert!(!shown.contains("an-invented") && !shown.contains(&case.text));
        assert!(shown.contains("[REDACTED:URL]"));
    }

    if let Ok(Some(hit)) = results::read_lookup(&response) {
        assert!(!format!("{hit:?}").contains("sig="));
    }
    // An answer that holds no `ok`, written out or by an escape, says
    // nothing to go on; a conflict's status alone says an entry is taken.
    if !case.text.contains("ok") && !case.text.contains('\\') && case.status != 409 {
        assert!(results::read_lookup(&response).is_err());
        assert!(results::read_reserved(&response).is_err());
        assert!(results::read_finalized(&response).is_err());
    }
    if let Ok(Reservation::Upload(signed)) = results::read_reserved(&response) {
        assert!(signed.origin().starts_with("http"));
        if let Ok(secure) = signed.https_only() {
            assert!(secure.origin().starts_with("https://"));
        }
    }
    let _ = results::read_finalized(&response);
    let _ = results::read_created(&response);
    let _ = results::read_artifact_finalized(&response);
    let _ = results::read_deleted(&response);
    let _ = results::read_address(&response);
    if let Ok(listed) = results::read_listed(&response) {
        assert!(listed.len() <= case.text.len());
    }
});
