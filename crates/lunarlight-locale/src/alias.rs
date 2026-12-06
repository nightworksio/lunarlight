//! A tag in the canonical form of UTS #35 (its Annex C), from CLDR's
//! aliases.
//!
//! This is not the canonical form of RFC 5646 that [`Tag::canonical`]
//! gives. CLDR also replaces a code of three letters where one of two exists
//! (`eng` is `en`), an individual language by its macrolanguage (`cmn` is
//! `zh`), and a legacy one by what it meant (`sh` is `sr-Latn`).

use crate::{Tag, TagError, cldr, registry};

/// The most times rules are applied to one tag. CLDR's rules end well
/// before it, and a test holds that: it is there so that no data can make a
/// tag loop.
const ROUNDS: usize = 16;

/// A tag as UTS #35 takes it apart: its language, script, region and
/// variants, and what follows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Id {
    /// The language, which is none for `und`.
    pub(crate) language: Option<String>,
    pub(crate) script: Option<String>,
    pub(crate) region: Option<String>,
    /// In alphabetical order, each once.
    pub(crate) variants: Vec<String>,
    /// The extensions and what is for private use, as they are written.
    pub(crate) rest: Option<String>,
}

impl Id {
    /// The parts of `tag`, which the grammar reads.
    fn of(tag: &Tag) -> Result<Self, TagError> {
        // An extended language is the language itself (RFC 5646, 4.5,
        // step 3): `zh-yue` is `yue`.
        let language = match (tag.language(), tag.extlang()) {
            (Some(language), Some(extlang)) if registry::extends(language, extlang) => extlang,
            (_, Some(extlang)) => {
                return Err(TagError::Unregistered {
                    subtag: extlang.to_owned(),
                });
            }
            (language, None) => language.unwrap_or("und"),
        };
        let mut variants: Vec<String> = tag.variants().map(str::to_owned).collect();
        variants.sort_unstable();
        let rest: Vec<&str> = [tag.extensions(), tag.private_use()]
            .into_iter()
            .flatten()
            .collect();
        Ok(Self {
            language: Some(language.to_owned()).filter(|language| language != "und"),
            script: tag.script().map(str::to_owned),
            region: tag.region().map(str::to_owned),
            variants,
            rest: Some(rest.join("-")).filter(|rest| !rest.is_empty()),
        })
    }

    /// The tag these parts are, with `und` for no language.
    pub(crate) fn tag(&self) -> Result<Tag, TagError> {
        let mut subtags = vec![self.language.as_deref().unwrap_or("und")];
        subtags.extend(self.script.as_deref());
        subtags.extend(self.region.as_deref());
        subtags.extend(self.variants.iter().map(String::as_str));
        subtags.extend(self.rest.as_deref());
        subtags.join("-").parse()
    }

    /// Each subtag a rule may match, in the order of a languageId.
    fn subtags(&self) -> Vec<(Field, &str)> {
        let mut subtags = Vec::new();
        subtags.extend(self.language.as_deref().map(|one| (Field::Language, one)));
        subtags.extend(self.script.as_deref().map(|one| (Field::Script, one)));
        subtags.extend(self.region.as_deref().map(|one| (Field::Region, one)));
        subtags.extend(
            self.variants
                .iter()
                .map(|one| (Field::Variant, one.as_str())),
        );
        subtags
    }
}

/// Which part of a languageId a subtag is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Language,
    Script,
    Region,
    Variant,
}

