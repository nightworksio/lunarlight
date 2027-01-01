//! What a tool wrote, as a report shows it: its end, bounded, with every
//! credential in it withheld.
//!
//! A report goes to the job's log, its annotations, its step summary, a
//! SARIF file and a Code Quality file, and the last two are uploaded. A
//! test that prints a token or its environment as it fails would put the
//! token in each, where the runner's masking of its log never reaches. A
//! tool that writes without end would have each hold all of it, and one
//! long finding refuses the whole update of a check run. So nothing a tool
//! wrote reaches a report but through [`Withholder::shown`].
//!
//! A test that prints the job's own secret, such as the token of a service
//! it is handed, prints what no shape tells from a word. So the values of
//! the job's variables whose names say they hold a credential are withheld
//! too, in each way a text writes one.

use std::fmt;

use lunarlight_ci::Variables;
use lunarlight_redact::{Redactor, Stream, spellings};
use lunarlight_secret::{REDACTED, Secret};
use lunarlight_withheld::is_secret;

/// The most characters of what a tool wrote that a report shows of it: its
/// last ones, where a tool says why it ended.
///
/// A character is a Unicode scalar value. Withholding a credential can make
/// the text longer than this, as a marker may be longer than what it stands
/// for.
pub const MOST_OUTPUT: usize = 8 * 1024;

/// How many times [`MOST_OUTPUT`] is read from the end and withheld before
/// the cut: a credential the cut lands in is known whole there, as is the
/// first line of a private key whose body it lands in, so no part of it is
/// left.
const READ: usize = 4;

/// What the text the report shows begins with where the tool wrote more.
const CUT: &str = "…";

/// The fewest characters a variable's value has to be withheld wherever it
/// is: a shorter one, such as `USER=ci`, is a word of what a tool writes as
/// often as it is a secret.
pub(crate) const SHORTEST_KNOWN: usize = 8;

/// How many bytes of the end of each stream of a tool are read and kept:
/// as many as [`Withholder::shown`] reads, each character four bytes at
/// most, and one character more, so that what was cut is known to be.
pub(crate) const TAIL_BYTES: usize = (MOST_OUTPUT * READ + 1) * 4;

/// What withholds the credentials in what a tool wrote: the rules of
/// every shape that ships, and the job's own secrets.
///
/// Its `Debug` says how many values it knows, never what they are.
#[derive(Clone)]
pub(crate) struct Withholder {
    redactor: Option<Redactor>,
    known: usize,
}

impl Withholder {
    /// A withholder that knows the values of each variable of `variables`
    /// whose name holds a credential, as `lunarlight-secret` reads a
    /// setting's name, and that is [`SHORTEST_KNOWN`] characters or longer.
    pub(crate) fn new(variables: &Variables) -> Self {
        let known: Vec<Secret<String>> = variables
            .each()
            .filter(|(name, value)| {
                is_secret(name) && value.trim().chars().count() >= SHORTEST_KNOWN
            })
            .map(|(_, value)| Secret::new(value.trim()))
            .collect();
        let spelled = known.iter().flat_map(spellings).collect();
        Self {
            redactor: Redactor::builder().known(spelled).build().ok(),
            known: known.len(),
        }
    }

    /// A stream that withholds the same of what a tool writes as it writes
    /// it, or nothing where the rules cannot be made.
    pub(crate) fn stream(&self) -> Option<Stream> {
        self.redactor.as_ref().map(Redactor::stream)
    }

    /// What `first` and then `then` hold, as a report shows it: at most
    /// the last [`MOST_OUTPUT`] characters, from the start of a line or a
    /// word, every credential withheld, trimmed.
    ///
    /// The end is read [`READ`] times as far back as is shown and
    /// withheld, and only then cut, at the start of a line or a word, which
    /// no credential spans. The rest of what the tool wrote is never read.
    /// Where the rules cannot be made, as where the job's values are too
    /// many to look for at once, all of it is withheld.
    pub(crate) fn shown(&self, first: &str, then: &str) -> String {
        let Some(redactor) = &self.redactor else {
            return format!("{REDACTED}: what it wrote is withheld whole");
        };
        shown(redactor, first, then)
    }
}

/// Says how many values it knows, never what they are: a `{tools:?}` would
/// print each.
impl fmt::Debug for Withholder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Withholder")
            .field("made", &self.redactor.is_some())
            .field("known", &self.known)
            .finish()
    }
}

