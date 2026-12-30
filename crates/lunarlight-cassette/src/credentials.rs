//! The credentials in a header's value that are told from other text, by the
//! rule `lunarlight-http` withholds a header's value by.

pub(crate) use lunarlight_http::withheld::{masked, withholds};

/// Whether the header `name` of an exchange carries a credential: what shows
/// it withholds its value, by its name, and it is none of `shown`, the
/// headers a test keeps as they are. `X-Csrf-Token` and `X-Hub-Signature`
/// carry one as `Authorization` does.
pub(crate) fn carries(name: &str, shown: &[String]) -> bool {
    withholds(name) && !shown.iter().any(|one| one.eq_ignore_ascii_case(name))
}

/// How long a credential is that nobody said was a secret, before it is looked
/// for elsewhere. A cookie may say `nl`, and that is in every other word.
pub(crate) const TELLING: usize = 16;

/// The credentials in the value of the header `name` that are long enough to be
/// told from other text.
pub(crate) fn held<'v>(name: &str, value: &'v str) -> impl Iterator<Item = &'v str> {
    lunarlight_http::withheld::credentials(name, value).filter(|piece| piece.len() >= TELLING)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_a_word_of_whose_name_says_so_carries_one_unless_it_is_shown() {
        for name in [
            "Authorization",
            "X-Csrf-Token",
            "X-Session-Id",
            "X-Hub-Signature",
        ] {
            assert!(carries(name, &[]), "{name}");
        }
        for name in ["Accept", "Idempotency-Key", "X-Request-Id"] {
            assert!(!carries(name, &[]), "{name}");
        }
        assert!(!carries("X-Hub-Signature", &["x-hub-signature".to_owned()]));
        assert!(carries("X-Hub-Signature", &["x-hub".to_owned()]));
    }

    #[test]
    fn a_short_credential_is_not_looked_for_elsewhere() {
        let long = "0123456789abcdef";
        let value = format!("a=nl; b={long}; c=[REDACTED:LONG_ENOUGH]");
        assert_eq!(held("Cookie", &value).collect::<Vec<_>>(), [long]);
        assert_eq!(held("Cookie", "b=0123456789abcde").count(), 0);
    }
}