/// The parts of `tag` in CLDR's canonical form.
///
/// A whole tag that is no languageId, such as `i-klingon`, is replaced
/// first. Then the first rule whose subtags the tag has is applied, and
/// again, until no rule is left. What a tag holds after its variants is
/// kept as it is written.
///
/// # Errors
///
/// [`TagError::Unregistered`] for an extended language that is not one of
/// the tag's language, [`TagError::Malformed`] for a script after a first
/// subtag of four letters, which is a script too, and [`TagError::TooLong`]
/// where `und-` before it makes the tag too long.
pub(crate) fn canonical(tag: &Tag) -> Result<Id, TagError> {
    let tag: Tag = match cldr::legacy(&tag.as_str().to_ascii_lowercase()) {
        Some(replacement) => replacement.parse()?,
        None => tag.regular()?,
    };
    // A first subtag of four letters is a script (Annex C, 5).
    let tag = match tag.language() {
        Some(language) if language.len() == 4 => format!("und-{tag}").parse()?,
        _ => tag,
    };
    let mut id = Id::of(&tag)?;
    for _ in 0..ROUNDS {
        let Some(next) = replaced(&id) else {
            break;
        };
        id = next;
    }
    Ok(id)
}

/// `id` with the first rule that matches it applied, or none if none does.
fn replaced(id: &Id) -> Option<Id> {
    let (typed, replacement) = first(id)?;
    let has = |field| typed.iter().any(|(named, _)| *named == field);
    let mut choices = replacement.split(',');
    let mut chosen = choices.next()?;
    if let Some(likely) = choices.next().and_then(|_| likely_region(id)) {
        // A region that was split takes the one where the language is
        // most likely spoken, when it is one of them (the Territory
        // Exception).
        chosen = replacement
            .split(',')
            .find(|choice| choice.strip_prefix("und-") == Some(likely.as_str()))
            .unwrap_or(chosen);
    }
    let with = Id::of(&chosen.parse().ok()?).ok()?;
    let field = |field, source: &Option<String>, with: &Option<String>| {
        if has(field) {
            with.clone()
        } else {
            source.clone().or_else(|| with.clone())
        }
    };
    let mut variants: Vec<String> = id
        .variants
        .iter()
        .filter(|variant| !typed.contains(&(Field::Variant, variant.as_str())))
        .cloned()
        .collect();
    if has(Field::Variant) || variants.is_empty() {
        variants.extend(with.variants);
    }
    variants.sort_unstable();
    variants.dedup();
    Some(Id {
        language: field(Field::Language, &id.language, &with.language),
        script: field(Field::Script, &id.script, &with.script),
        region: field(Field::Region, &id.region, &with.region),
        variants,
        rest: id.rest.clone(),
    })
}

/// The first rule that matches `id`, with the subtags of its type, in the
/// order of UTS #35: a rule with more subtags first, then one with a
/// language, a script, a region, and the variants in alphabetical order.
///
/// No rule has more than two subtags, which the data's generator holds, so
/// the pairs of the tag's subtags are asked for and then each one alone.
/// Taken in the order of the tag's subtags, that is the order of the rules.
fn first(id: &Id) -> Option<(Vec<(Field, &str)>, &'static str)> {
    let subtags = id.subtags();
    let count = subtags.len();
    let pairs = (0..count).flat_map(|one| (one + 1..count).map(move |other| vec![one, other]));
    let singles = (0..count).map(|one| vec![one]);
    pairs.chain(singles).find_map(|chosen| {
        let typed: Vec<(Field, &str)> = chosen
            .into_iter()
            .filter_map(|at| subtags.get(at).copied())
            .collect();
        let mut key = vec!["und"];
        for (field, subtag) in &typed {
            if *field == Field::Language {
                key.clear();
            }
            key.push(subtag);
        }
        cldr::rule(&key.join("-").to_ascii_lowercase()).map(|replacement| (typed, replacement))
    })
}

/// The region CLDR finds likely for the language and script of `id`.
fn likely_region(id: &Id) -> Option<String> {
    let language = id.language.as_deref().unwrap_or("und");
    let with_script = id
        .script
        .as_ref()
        .map(|script| format!("{language}-{script}"));
    with_script
        .and_then(|key| cldr::likely(&key))
        .or_else(|| cldr::likely(language))
        .map(|likely| likely.region)
}

#[cfg(test)]
mod tests;
