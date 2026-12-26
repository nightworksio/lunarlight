//! A key past the bound of a lock for each key, explained.
//!
//! Here and not beside the error, because `lunarlight-lock` is in the
//! base layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_lock::TooManyKeys;

use crate::code::Code;
use crate::problem::{Explain, Problem};

/// The keys held at one moment are the work in hand at that moment, so
/// the refusal passes as that work is done, and the bound is the
/// program's own to change. The key was not kept, so nothing was begun
/// under it. The error's own sentence is the detail, and names the bound
/// and never the key, which may name a person or carry a credential.
impl Explain for TooManyKeys {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "More keys were asked for at once than the lock keeps.",
            "The key was not kept, so the work it guards was not begun and nothing was changed.",
            TODO,
        )
        .with_detail(&self.to_string())
    }
}

/// What to do about a key refused, whatever the bound was.
const TODO: &str = "Try again once other work is done, or give the lock room for more keys than the detail says it keeps.";

#[cfg(test)]
mod tests {
    use lunarlight_lock::{Keyed, Limits};

    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        CROWDED = "ACME-1" { status: 503, title: "Too many keys", docs: "Try again shortly." }
    }

    #[test]
    fn a_key_past_the_bound_says_the_bound_and_never_the_key() {
        let locks = Keyed::within(Limits::new().keys(1));
        let held = locks.try_lock("hunter2");
        assert!(matches!(held, Ok(Some(_))));
        let refused = locks.try_lock("swordfish").unwrap_err();

        let problem = refused.explain(CROWDED);
        assert_eq!(problem.code(), CROWDED);
        assert_eq!(
            problem.what(),
            "More keys were asked for at once than the lock keeps."
        );
        assert_eq!(
            problem.means(),
            "The key was not kept, so the work it guards was not begun and nothing was changed."
        );
        assert_eq!(
            problem.todo(),
            "Try again once other work is done, or give the lock room for more keys than the detail says it keeps."
        );
        assert_eq!(
            problem.detail(),
            Some("no more keys are held or waited for at once than 1")
        );
    }
}
