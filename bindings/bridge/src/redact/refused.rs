//! A refusal a host makes itself, told as the engine tells it.

use lunarlight_redact::{Leak, RuleError, TooMany};
use serde::Deserialize;

use super::failed;
use crate::failure::{Failure, read};

/// What a refusal a host makes itself is about, as JSON describes it:
/// `{ "marker" }`, or `{ "name", "reason" }` of a shape's pattern.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct About {
    #[serde(default)]
    marker: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    reason: String,
}

/// The refusal of `kind` about what `about` describes, `{ "marker" }` or
/// `{ "name", "reason" }` as JSON, as the engine tells it: the same kind,
/// message and detail, for a host that makes one itself, as a PHP caller
/// constructs one. Its kind is `marker`, `pattern`, `known`, `replacement` or `marker_key`,
/// of rules that cannot be made; `too_many`, of a value with more values
/// than are read; or `leak`, of a text that holds a known secret.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where the engine has no refusal of
/// `kind`, or where `about` is not JSON of that shape.
pub fn refused(kind: &str, about: &str) -> Result<Failure, Failure> {
    let About {
        marker,
        name,
        reason,
    } = read(about)?;
    Ok(match kind {
        "marker" => failed(RuleError::Marker { marker }),
        "pattern" => failed(RuleError::Pattern { name, reason }),
        "known" => failed(RuleError::Known),
        "replacement" => failed(RuleError::Replacement),
        "marker_key" => failed(RuleError::MarkerKey),
        "too_many" => Failure::new(TooMany.kind(), TooMany),
        "leak" => Failure::new(Leak.kind(), Leak),
        _ => {
            return Err(Failure::new(
                Failure::REQUEST,
                "the engine refuses no rule and no text for a reason of that name",
            ));
        }
    })
}
