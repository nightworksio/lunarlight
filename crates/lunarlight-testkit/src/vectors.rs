//! The shared vectors, answered one case at a time.
//!
//! A component's runner reads every vector of its directory, answers each, and
//! compares the answer with what the vector expects. A runner that stops at the
//! first wrong answer hides the others, and a change to an engine often moves
//! several at once. So [`answer_every`] answers every case, a case that panics
//! among them, and fails once, naming each that was answered otherwise.
//!
//! A runner finds its vectors with [`read`], or [`files`] where a vector's
//! input is a file beside it, which read its whole directory when the test
//! runs, and hands the cases here. A binding's runner reads them with
//! [`shared`], which passes over a directory the crate alone answers. A
//! runner whose vectors are JSON hands its directory to `answer_vectors`,
//! behind the feature `vectors`, which reads each as a `Vector` of the
//! runner's own types and holds it to its component and its case, or to
//! `answer_vectors_with`, which first hands it each vector's text: to take
//! out its seams with [`without_seams`], or to pass over a case the build
//! does not answer; a vector's bounds of bytes and depth it reads as one
//! `Bounds`. The architecture rules check that every runner does. A
//! runner of a reader of lines writes a refusal and the line it is on with
//! `error_on_line`. A runner whose vectors describe a value rather
//! than write it out reads its answers back with [`described`], behind the
//! feature of that name. A runner of a crate that writes requests answers
//! a case it refuses as a `Refused`, behind the features `http` and
//! `vectors`: by the crate's error, or by a header of its request that no
//! client sends. A runner of a crate that reads a listing back by a poll
//! reads the cursor a case hands it as a `PollCursor`, and writes the one
//! the poll left with `PollCursor::written` and the conditional headers of
//! its first request with `conditional_headers`, behind the same two
//! features. A runner of a crate that reads a service's answers reads the
//! answer a case writes as an `Answered`, behind them too, and is handed
//! the response it is.
//!
//! ```
//! use lunarlight_testkit::vectors::answer_every;
//!
//! let cases = [("double/two.json", (2, 4)), ("double/three.json", (3, 6))];
//! let answered = answer_every(cases, |(input, expect)| (expect, input * 2)).unwrap();
//! assert_eq!(answered, 2);
//! ```

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

#[cfg(all(feature = "http", feature = "vectors"))]
mod answered;
#[cfg(feature = "described")]
pub mod described;
#[cfg(all(feature = "http", feature = "vectors"))]
mod poll;
#[cfg(all(feature = "http", feature = "vectors"))]
mod refused;
#[cfg(feature = "vectors")]
mod runner;

#[cfg(all(feature = "http", feature = "vectors"))]
pub use answered::Answered;
#[cfg(all(feature = "http", feature = "vectors"))]
pub use poll::{PollCursor, conditional_headers};
#[cfg(all(feature = "http", feature = "vectors"))]
pub use refused::Refused;
#[cfg(feature = "vectors")]
pub use runner::{Bounds, Vector, answer_vectors, answer_vectors_with, error_on_line};

use crate::golden::{read as read_file, walk};
use crate::round_trip::guarded;

/// Every vector under `directory`, each as its case and its text, in the
/// order of their cases.
///
/// A case is the file's path under `directory`, without `.json` and with
/// `/` between its parts: `map/crlf` for `map/crlf.json`. Only `.json`
/// files are vectors, so a directory's `README.md` is passed over, and so is
/// a file whose name starts with a dot.
///
/// The directory is read when the test runs, not when it is built, so a
/// vector added since the last build is answered with the others, and the
/// published crate builds nothing from outside its package. A runner names
/// its directory from its own manifest's:
///
/// ```no_run
/// use lunarlight_testkit::vectors::read;
///
/// let vectors = read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/lines")).unwrap();
/// ```
///
/// # Errors
///
/// When the directory or a file under it cannot be read, a vector is not
/// UTF-8, the directories are more than 16 deep, or they hold more than
/// 4096 files.
pub fn read(directory: impl AsRef<Path>) -> Result<Vec<(String, String)>, Failures> {
    let directory = directory.as_ref();
    let json = |name: &str| {
        Path::new(name)
            .extension()
            .is_some_and(|kind| kind == "json")
    };
    let mut vectors = Vec::new();
    for (name, bytes) in under(directory, json)? {
        let text = String::from_utf8(bytes)
            .map_err(|_| failed(directory, &format!("`{name}` is not UTF-8")))?;
        let case = name.strip_suffix(".json").unwrap_or(&name).to_owned();
        vectors.push((case, text));
    }
    Ok(vectors)
}

