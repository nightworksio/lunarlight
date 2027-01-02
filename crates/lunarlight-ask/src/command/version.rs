//! What is asked of versions: read, compared, and the moves of a bot's
//! message, none of which any service is asked.

use std::io::Read;

use lunarlight_problem::Problem;
use lunarlight_version::{
    Bumps, Limits, MOST_MESSAGE_BYTES, Scheme, Step, TagForm, Update, Version,
};
use serde_json::{Value, json};

use super::call::{Call, FORM, OfVersion, SCHEME};
use super::credential;
use super::explain::{missing, unasked, usage};

use crate::messages;

/// The schemes a version is read in.
const SCHEMES: [Scheme; 4] = [
    Scheme::SemVer,
    Scheme::Composer,
    Scheme::Pep440,
    Scheme::Tag,
];

/// What `call` is answered.
///
/// # Errors
///
/// Where a version, its scheme or the form of a tag is not written as one
/// is, and where a message is no bot's.
pub(super) fn answer(
    call: &Call,
    asked: OfVersion,
    input: &mut impl Read,
) -> Result<Value, Problem> {
    match asked {
        OfVersion::Read => {
            let scheme = scheme(call.word(0))?;
            let version = read(scheme, call.word(1))?;
            Ok(json!({
                "scheme": scheme.name(),
                "version": version.to_string(),
                "pre_release": version.is_pre_release(),
            }))
        }
        OfVersion::Compare => {
            let scheme = scheme(call.word(0))?;
            let (one, other) = (read(scheme, call.word(1))?, read(scheme, call.word(2))?);
            let (standing, step) = match call.one(FORM) {
                None => (one.against(&other), one.step(&other)),
                Some(form) => {
                    let form = TagForm::new(form).map_err(|error| unasked(&error))?;
                    (one.against_by(&other, &form), one.step_by(&other, &form))
                }
            };
            Ok(json!({
                "scheme": scheme.name(),
                "standing": standing.name(),
                "step": step.name(),
            }))
        }
        OfVersion::Bump => {
            let scheme = call.one(SCHEME).map(scheme).transpose()?;
            let bumps = match call.word(0) {
                "-" => Bumps::read(&credential::text(input, MOST_MESSAGE_BYTES)?),
                message => Bumps::read(message),
            };
            let bumps = bumps.ok_or_else(|| missing(&messages::explained_missing_bump()))?;
            Ok(json!({
                "group": bumps.group(),
                "declared": bumps.declared(),
                "complete": bumps.complete(),
                "left_out": bumps.left_out(),
                "updates": bumps
                    .updates()
                    .iter()
                    .map(|update| moved(update, scheme))
                    .collect::<Vec<_>>(),
            }))
        }
    }
}

/// The scheme named `name`.
fn scheme(name: &str) -> Result<Scheme, Problem> {
    SCHEMES
        .into_iter()
        .find(|scheme| scheme.name() == name)
        .ok_or_else(|| usage(&messages::explained_usage_scheme()))
}

/// `text` as a version of `scheme`.
fn read(scheme: Scheme, text: &str) -> Result<Version, Problem> {
    Version::read(scheme, text, &Limits::new()).map_err(|error| unasked(&error))
}

/// `update`, its step read in `scheme` where one is named, and else as
/// plain numbers, or as the bot says it where a version is not told.
fn moved(update: &Update, scheme: Option<Scheme>) -> Value {
    let bump = update.bump();
    let step = match scheme {
        Some(scheme) => bump.step(scheme, &Limits::new()),
        None => bump.size(),
    };
    json!({
        "package": bump.package(),
        "from": bump.from(),
        "to": bump.to(),
        "step": step.or_else(|| update.semver_step()).map(Step::name),
        "group": update.group(),
        "dependency_type": update.dependency_type(),
        "update_type": update.update_type(),
        "evidence": update.evidence().name(),
    })
}
