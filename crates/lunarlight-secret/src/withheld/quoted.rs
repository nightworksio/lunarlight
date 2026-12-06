//! Another system's words, kept with every credential in them withheld.

use std::fmt;

use super::withheld_text;

/// What another system said, with what reads as a credential withheld.
///
/// An error that quotes a driver, a resolver or a client holds its words in
/// one of these. The only way to make one is [`new`](Self::new), which
/// withholds before anything is kept, so an error that holds a `Quoted` in
/// a public field still cannot be made to print a credential the other side
/// repeated, and every such error withholds by the same rule.
///
/// It is a net and not a licence: a value that is nobody's password reads
/// like any other word, so a caller hands over no text that a value may
/// have been spliced into.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Quoted(String);

impl Quoted {
    /// `said`, with every credential in it withheld as
    /// [`withheld_text`](super::withheld_text) withholds it.
    #[must_use]
    pub fn new(said: impl fmt::Display) -> Self {
        Self(withheld_text(&said.to_string()))
    }

    /// The words, as they were kept.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The words, as they were kept.
impl fmt::Display for Quoted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::REDACTED;

    #[test]
    fn a_credential_the_other_side_repeats_is_withheld_before_it_is_kept() {
        let said = "connect failed: postgres://app:hunter2@db/app password=hunter2";
        let quoted = Quoted::new(said);
        assert!(!quoted.as_str().contains("hunter2"), "{quoted}");
        assert!(!format!("{quoted:?}").contains("hunter2"));
        assert!(quoted.to_string().contains(REDACTED), "{quoted}");
        assert_eq!(quoted.as_str(), withheld_text(said));
        assert_eq!(quoted.to_string(), quoted.as_str());
    }

    #[test]
    fn plain_words_are_kept_as_they_were_said() {
        let quoted = Quoted::new(format_args!("no answer in {}s", 5));
        assert_eq!(quoted.as_str(), "no answer in 5s");
        assert_eq!(quoted, Quoted::new("no answer in 5s"));
    }
}
