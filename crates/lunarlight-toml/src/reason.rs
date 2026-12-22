//! What a TOML reader refused a file for, as its message says it.

use std::fmt;

/// What a TOML reader refused a file for, as its message says it: a
/// mistake TOML itself names, or one of the refusals serde words the same
/// way for every program.
///
/// Each is told from the message's first words, which serde writes one way
/// in any program; a reader's own words, its syntax among them, and a
/// program's own check given as a span are [`Refused`](Self::Refused). A
/// program's own check given as a key path, through
/// [`Error::setting`](crate::Error::setting), is [`RefusedSetting`](Self::RefusedSetting),
/// which no message is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The reader refuses the file for a reason of its own: what TOML's
    /// syntax allows, or a check the program makes that serde has no word
    /// for.
    Refused,
    /// The program read the setting and refuses it by a check of its own,
    /// naming it by its key path: [`Error::setting`](crate::Error::setting).
    RefusedSetting,
    /// A key is written twice in one table, or a table twice: `duplicate
    /// key`.
    DuplicateKey,
    /// A setting the program does not read: serde's `unknown field`. The
    /// key path ends with its key.
    UnknownField,
    /// A setting the program needs is not in the file: serde's `missing
    /// field`. The key path is the table's that leaves it out, then the
    /// setting's own key, which the message names.
    MissingField,
    /// A setting is given twice where the program reads it once: serde's
    /// `duplicate field`.
    DuplicateField,
    /// A value is not of the type its setting takes: serde's `invalid
    /// type`.
    InvalidType,
    /// A value is of its setting's type, but not one the setting takes:
    /// serde's `invalid value`.
    InvalidValue,
    /// A value holds more or fewer items than its setting takes: serde's
    /// `invalid length`.
    InvalidLength,
    /// A value is not one of the names its setting takes: serde's `unknown
    /// variant`.
    UnknownVariant,
}

/// The first words of each message a reason is told by, as serde and the
/// TOML readers write them.
const SAID: [(&str, Reason); 8] = [
    ("duplicate key", Reason::DuplicateKey),
    ("unknown field `", Reason::UnknownField),
    ("missing field `", Reason::MissingField),
    ("duplicate field `", Reason::DuplicateField),
    ("invalid type: ", Reason::InvalidType),
    ("invalid value: ", Reason::InvalidValue),
    ("invalid length ", Reason::InvalidLength),
    ("unknown variant `", Reason::UnknownVariant),
];

impl Reason {
    /// The reason's name, in `snake_case`: what a caller logs and matches
    /// on, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "toml",
            Self::RefusedSetting => "refused_setting",
            Self::DuplicateKey => "duplicate_key",
            Self::UnknownField => "unknown_field",
            Self::MissingField => "missing_field",
            Self::DuplicateField => "duplicate_field",
            Self::InvalidType => "invalid_type",
            Self::InvalidValue => "invalid_value",
            Self::InvalidLength => "invalid_length",
            Self::UnknownVariant => "unknown_variant",
        }
    }

    /// How the file's author puts it right, in one short sentence, shown
    /// beside the reason: the error says what is wrong and where, and a
    /// person who reads it in a terminal or an editor fixes the file next.
    ///
    /// Like the reason it quotes nothing of the file, nor of the reader's
    /// message, which may quote a value: what to write is said of the
    /// setting at the error's place, which the author has in front of them.
    #[must_use]
    pub const fn fix(self) -> &'static str {
        match self {
            Self::Refused => "Correct the file at that place, as TOML writes it.",
            Self::RefusedSetting => {
                "Change the setting at that place to one this application takes."
            }
            Self::DuplicateKey => "Keep one of the two, or move one into the table it belongs in.",
            Self::UnknownField => "Take the setting out, or correct its name.",
            Self::MissingField => "Add the setting to the table it belongs in.",
            Self::DuplicateField => "Keep one of the two.",
            Self::InvalidType => {
                "Write the value as the type the setting takes, such as text in quotes."
            }
            Self::InvalidValue => "Write a value the setting takes.",
            Self::InvalidLength => "Give the setting as many items as it takes.",
            Self::UnknownVariant => "Write one of the names the setting takes.",
        }
    }

    /// The reason a reader's `message` says. A syntax error reads `invalid
    /// value` with no `:` after it, so serde's is told by the colon.
    pub(crate) fn of(message: &str) -> Self {
        SAID.iter()
            .find(|(first, _)| message.starts_with(first))
            .map_or(Self::Refused, |&(_, reason)| reason)
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Refused => "the TOML reader refuses the file",
            Self::RefusedSetting => "the program refuses the setting",
            Self::DuplicateKey => "a key is written twice",
            Self::UnknownField => "a setting is not one that is read",
            Self::MissingField => "a setting that is needed is missing",
            Self::DuplicateField => "a setting is given twice",
            Self::InvalidType => "a value is not of the type its setting takes",
            Self::InvalidValue => "a value is not one its setting takes",
            Self::InvalidLength => "a value holds more or fewer items than its setting takes",
            Self::UnknownVariant => "a value is not one of the names its setting takes",
        })
    }
}
