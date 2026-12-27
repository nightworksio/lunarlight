//! Whether a type's formats are held to the ones a contract knows.

use lunarlight_typed::Unknown;

/// Whether the types a contract takes are held to the formats it knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Formats {
    /// The application declares them, so each format is one the contract
    /// knows.
    Known,
    /// They are read from a document another wrote, which names what it
    /// will: a format of any name is kept as it is written.
    Any,
}

impl Formats {
    /// Refuses the type `name` of `schema` where it is held to the formats
    /// the contract knows and names another.
    pub(crate) fn hold(self, name: &str, schema: &str) -> Result<(), Unknown> {
        match self {
            Self::Known => match Unknown::find(name, schema) {
                Some(unknown) => Err(unknown),
                None => Ok(()),
            },
            Self::Any => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_type_held_to_the_known_formats_is_refused_for_another() {
        let schema = r#"{"type": "string", "format": "phone"}"#;
        let refused = Formats::Known.hold("Contact", schema).unwrap_err();
        assert_eq!(Some(refused), Unknown::find("Contact", schema));
        assert_eq!(Formats::Any.hold("Contact", schema), Ok(()));
        let known = r#"{"type": "string", "format": "email"}"#;
        assert_eq!(Formats::Known.hold("Contact", known), Ok(()));
        assert_eq!(Formats::Any.hold("Contact", known), Ok(()));
    }
}