/// What `first` and then `then` hold, withheld by `redactor`, as
/// [`Withholder::shown`] shows it.
fn shown(redactor: &Redactor, first: &str, then: &str) -> String {
    let (read, cut) = last_of_both(first, then, MOST_OUTPUT.saturating_mul(READ));
    let read = if cut { whole(&read) } else { read.as_str() };
    let withheld = redactor.text(read);
    let kept = last(&withheld, MOST_OUTPUT);
    let shorter = kept.len() < withheld.len();
    let kept = if shorter { whole(kept) } else { kept };
    let cut = cut || shorter;
    let shown = kept.trim();
    match (cut, shown.is_empty()) {
        (false, _) => shown.to_owned(),
        (true, true) => CUT.to_owned(),
        (true, false) => format!("{CUT}\n{shown}"),
    }
}

/// The last `most` characters of `first` and then `then`, and whether any
/// were left out, without joining more of either than is kept.
fn last_of_both(first: &str, then: &str, most: usize) -> (String, bool) {
    let after = last(then, most);
    let left = most.saturating_sub(after.chars().count());
    let before = last(first, left);
    let cut = after.len() < then.len() || before.len() < first.len();
    (format!("{before}{after}"), cut)
}

/// The last `most` characters of `text`.
fn last(text: &str, most: usize) -> &str {
    let Some(back) = most.checked_sub(1) else {
        return "";
    };
    text.char_indices()
        .rev()
        .nth(back)
        .and_then(|(start, _)| text.get(start..))
        .unwrap_or(text)
}

