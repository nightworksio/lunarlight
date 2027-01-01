//! Another system's words, kept with every credential in them withheld.

use std::fmt;

use super::{Withholder, withheld_text};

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

    /// At most `most_characters` characters of `said`, withheld before it
    /// is cut, so that a credential the excerpt holds part of is withheld
    /// whole, as [`Withholder::excerpt`] keeps them with [`REDACTED`].
    ///
    /// [`REDACTED`]: crate::REDACTED
    #[must_use]
    pub fn excerpt(said: &str, most_characters: usize) -> Self {
        Self(Withholder::default().excerpt(said, most_characters))
    }

    /// What `said` holds that an error quotes: its [`excerpt`](Self::excerpt)
    /// of at most `most_characters`, or nothing where no character is
    /// quoted or `said` is empty or white space alone.
    ///
    /// An error holds words or holds none, so a reader of one never shows
    /// an empty quote, and a caller that sets its excerpt to no characters
    /// is handed nothing of what the other side said.
    #[must_use]
    pub fn of(said: &str, most_characters: usize) -> Option<Self> {
        if most_characters == 0 || said.trim().is_empty() {
            return None;
        }
        Some(Self::excerpt(said, most_characters))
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

    /// A URL whose password is `length` characters. It is known by the `@`
    /// after it, which a cut before the `@` takes away.
    fn addressed(length: usize) -> String {
        format!("refused https://ana:{}@host.example", "x".repeat(length))
    }

    #[test]
    fn an_excerpt_withholds_a_credential_its_cut_goes_through_whole() {
        let said = addressed(40);
        for most in 0..=said.len() {
            let excerpt = Quoted::excerpt(&said, most);
            assert!(!excerpt.as_str().contains("ana:x"), "{most}: {excerpt}");
            assert_eq!(excerpt.as_str().chars().count(), most.min(39), "{most}");
        }
        assert_eq!(
            Quoted::excerpt(&said, 100).as_str(),
            format!("refused https://{REDACTED}@host.example")
        );
    }

    #[test]
    fn a_word_that_runs_past_what_is_read_is_withheld_where_the_excerpt_reaches_it() {
        // A JWT is known by the `.` after its claims, which is past what is
        // read.
        let token = format!("eyJhbGciOiJIUzI1NiJ9.eyJ{}.c2lnbmF0dXJl", "x".repeat(1100));
        let said = format!("refused {token}");
        assert_eq!(
            Quoted::excerpt(&said, 256).as_str(),
            format!("refused {REDACTED}")
        );
        assert_eq!(Quoted::excerpt(&said, 5).as_str(), "refus");
        let word = "z".repeat(2000);
        assert_eq!(Quoted::excerpt(&word, 300).as_str(), REDACTED);
    }

    #[test]
    fn a_text_that_ends_where_reading_does_or_whose_read_ends_in_a_space_keeps_its_last_word() {
        // 1023 characters before the space, and 1024 with it: all that is read.
        // A line with a credential in it is written again without the space at
        // its end.
        let read = format!("refused https://ana:{}@host.example and ", "x".repeat(986));
        assert_eq!(read.chars().count(), 1024);
        let shown = format!("refused https://{REDACTED}@host.example and");
        assert_eq!(Quoted::excerpt(&format!("{read}tail"), 256).as_str(), shown);
        let ended = format!("refused https://ana:{}@host.example tail", "x".repeat(900));
        assert_eq!(
            Quoted::excerpt(&ended, 256).as_str(),
            format!("refused https://{REDACTED}@host.example tail")
        );
    }

    #[test]
    fn a_cut_that_leaves_a_value_alone_is_withheld_again() {
        assert_eq!(withheld_text("Session: a b"), "Session: a b");
        assert_eq!(
            Quoted::excerpt("Session: a b", 10).as_str(),
            format!("Session: {REDACTED}")
        );
    }

    #[test]
    fn a_withholder_keeps_an_excerpt_with_its_own_marker() {
        let worded = Withholder::new("(set, not shown)").unwrap();
        assert_eq!(
            worded.excerpt("Session: a b", 10),
            "Session: (set, not shown)"
        );
        assert_eq!(
            worded.excerpt("refused https://ana:x@host.example", 100),
            "refused https://(set, not shown)@host.example"
        );
        assert_eq!(
            Withholder::default().excerpt("Session: a b", 10),
            Quoted::excerpt("Session: a b", 10).as_str()
        );
    }

    #[test]
    fn what_was_said_is_quoted_where_there_are_words_and_characters_to_quote() {
        assert_eq!(
            Quoted::of("refused", 3),
            Some(Quoted::excerpt("refused", 3))
        );
        assert_eq!(Quoted::of("a", 1).as_ref().map(Quoted::as_str), Some("a"));
        assert_eq!(
            Quoted::of(" a ", usize::MAX),
            Some(Quoted::excerpt(" a ", 3))
        );
        assert_eq!(Quoted::of("refused", 0), None);
        assert_eq!(Quoted::of("", 8), None);
        assert_eq!(Quoted::of(" \t\r\n", 8), None);
        assert_eq!(
            Quoted::of("Session: a b", 10).as_ref().map(Quoted::as_str),
            Some(format!("Session: {REDACTED}").as_str())
        );
    }

    #[test]
    fn an_excerpt_counts_characters() {
        assert_eq!(Quoted::excerpt("é€😀b", 3).as_str(), "é€😀");
        assert_eq!(Quoted::excerpt("é€😀b", 4).as_str(), "é€😀b");
        assert_eq!(Quoted::excerpt("abc", usize::MAX).as_str(), "abc");
    }

    /// The read-ahead is four times the excerpt, and 1024 characters at the
    /// least: a credential that ends within it is withheld by itself, and one
    /// that runs on past it goes with the whole word it is in.
    #[test]
    fn an_excerpt_reads_four_times_as_far_and_1024_characters_at_the_least() {
        let around = "refused https://ana:@host.example ".chars().count();
        for (most, ahead) in [(300, 1200), (40, 1024), (256, 1024), (257, 1028)] {
            // The space after the word is the last character read, or the
            // first one not.
            let read = format!("{} tail", addressed(ahead - around));
            assert_eq!(
                Quoted::excerpt(&read, most).as_str().trim_end(),
                format!("refused https://{REDACTED}@host.example"),
                "{most}"
            );
            let unread = format!("{} tail", addressed(ahead - around + 1));
            assert_eq!(
                Quoted::excerpt(&unread, most).as_str(),
                format!("refused {REDACTED}"),
                "{most}"
            );
        }
    }

    #[test]
    fn plain_words_are_kept_as_they_were_said() {
        let quoted = Quoted::new(format_args!("no answer in {}s", 5));
        assert_eq!(quoted.as_str(), "no answer in 5s");
        assert_eq!(quoted, Quoted::new("no answer in 5s"));
    }
}