/// The seam a vector's text holds where a secret scanner would otherwise
/// read an invented credential as a real one, in the components whose own
/// README says so, as `vectors/README.md` defines it.
pub const SEAM: &str = "<>";

/// `text` without its [`SEAM`]s, as every implementation reads a vector of
/// a component that has them, before it reads the input or the answer.
#[must_use]
pub fn without_seams(text: &str) -> String {
    text.replace(SEAM, "")
}

/// The bytes `hex` writes, two hex digits of either case for each, as a
/// vector writes bytes under a key that says so (`vectors/README.md`), or
/// `None` where it is not hex of whole bytes.
///
/// ```
/// use lunarlight_testkit::vectors::unhex;
///
/// assert_eq!(unhex("00ff7Fa0"), Some(vec![0, 255, 127, 160]));
/// assert_eq!(unhex("abc"), None);
/// ```
#[must_use]
pub fn unhex(hex: &str) -> Option<Vec<u8>> {
    lunarlight_encoding::decode_hex(hex)
}

/// `bytes` in hex, two lowercase digits for each, as a vector writes the
/// bytes it expects, so an answer is compared with it as text.
///
/// ```
/// use lunarlight_testkit::vectors::{hex, unhex};
///
/// assert_eq!(hex(&[0, 255, 127, 160]), "00ff7fa0");
/// assert_eq!(unhex(&hex(b"any bytes")), Some(b"any bytes".to_vec()));
/// ```
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    lunarlight_encoding::encode_hex(bytes)
}

/// `text` as the JSON string a vector holds it as, in printable ASCII as
/// the files are written: each other character escaped as `\u` and its
/// UTF-16 code units. A runner compares the texts it answers in this form,
/// so that where two answers differ by a character nobody sees, the
/// difference is seen.
///
/// ```
/// use lunarlight_testkit::vectors::quoted;
///
/// assert_eq!(quoted("caf\u{e9}\n"), r#""caf\u00e9\n""#);
/// ```
#[cfg(feature = "vectors")]
#[must_use]
pub fn quoted(text: &str) -> String {
    use std::fmt::Write as _;
    let mut held = String::new();
    for character in serde_json::Value::from(text).to_string().chars() {
        if character.is_ascii() && !character.is_ascii_control() {
            held.push(character);
        } else {
            for unit in character.encode_utf16(&mut [0; 2]) {
                // Writing into a `String` does not fail.
                let _ = write!(held, "\\u{unit:04x}");
            }
        }
    }
    held
}

/// The file that marks a directory of vectors the crate alone answers, and
/// says why: a binding or a twin passes over every vector below it.
pub const CRATE_ONLY: &str = "CRATE-ONLY.md";

/// The start of the name of the file that marks a directory of vectors one
/// carrier passes over, `PASSED-OVER-BY-<carrier>.md`, and says why: that
/// carrier passes over every vector below it, and every other one answers
/// them. `BRIDGE` is the bridge's, which the C ABI, Python, Go, Swift, the
/// JVM and WIT carry a component over.
pub const PASSED_OVER_BY: &str = "PASSED-OVER-BY-";

/// Every vector under `directory` a binding answers: those [`read`] reads,
/// but for each below a directory that holds a [`CRATE_ONLY`] file. The
/// directories that mark themselves are passed over by every binding and
/// twin alike, so none of them lists them again.
///
/// # Errors
///
/// As [`read`].
pub fn shared(directory: impl AsRef<Path>) -> Result<Vec<(String, String)>, Failures> {
    passed_over(directory.as_ref(), &[CRATE_ONLY.to_owned()])
}

/// Every vector under `directory` that `carrier` answers: those [`shared`]
/// reads, but for each below a directory that holds a
/// `PASSED-OVER-BY-<carrier>.md` too, as [`PASSED_OVER_BY`] names it. What
/// one carrier passes over is marked where the vectors are, so its runner
/// keeps no list of its own.
///
/// # Errors
///
/// As [`read`].
pub fn carried(
    directory: impl AsRef<Path>,
    carrier: &str,
) -> Result<Vec<(String, String)>, Failures> {
    let marker = format!("{PASSED_OVER_BY}{carrier}.md");
    passed_over(directory.as_ref(), &[CRATE_ONLY.to_owned(), marker])
}

