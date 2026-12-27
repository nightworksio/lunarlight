//! A member of a request that may be left out, and is never null.
//!
//! serde reads `null` as it reads a member that is not there. A token's
//! `nonce` that a host meant to hand over and had none of would then be a
//! rule nobody asked for: the check is off, and nobody hears of it. So a
//! member that is a rule or a bound is left out or has a value, and `null` is
//! refused as any other value of the wrong type is.
//!
//! The few members that may be null say so where they are declared, with why,
//! and the rules of the workspace hold every other to this: `arch/nulls.rs`
//! of `lunarlight-arch` lists them.

use serde::{Deserialize, Deserializer};

/// Reads a member that is there, which `null` is no value of. serde asks it
/// of no member that is left out, which its `default` is for.
pub(crate) fn never_null<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Rules {
        #[serde(default, deserialize_with = "never_null")]
        nonce: Option<usize>,
    }

    #[test]
    fn a_member_is_left_out_or_has_a_value() {
        let read = |text: &str| serde_json::from_str::<Rules>(text);
        assert_eq!(read("{}").unwrap(), Rules { nonce: None });
        let given = read(r#"{"nonce":0}"#).unwrap();
        assert_eq!(given, Rules { nonce: Some(0) });
        let refused = read(r#"{"nonce":null}"#).unwrap_err().to_string();
        assert!(refused.starts_with("invalid type: null"), "{refused}");
    }
}
