//! A vector as `vectors/README.md` defines one, and every vector of a
//! directory answered as one.
//!
//! Every runner reads a vector the same way: four keys and no other, its
//! component the directory it is in, and its case where it is. Written once
//! here, a runner says only what its `input` and `expect` are and how it
//! answers.

use std::fmt;
use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value as Json;

use super::{Failures, answer_each, read};

/// A vector, as `vectors/README.md` defines one: `input` and `expect` are
/// read as the runner's own types, and as JSON where it names none.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Vector<I = Json, E = Json> {
    /// The directory under `vectors/` it is in.
    pub component: String,
    /// Its path below that directory, without `.json`.
    pub case: String,
    /// What the component is handed.
    pub input: I,
    /// What it answers.
    pub expect: E,
}

/// The bounds a vector reads within, `{ "bytes", "depth" }`, where a
/// reader's limits are a number of bytes and a depth, as those
/// `lunarlight_lines::Limits` gives are.
///
/// Every such vector writes them alike, so a runner reads them as this and
/// sets them on its reader's own limits with [`Bounds::set`]:
///
/// ```
/// use lunarlight_testkit::vectors::Bounds;
///
/// #[derive(Debug, Default, PartialEq)]
/// struct Limits(usize, usize);
///
/// impl Limits {
///     fn bytes(self, bytes: usize) -> Self {
///         Self(bytes, self.1)
///     }
///
///     fn depth(self, depth: usize) -> Self {
///         Self(self.0, depth)
///     }
/// }
///
/// let given: Option<Bounds> = serde_json::from_str(r#"{ "bytes": 64, "depth": 2 }"#).unwrap();
/// assert_eq!(Bounds::set(given, Limits::bytes, Limits::depth), Limits(64, 2));
/// assert_eq!(Bounds::set(None, Limits::bytes, Limits::depth), Limits::default());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Bounds {
    /// The most bytes read.
    pub bytes: usize,
    /// The deepest read.
    pub depth: usize,
}

impl Bounds {
    /// The reader's own default limits, with the bytes and the depth
    /// `given` sets set on them by `bytes` and `depth`, the setters every
    /// `Limits` has; the default alone where the vector sets none.
    pub fn set<L: Default>(
        given: Option<Self>,
        bytes: impl FnOnce(L, usize) -> L,
        depth: impl FnOnce(L, usize) -> L,
    ) -> L {
        given.map_or_else(L::default, |bounds| {
            depth(bytes(L::default(), bounds.bytes), bounds.depth)
        })
    }
}

/// A refusal as the vectors of a reader of lines expect it: `{"error":
/// <kind>}`, with `"line"` where the refusal is on one.
///
/// A refusal of the whole text, one too long to read, is on no line, and a
/// vector leaves the key out rather than writing it as `null`, so a twin
/// whose error has no line expects the same.
///
/// ```
/// use lunarlight_testkit::vectors::error_on_line;
/// use serde_json::json;
///
/// assert_eq!(error_on_line("syntax", Some(3)), json!({ "error": "syntax", "line": 3 }));
/// assert_eq!(error_on_line("too_large", None), json!({ "error": "too_large" }));
/// ```
#[must_use]
pub fn error_on_line(kind: &str, line: Option<usize>) -> Json {
    let mut refused = serde_json::Map::from_iter([("error".to_owned(), Json::from(kind))]);
    if let Some(line) = line {
        refused.insert("line".to_owned(), Json::from(line));
    }
    Json::Object(refused)
}

/// Answers every vector under `directory`, the vectors of `component`, as
/// [`answer_every`](super::answer_every) answers its cases: `answer` is
/// handed each as a [`Vector`] and gives what it expects and what was
/// answered, in that order.
///
/// A vector that is not one, whose `component` is not `component` or whose
/// `case` is not where it is, is answered otherwise, by its case, and the
/// others still run. The directory is read when the test runs, as
/// [`read`] reads it, and a runner names it from its own manifest's:
///
/// ```no_run
/// use lunarlight_testkit::vectors::{Vector, answer_vectors};
///
/// let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/lines");
/// answer_vectors(directory, "lines", |vector: Vector| {
///     (vector.expect, vector.input)
/// })
/// .unwrap();
/// ```
///
/// # Errors
///
/// When the directory cannot be read as [`read`] reads it, there is no
/// vector in it, or a vector was answered otherwise.
pub fn answer_vectors<I, E, T>(
    directory: impl AsRef<Path>,
    component: &str,
    answer: impl FnMut(Vector<I, E>) -> (T, T),
) -> Result<usize, Failures>
where
    I: DeserializeOwned,
    E: DeserializeOwned,
    T: PartialEq + fmt::Display,
{
    answer_vectors_with(directory, component, |_, text| Some(text), answer)
}

/// [`answer_vectors`], where `prepare` is handed each vector's case and its
/// text first, and gives the text that is read as the vector, or `None`
/// for a case this build does not answer, which is passed over and not
/// counted.
///
/// A component whose vectors have seams takes them out here, with
/// [`without_seams`](super::without_seams); one whose cases need a feature
/// passes over those the build was not given:
///
/// ```no_run
/// use lunarlight_testkit::vectors::{Vector, answer_vectors_with, without_seams};
///
/// let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/oauth");
/// answer_vectors_with(
///     directory,
///     "oauth",
///     |case, text| {
///         let answered = cfg!(feature = "vendors") || !case.starts_with("vendors/");
///         answered.then(|| without_seams(&text))
///     },
///     |vector: Vector| (vector.expect, vector.input),
/// )
/// .unwrap();
/// ```
///
/// # Errors
///
/// As [`answer_vectors`].
pub fn answer_vectors_with<I, E, T>(
    directory: impl AsRef<Path>,
    component: &str,
    mut prepare: impl FnMut(&str, String) -> Option<String>,
    mut answer: impl FnMut(Vector<I, E>) -> (T, T),
) -> Result<usize, Failures>
where
    I: DeserializeOwned,
    E: DeserializeOwned,
    T: PartialEq + fmt::Display,
{
    let cases = read(directory)?.into_iter().filter_map(|(case, text)| {
        let text = prepare(&case, text)?;
        Some((case.clone(), (case, text)))
    });
    answer_each(cases, |(case, text)| {
        let vector = held(component, &case, &text)?;
        Ok(answer(vector))
    })
}

/// The vector `text` is, held to the `component` and the `case` its place
/// says it is.
fn held<I, E>(component: &str, case: &str, text: &str) -> Result<Vector<I, E>, String>
where
    I: DeserializeOwned,
    E: DeserializeOwned,
{
    let vector: Vector<I, E> =
        serde_json::from_str(text).map_err(|error| format!("is no vector: {error}"))?;
    if vector.component != component {
        return Err(format!(
            "says it is of `{}`, in the vectors of `{component}`",
            vector.component
        ));
    }
    if vector.case != case {
        return Err(format!(
            "says it is `{}`, where it is `{case}`",
            vector.case
        ));
    }
    Ok(vector)
}
