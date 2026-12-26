//! The scopes an access key has, and what a route asks of them.
//!
//! A scope is a word the application chose, such as `notes:write`, written
//! as OAuth writes one (RFC 6749, section 3.3). A key that lacks one is
//! refused as RFC 6750 (section 3.1) says, `403` with a challenge that names
//! what is asked for.

use lunarlight_oauth::BearerChallenge;

use crate::refused::SignInRefusal;

/// That `held`, the scopes of a key, have every one of `needs`.
///
/// # Errors
///
/// [`SignInRefusal::Scope`] where one is lacking.
pub(crate) fn granted(
    held: &[String],
    needs: &'static [&'static str],
) -> Result<(), SignInRefusal> {
    let has = |scope: &&str| held.iter().any(|one| one == scope);
    if needs.iter().all(has) {
        Ok(())
    } else {
        Err(SignInRefusal::Scope { needs })
    }
}

/// Whether `text` is one scope: printable ASCII with no space, quote or
/// backslash, and not empty (RFC 6749, section 3.3), so that a challenge
/// can name it.
#[must_use]
pub fn is_scope(text: &str) -> bool {
    BearerChallenge::new().scope(text).header().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scope_that_is_asked_for_has_to_be_held() {
        let held = ["notes:read".to_owned(), "notes:write".to_owned()];
        assert_eq!(granted(&held, &["notes:read"]), Ok(()));
        assert_eq!(granted(&held, &["notes:write", "notes:read"]), Ok(()));
        assert_eq!(granted(&held, &[]), Ok(()));
        let needs: &'static [&'static str] = &["notes:read", "notes:delete"];
        assert_eq!(granted(&held, needs), Err(SignInRefusal::Scope { needs }));
        assert_eq!(granted(&[], needs), Err(SignInRefusal::Scope { needs }));
        // A scope is a word, and no pattern: one that begins another is
        // not the other.
        assert!(granted(&held, &["notes"]).is_err());
        assert!(granted(&held, &["notes:read:all"]).is_err());
    }

    #[test]
    fn a_scope_is_one_word_a_challenge_can_name() {
        for scope in ["notes:write", "a", "!#[]~"] {
            assert!(is_scope(scope), "{scope}");
        }
        for scope in ["", "a b", "a\"b", "a\\b", "é"] {
            assert!(!is_scope(scope), "{scope}");
        }
    }
}
