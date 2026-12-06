//! The shared vectors, answered one case at a time.
//!
//! A component's runner reads every vector of its directory, answers each, and
//! compares the answer with what the vector expects. A runner that stops at the
//! first wrong answer hides the others, and a change to an engine often moves
//! several at once. So [`answer_every`] answers every case, a case that panics
//! among them, and fails once, naming each that was answered otherwise.
//!
//! How a runner finds its vectors stays its own: it builds its whole directory
//! into itself, which the architecture rules check, and hands the cases here.
//!
//! ```
//! use lunarlight_testkit::vectors::answer_every;
//!
//! let cases = [("double/two.json", (2, 4)), ("double/three.json", (3, 6))];
//! let answered = answer_every(cases, |(input, expect)| (expect, input * 2)).unwrap();
//! assert_eq!(answered, 2);
//! ```

use std::fmt;

use crate::round_trip::guarded;

/// Answers every one of `cases`, each a name and what `answer` is handed. For
/// each, `answer` gives what the vector expects and what was answered, in that
/// order. A case that panics is answered otherwise, and the others still run.
///
/// What is shown of each is its alternate [`Display`](fmt::Display), `{:#}`,
/// which a JSON value writes over several lines. Each stands between a line
/// `<<< expected` or `<<< answered` and a line `>>>`, so the answer can be
/// pasted into the vector as it is.
///
/// # Errors
///
/// Every case that was answered otherwise, by its name, with what it expected
/// and what it was answered; or that there was no case, which a directory that
/// was moved would give.
pub fn answer_every<N, C, T>(
    cases: impl IntoIterator<Item = (N, C)>,
    mut answer: impl FnMut(C) -> (T, T),
) -> Result<usize, Failures>
where
    N: fmt::Display,
    T: PartialEq + fmt::Display,
{
    let mut answered = 0_usize;
    let mut wrong = Vec::new();
    for (name, case) in cases {
        answered += 1;
        match guarded(|| answer(case)) {
            Ok((expected, given)) if expected == given => {}
            Ok((expected, given)) => wrong.push(format!(
                "{name}\n<<< expected\n{expected:#}\n>>>\n<<< answered\n{given:#}\n>>>"
            )),
            Err(panic) => wrong.push(format!("{name}\n  panicked: {panic}")),
        }
    }
    if answered == 0 {
        return Err(Failures("there was no case to answer".to_owned()));
    }
    if wrong.is_empty() {
        return Ok(answered);
    }
    Err(Failures(format!(
        "{} of {answered} cases were answered otherwise\n{}",
        wrong.len(),
        wrong.join("\n")
    )))
}

/// The cases that were answered otherwise, each with what it expected and what
/// it was answered.
#[derive(Clone, PartialEq, Eq)]
pub struct Failures(String);

impl fmt::Display for Failures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The cases, so that a test that unwraps the failure shows them as they read.
impl fmt::Debug for Failures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_case_answered_as_expected_passes() {
        let cases = [("one", 1), ("two", 2)];
        assert_eq!(answer_every(cases, |number| (number, number)), Ok(2));
    }

    #[test]
    fn every_case_is_answered_and_every_wrong_one_named() {
        let mut asked = Vec::new();
        let cases = [("a.json", 1), ("b.json", 2), ("c.json", 3), ("d.json", 4)];
        let failures = answer_every(cases, |number| {
            asked.push(number);
            assert_ne!(number, 3, "three is too many");
            (number, if number == 2 { 20 } else { number })
        })
        .unwrap_err();
        assert_eq!(asked, [1, 2, 3, 4], "past a wrong answer and a panic");
        assert_eq!(
            failures.to_string(),
            "2 of 4 cases were answered otherwise\n\
             b.json\n<<< expected\n2\n>>>\n<<< answered\n20\n>>>\n\
             c.json\n  panicked: assertion `left != right` failed: three is too many\n  \
             left: 3\n right: 3"
        );
        assert_eq!(format!("{failures:?}"), failures.to_string());
    }

    /// A value that writes itself one way, and another way when it is asked
    /// for its alternate form, as a JSON value does over several lines.
    #[derive(PartialEq)]
    struct Shown(&'static str);

    impl fmt::Display for Shown {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            if f.alternate() {
                write!(f, "{{\n  \"ok\": {:?}\n}}", self.0)
            } else {
                write!(f, "{{\"ok\":{:?}}}", self.0)
            }
        }
    }

    #[test]
    fn an_answer_is_shown_in_its_alternate_form_fenced_to_be_pasted() {
        let failures =
            answer_every([("a.json", ())], |()| (Shown("yes"), Shown("no"))).unwrap_err();
        assert_eq!(
            failures.to_string(),
            "1 of 1 cases were answered otherwise\n\
             a.json\n\
             <<< expected\n{\n  \"ok\": \"yes\"\n}\n>>>\n\
             <<< answered\n{\n  \"ok\": \"no\"\n}\n>>>"
        );
    }

    #[test]
    fn no_case_is_a_failure() {
        let none: [(&str, u8); 0] = [];
        assert_eq!(
            answer_every(none, |number| (number, number))
                .unwrap_err()
                .to_string(),
            "there was no case to answer"
        );
    }
}
