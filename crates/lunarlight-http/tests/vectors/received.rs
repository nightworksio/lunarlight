//! The `received/` cases: headers that came from elsewhere, as they are
//! printed by the set of headers that are shown.
//!
//! A case of `received/shown/` has `headers` in its `input`, each name and
//! value as it was received, and may have `shown`, what the set of shown
//! headers is made of: the standard one, or none where `none` is `true`,
//! each name of `with` added and then each of `without` taken away.
//! `expect` is `{ "ok": [[name, shown], …] }`, each header as it is printed,
//! or its kind where a name is refused: `name` or `credential`.

use lunarlight_http::withheld::shown_each;
use lunarlight_http::{Headers, ShownHeaders, ShownHeadersError};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// What a case makes its set of shown headers of.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Shown {
    none: bool,
    with: Vec<String>,
    without: Vec<String>,
}

impl Shown {
    /// The set, where no name of it is refused.
    fn read(&self) -> Result<ShownHeaders, ShownHeadersError> {
        let first = if self.none {
            ShownHeaders::NONE
        } else {
            ShownHeaders::default()
        };
        let added = self
            .with
            .iter()
            .try_fold(first, |shown, name| shown.with(name))?;
        self.without
            .iter()
            .try_fold(added, |shown, name| shown.without(name))
    }
}

/// The answer to a vector below `received/`. A case that makes no set is
/// received without one.
pub(crate) fn answer(input: &Input) -> Json {
    let headers = input.headers.clone().expect("the vector names headers");
    let headers = match input.shown.as_ref().map(Shown::read) {
        None => Headers::received(headers),
        Some(Ok(shown)) => Headers::received_showing(headers, &shown),
        Some(Err(refused)) => return json!({ "error": refused.kind() }),
    };
    let shown: Vec<(&str, String)> = shown_each(headers.iter()).collect();
    json!({ "ok": shown })
}
