//! A component's variables, read as the secrets its settings are asked of.
//!
//! Spin writes a variable's name in lower case, so a setting is asked for by
//! the name it has on every host, `DATABASE_URL`, and read from the variable
//! `database_url`.

use lunarlight_secret::{Secret, SecretError};

/// Why Spin gave no value for a variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ungiven {
    /// The manifest names no such variable for the component, or nothing sets
    /// it.
    Undefined,
    /// Whatever keeps it did not answer, in its own words.
    Unanswered(String),
}

/// What a name has to be for Spin to have a variable of it.
const EXPECTED: &str = "Spin has a variable of no such name: one is letters of one case, digits and `_`, begins with a letter, ends with none but a letter or a digit, and holds no two `_` together";

/// The variable the setting `name` is read from, or none where Spin has none
/// that could be it: as Spin itself holds a name, in lower case.
///
/// A name of both cases is refused, as two settings that differ in it alone
/// would be one variable.
fn spelled(name: &str) -> Option<String> {
    let of = |held: fn(&char) -> bool| {
        name.chars()
            .all(|one| held(&one) || one.is_ascii_digit() || one == '_')
    };
    let cased = of(char::is_ascii_uppercase) || of(char::is_ascii_lowercase);
    let begins = name.starts_with(|one: char| one.is_ascii_alphabetic());
    let whole = cased && begins && !name.ends_with('_') && !name.contains("__");
    whole.then(|| name.to_ascii_lowercase())
}

/// The setting `name`, asked of Spin through `get`.
///
/// # Errors
///
/// [`SecretError::Missing`] where the variable is not set, or set to nothing,
/// as a manifest gives one that may be left out, and
/// [`SecretError::Unavailable`] where Spin has none of the name, or did not
/// answer.
pub(crate) fn read(
    name: &str,
    get: impl FnOnce(&str) -> Result<String, Ungiven>,
) -> Result<Secret<String>, SecretError> {
    let variable = spelled(name).ok_or_else(|| SecretError::unavailable(name, EXPECTED))?;
    match get(&variable) {
        Ok(value) if !value.is_empty() => Ok(Secret::named(name, value)),
        Ok(_) | Err(Ungiven::Undefined) => Err(SecretError::Missing {
            name: name.to_owned(),
        }),
        Err(Ungiven::Unanswered(why)) => Err(SecretError::unavailable(name, why)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_read_from_the_variable_of_its_name_in_lower_case() {
        for (name, variable) in [
            ("DATABASE_URL", Some("database_url")),
            ("database_url", Some("database_url")),
            ("S3_KEY_2", Some("s3_key_2")),
            ("A", Some("a")),
            ("Database_Url", None),
            ("DATABASE-URL", None),
            ("_URL", None),
            ("2FA", None),
            ("URL_", None),
            ("DATABASE__URL", None),
            ("", None),
            ("CL\u{c9}", None),
        ] {
            assert_eq!(spelled(name).as_deref(), variable, "{name}");
        }
    }

    #[test]
    fn a_value_is_a_secret_that_names_its_setting() {
        let given = read("TOKEN_KEY", |variable| {
            assert_eq!(variable, "token_key");
            Ok("hunter2".to_owned())
        })
        .unwrap();
        assert_eq!(given.expose(), "hunter2");
        assert_eq!(format!("{given:?}"), "[REDACTED:TOKEN_KEY]");
    }

    #[test]
    fn one_that_is_not_set_is_told_from_one_that_cannot_be_and_one_not_answered() {
        let missing = read("TOKEN_KEY", |_| Err(Ungiven::Undefined)).unwrap_err();
        assert_eq!((missing.kind(), missing.name()), ("missing", "TOKEN_KEY"));
        let nothing = read("TOKEN_KEY", |_| Ok(String::new())).unwrap_err();
        assert_eq!(nothing, missing);
        let quoted = "vault said password=hunter2".to_owned();
        let away = read("TOKEN_KEY", |_| Err(Ungiven::Unanswered(quoted))).unwrap_err();
        assert_eq!(away.kind(), "unavailable");
        assert!(!away.to_string().contains("hunter2"), "{away}");
        // Spin is not asked for a name it has none of, or this were missing.
        let refused = read("token-key", |_| Err(Ungiven::Undefined)).unwrap_err();
        assert_eq!(refused, SecretError::unavailable("token-key", EXPECTED));
    }
}
