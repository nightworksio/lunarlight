//! `lunarlight_session` reads what any request carries before anyone is
//! signed in, without stopping the process: an id, the key one is kept
//! under, where the request says it was sent from, and a form's token.
//!
//! A key has one spelling. An id of any text has a key that is read back. A
//! request another site's page made changes nothing, whatever token it
//! carries, and one that says nothing of where it was sent from is let
//! through by its session's own token alone.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_session::{Carried, CrossSite, FormToken, SAFE_METHODS, Sent, SessionKey};

const OWN: &str = "https://notes.example";

/// What the fuzzer makes, which it shows where it finds a fault: `kept` is the
/// form's token the session's record keeps, and `carried` the request's.
#[derive(Debug, Arbitrary)]
struct Case {
    presented: String,
    method: String,
    site: Vec<String>,
    origin: Vec<String>,
    kept: String,
    carried: Option<String>,
}

fuzz_target!(|case: Case| {
    if let Ok(key) = SessionKey::read(&case.presented) {
        assert_eq!(key.to_string(), case.presented);
    }
    let key = SessionKey::of(&case.presented);
    assert_eq!(SessionKey::read(&key.to_string()), Ok(key));

    let site = CrossSite::new([OWN]).expect("an origin");
    let (from, origin) = (
        Carried::of(case.site.iter().map(String::as_str)),
        Carried::of(case.origin.iter().map(String::as_str)),
    );
    let sent = site.sent(&case.method, from, origin);
    if SAFE_METHODS.contains(&case.method.as_str()) {
        assert_eq!(sent, Sent::Own);
    }
    let token = FormToken::kept(case.kept.clone());
    let form = token.form(case.carried.as_deref());
    let holds = !case.kept.is_empty() && case.carried.as_ref() == Some(&case.kept);
    assert_eq!(form.holds(), holds);
    let taken = site.check(&case.method, from, origin, Some(form)).is_ok();
    assert_eq!(
        taken,
        match sent {
            Sent::Own => true,
            Sent::Elsewhere => false,
            Sent::Unsaid => holds,
        }
    );
});
