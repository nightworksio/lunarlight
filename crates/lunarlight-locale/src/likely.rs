//! The subtags a tag leaves out, which CLDR finds likely (UTS #35, Likely
//! Subtags).

use crate::alias::{self, Id};
use crate::{Tag, TagError, cldr};

impl Tag {
    /// The tag with the script and region it leaves out, and its language
    /// if it is `und`, as CLDR finds them likely: `en` is `en-Latn-US`,
    /// `zh-TW` is `zh-Hant-TW`, and `und-Cyrl` is `ru-Cyrl-RU`.
    ///
    /// This is Add Likely Subtags of UTS #35. The tag is first made
    /// canonical as CLDR's aliases say, which is more than
    /// [`Tag::canonical`] does: `iw` is `he` and `sh` is `sr-Latn`, and the
    /// script `Zzzz` and the region `ZZ`, which say nothing, are left out.
    /// A subtag the tag has is never changed, so `en-Cyrl` is `en-Cyrl-US`.
    /// The variants are put in alphabetical order, and what follows them is
    /// kept as it is written.
    ///
    /// ```
    /// use lunarlight_locale::Tag;
    ///
    /// let tag: Tag = "zh-TW".parse()?;
    /// assert_eq!(tag.maximize()?.as_str(), "zh-Hant-TW");
    /// # Ok::<(), lunarlight_locale::TagError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`TagError::NoLikelySubtags`] for a language CLDR knows nothing of,
    /// unless the tag has its script and region already.
    /// [`TagError::Unregistered`] for an extended language that is not one
    /// of the tag's language, and [`TagError::TooLong`] where the tag would
    /// be longer than [`Tag::MOST_BYTES`].
    pub fn maximize(&self) -> Result<Self, TagError> {
        maximized(&alias::canonical(self)?)?.tag()
    }

    /// The shortest tag that [`maximize`](Tag::maximize) gives the same tag
    /// for: `en-Latn-US` is `en`, `zh-Hant-TW` is `zh-TW`, and `zh-Hans-CN`
    /// is `zh`.
    ///
    /// This is Remove Likely Subtags of UTS #35, which keeps the region
    /// rather than the script where either would do, as CLDR does by
    /// default: `zh-Hant` is `zh-TW`. The variants and what follows them are
    /// kept as `maximize` keeps them.
    ///
    /// ```
    /// use lunarlight_locale::Tag;
    ///
    /// let tag: Tag = "zh-Hant".parse()?;
    /// assert_eq!(tag.minimize()?.as_str(), "zh-TW");
    /// # Ok::<(), lunarlight_locale::TagError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As [`maximize`](Tag::maximize).
    pub fn minimize(&self) -> Result<Self, TagError> {
        let max = maximized(&alias::canonical(self)?)?;
        let trials = [
            (None, None),
            (None, max.region.clone()),
            (max.script.clone(), None),
        ];
        for (script, region) in trials {
            let trial = Id {
                language: max.language.clone(),
                script,
                region,
                variants: Vec::new(),
                rest: None,
            };
            // A part of a canonical tag is canonical, so the trial is only
            // looked up.
            if maximized(&trial).is_ok_and(|found| same(&found, &max)) {
                return Id {
                    variants: max.variants,
                    rest: max.rest,
                    ..trial
                }
                .tag();
            }
        }
        max.tag()
    }
}

/// `id`, which is canonical, with the subtags it leaves out filled in from
/// the first of its language with its script and region, with its script,
/// with its region, and alone, that CLDR has.
fn maximized(id: &Id) -> Result<Id, TagError> {
    let script = id.script.clone().filter(|script| script != "Zzzz");
    let region = id.region.clone().filter(|region| region != "ZZ");
    // A script and a region that say something are the tag's own, as they
    // are written.
    if id.language.is_some() && script.is_some() && region.is_some() {
        return Ok(id.clone());
    }
    let language = id.language.as_deref().unwrap_or("und");
    let lookups = [
        (script.as_deref(), region.as_deref()),
        (script.as_deref(), None),
        (None, region.as_deref()),
        (None, None),
    ];
    let found = lookups
        .into_iter()
        .find_map(|(script, region)| {
            let mut key = vec![language];
            key.extend(script);
            key.extend(region);
            cldr::likely(&key.join("-"))
        })
        .ok_or_else(|| TagError::NoLikelySubtags {
            language: language.to_owned(),
        })?;
    Ok(Id {
        language: id
            .language
            .clone()
            .or_else(|| Some(found.language).filter(|language| language != "und")),
        script: script.or(Some(found.script)),
        region: region.or(Some(found.region)),
        ..id.clone()
    })
}

/// Whether two tags have the same language, script and region.
fn same(one: &Id, other: &Id) -> bool {
    (&one.language, &one.script, &one.region) == (&other.language, &other.script, &other.region)
}

#[cfg(test)]
mod tests;