/// `text`, cut at its start, from its first whole line, or its first whole
/// word where it is one line: a credential is not split by a space, so none
/// is shown in part. Nothing where it is one word.
fn whole(text: &str) -> &str {
    let after = |at: Option<(usize, char)>| {
        at.and_then(|(at, found)| text.get(at..)?.get(found.len_utf8()..))
            .filter(|rest| !rest.trim().is_empty())
    };
    let first = |of: fn(char) -> bool| text.char_indices().find(|&(_, found)| of(found));
    after(first(|found| found == '\n'))
        .or_else(|| after(first(char::is_whitespace)))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a withholder of the job `variables` shows of `first` and then
    /// `then`.
    fn shown_in(variables: &[(&str, &str)], first: &str, then: &str) -> String {
        let variables: Variables = variables
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        Withholder::new(&variables).shown(first, then)
    }

    /// What a withholder of no job's variables shows.
    fn shown(first: &str, then: &str) -> String {
        shown_in(&[], first, then)
    }

    #[test]
    fn the_value_of_a_variable_named_as_a_credential_is_withheld_however_it_is_written() {
        let token = "n0t-a-r3al-s3rv1ce-t0ken";
        let job = [
            ("SERVICE_TOKEN", token),
            ("DEPLOY_PASS", "shortpw"),
            ("REGION", "eu-central-1-long-enough"),
        ];
        let said = shown_in(
            &job,
            &format!("token {token}\nquoted \"{token}\"\n"),
            "eu-central-1-long-enough shortpw\nbase64 bjB0LWEtcjNhbC1zM3J2MWNlLXQwa2Vu\n",
        );
        assert!(!said.contains(token), "{said}");
        assert!(!said.contains("bjB0LWEtcjNhbC1zM3J2MWNlLXQwa2Vu"), "{said}");
        assert!(said.contains(REDACTED), "{said}");
        // A variable of no credential's name, and a value too short to be
        // told from a word, are shown.
        assert!(said.contains("eu-central-1-long-enough shortpw"), "{said}");
        assert_eq!(
            shown_in(&[("API_KEY", "      padded      ")], "padded", ""),
            "padded"
        );
    }

    #[test]
    fn a_value_is_withheld_from_eight_characters_and_without_the_space_around_it() {
        let job = [
            ("API_KEY", "8charsxx"),
            ("DB_PASSWORD", "7charsx"),
            ("SIGNING_SECRET", "  spaced-secret-value \n"),
        ];
        let said = shown_in(&job, "8charsxx 7charsx spaced-secret-value", "");
        assert_eq!(said, format!("{REDACTED} 7charsx {REDACTED}"));
    }

    #[test]
    fn what_a_withholder_with_no_rules_shows_is_withheld_whole() {
        let unmade = Withholder {
            redactor: None,
            known: 0,
        };
        assert_eq!(
            unmade.shown("anything at all", "and more"),
            format!("{REDACTED}: what it wrote is withheld whole")
        );
    }

    #[test]
    fn a_withholder_prints_how_many_values_it_knows_and_never_one() {
        let variables: Variables = [("API_TOKEN", "n0t-a-r3al-t0ken"), ("HOME", "/home/ci")]
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        let withholder = Withholder::new(&variables);
        assert_eq!(
            format!("{withholder:?}"),
            "Withholder { made: true, known: 1 }"
        );
    }

    #[test]
    fn the_tail_kept_of_a_stream_holds_more_characters_than_are_read() {
        assert_eq!(TAIL_BYTES, (MOST_OUTPUT * READ + 1) * 4);
        let wide = "\u{10000}".repeat(TAIL_BYTES / 4);
        assert!(wide.chars().count() > MOST_OUTPUT * READ);
    }

    #[test]
    fn what_fits_is_shown_whole_and_trimmed() {
        assert_eq!(shown("built\n", "1 test failed\n"), "built\n1 test failed");
        assert_eq!(shown("", ""), "");
    }

    #[test]
    fn a_credential_a_tool_prints_is_withheld() {
        // Written in two parts, so that no scanner of the repository takes
        // the test for a leak.
        let token = ["gh", "p_n0tAr3alT0k3nF0rAnyR3p0s1t0ry"].concat();
        let said = shown(
            &format!("the token is {token}\n"),
            "postgres://app:hunter2@db/app\n",
        );
        assert!(!said.contains(&token), "{said}");
        assert!(!said.contains("hunter2"), "{said}");
        assert!(said.contains(REDACTED), "{said}");
    }

    #[test]
    fn only_the_end_of_a_long_output_is_shown() {
        let line = "a line the tool wrote\n";
        let long = line.repeat(MOST_OUTPUT);
        let said = shown(&long, "the reason it failed\n");
        assert!(said.starts_with(&format!("{CUT}\n")), "{}", &said[..40]);
        assert!(said.ends_with("the reason it failed"));
        assert!(said.chars().count() <= MOST_OUTPUT + CUT.len() + 1);
        // It begins at a whole line.
        assert!(said[CUT.len() + 1..].starts_with(line.trim_end()));
    }

    #[test]
    fn the_end_of_the_error_stream_is_read_before_the_output() {
        let said = shown("first\n", &"e".repeat(MOST_OUTPUT * READ + 10));
        assert_eq!(
            said, CUT,
            "one word longer than is read shows nothing of it"
        );
        let said = shown(&"o ".repeat(MOST_OUTPUT * READ), "error\n");
        assert!(said.starts_with(&format!("{CUT}\no o")), "{}", &said[..20]);
        assert!(said.ends_with("o error"), "{}", &said[said.len() - 20..]);
    }

    #[test]
    fn a_credential_the_cut_lands_in_is_not_shown_in_part() {
        // The address is read whole, withheld, and only then cut.
        let password = "x".repeat(40);
        let address = format!("https://ana:{password}@host.example");
        let filler = "w ".repeat(MOST_OUTPUT / 2 - 10);
        let said = shown(&format!("{address} {filler}"), "");
        assert!(!said.contains(&password[..8]), "{said}");
        // One line longer than is read starts at its first whole word.
        let said = shown(
            &format!("{address} {}", "w ".repeat(MOST_OUTPUT * READ)),
            "",
        );
        assert!(!said.contains("xxxxxxxx"), "{}", &said[..40]);
    }

    #[test]
    fn a_private_key_the_cut_lands_in_is_withheld_from_its_first_line() {
        // Written in parts, so that no scanner of the repository takes the
        // test for a leak.
        let begin = ["-----BEGIN ", "PRIVATE KEY-----"].concat();
        let lines: Vec<String> = (0..200).map(|line| format!("QUJD{line:060}\n")).collect();
        let body = lines.concat();
        let said = shown(&format!("{begin}\n{body}"), "");
        assert!(!said.contains("QUJD"), "{said}");
    }

    #[test]
    fn the_last_characters_are_counted_as_characters() {
        assert_eq!(last("añb", 2), "ñb");
        assert_eq!(last("añb", 3), "añb");
        assert_eq!(last("añb", 9), "añb");
        assert_eq!(last("añb", 0), "");
        assert_eq!(last_of_both("ab", "cd", 3), ("bcd".to_owned(), true));
        assert_eq!(last_of_both("ab", "cd", 4), ("abcd".to_owned(), false));
        assert_eq!(last_of_both("ab", "cd", 1), ("d".to_owned(), true));
        assert_eq!(last_of_both("", "cd", 1), ("d".to_owned(), true));
    }

    #[test]
    fn a_cut_text_starts_at_a_whole_line_or_word() {
        assert_eq!(whole("ne\nnext line"), "next line");
        assert_eq!(whole("rd next word"), "next word");
        assert_eq!(whole("word"), "");
        assert_eq!(whole("word\n"), "");
        assert_eq!(whole("rd last words\n"), "last words\n");
        assert_eq!(whole("rd\u{3000}wide space"), "wide space");
        assert_eq!(whole("a word\nnext line"), "next line");
    }
}