/// Every vector under `directory` [`read`] reads, but for each below a
/// directory that holds a file named one of `markers`.
fn passed_over(directory: &Path, markers: &[String]) -> Result<Vec<(String, String)>, Failures> {
    let mut found = BTreeMap::new();
    walk(directory, "", 0, &mut found).map_err(|why| failed(directory, &why))?;
    let marked: Vec<&str> = found
        .keys()
        .filter_map(|name| {
            markers
                .iter()
                .find_map(|marker| name.strip_suffix(marker.as_str()))
        })
        .filter(|below| below.is_empty() || below.ends_with('/'))
        .collect();
    let vectors = read(directory)?;
    Ok(vectors
        .into_iter()
        .filter(|(case, _)| !marked.iter().any(|below| case.starts_with(below)))
        .collect())
}

/// Every file under `directory`, each as its path under it and its bytes,
/// in the order of their paths, for the vectors whose input is a file of
/// its own beside them.
///
/// A path has `/` between its parts and keeps its extension. A file whose
/// name starts with a dot is passed over. It is read when the test runs, as
/// [`read`] reads.
///
/// # Errors
///
/// When the directory or a file under it cannot be read, the directories
/// are more than 16 deep, or they hold more than 4096 files.
pub fn files(directory: impl AsRef<Path>) -> Result<Vec<(String, Vec<u8>)>, Failures> {
    under(directory.as_ref(), |_| true)
}

/// The files under `directory` whose path `wanted` takes, with their bytes.
fn under(
    directory: &Path,
    wanted: impl Fn(&str) -> bool,
) -> Result<Vec<(String, Vec<u8>)>, Failures> {
    let mut found = BTreeMap::new();
    walk(directory, "", 0, &mut found).map_err(|why| failed(directory, &why))?;
    let mut files = Vec::new();
    for (name, path) in found {
        if wanted(&name) {
            let bytes = read_file(&path).map_err(|why| failed(directory, &why))?;
            files.push((name, bytes));
        }
    }
    Ok(files)
}

/// Why `directory` could not be read.
fn failed(directory: &Path, why: &str) -> Failures {
    Failures(format!("`{}`: {why}", directory.display()))
}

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
    answer_each(cases, |case| Ok(answer(case)))
}

/// [`answer_every`], where a case can be refused before it is answered, by
/// the words `answer` gives for it: a vector that cannot be read, or that
/// is not where it says it is. A refused case is answered otherwise.
pub(crate) fn answer_each<N, C, T>(
    cases: impl IntoIterator<Item = (N, C)>,
    mut answer: impl FnMut(C) -> Result<(T, T), String>,
) -> Result<usize, Failures>
where
    N: fmt::Display,
    T: PartialEq + fmt::Display,
{
    let mut answered = 0_usize;
    let mut wrong = Vec::new();
    for (name, case) in cases {
        answered = answered.saturating_add(1);
        match guarded(|| answer(case)) {
            Ok(Ok((expected, given))) if expected == given => {}
            Ok(Ok((expected, given))) => wrong.push(format!(
                "{name}\n<<< expected\n{expected:#}\n>>>\n<<< answered\n{given:#}\n>>>"
            )),
            Ok(Err(refused)) => wrong.push(format!("{name}\n  {refused}")),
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

impl Failures {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "vectors_failed"
    }
}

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
    #[cfg(feature = "vectors")]
    #[test]
    fn a_character_outside_printable_ascii_is_quoted_as_a_vector_writes_it() {
        assert_eq!(quoted("a\"b\n"), r#""a\"b\n""#);
        assert_eq!(
            quoted("\u{e9} \u{202e} \u{1f469} \u{7f}"),
            r#""\u00e9 \u202e \ud83d\udc69 \u007f""#
        );
        assert_eq!(quoted(""), r#""""#);
    }

    #[test]
    fn hex_of_whole_bytes_is_its_bytes_and_any_other_text_none() {
        assert_eq!(unhex(""), Some(Vec::new()));
        assert_eq!(unhex("00ff7Fa0"), Some(vec![0, 255, 127, 160]));
        for wrong in ["0", "abc", "zz", "+1", "-1", "0g", " 1"] {
            assert_eq!(unhex(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn bytes_are_written_in_lowercase_hex_and_read_back() {
        assert_eq!(hex(&[]), "");
        assert_eq!(hex(&[0x00, 0x0f, 0xf0, 0xff, 0x7f, 0xa0]), "000ff0ff7fa0");
        let every: Vec<u8> = (0..=u8::MAX).collect();
        let written = hex(&every);
        assert_eq!(written.len(), 512);
        assert_eq!(unhex(&written), Some(every));
    }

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
        assert_eq!(failures.kind(), "vectors_failed");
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
        assert_eq!(Shown("yes").to_string(), r#"{"ok":"yes"}"#);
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
