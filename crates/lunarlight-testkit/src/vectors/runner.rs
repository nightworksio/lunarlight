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
    mut answer: impl FnMut(Vector<I, E>) -> (T, T),
) -> Result<usize, Failures>
where
    I: DeserializeOwned,
    E: DeserializeOwned,
    T: PartialEq + fmt::Display,
{
    let cases = read(directory)?
        .into_iter()
        .map(|(case, text)| (case.clone(), (case, text)));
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
