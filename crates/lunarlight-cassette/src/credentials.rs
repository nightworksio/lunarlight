//! The credentials in a header's value that are told from other text, by the
//! headers `lunarlight-http` knows for ones that carry a credential.

pub(crate) use lunarlight_http::withheld::{carries, masked};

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
    fn a_short_credential_is_not_looked_for_elsewhere() {
        let long = "0123456789abcdef";
        let value = format!("a=nl; b={long}; c=[REDACTED:LONG_ENOUGH]");
        assert_eq!(held("Cookie", &value).collect::<Vec<_>>(), [long]);
        assert_eq!(held("Cookie", "b=0123456789abcde").count(), 0);
    }
}
