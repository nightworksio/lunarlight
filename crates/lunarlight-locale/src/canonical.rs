//! The canonical form of a tag.

use crate::cldr::find;
use crate::{Tag, registry};

impl Tag {
    /// The one form of the tags that mean the same (RFC 5646, 4.5): each
    /// deprecated subtag replaced by its successor, an extended language
    /// alone, and the extensions in order.
    ///
    /// `iw` is `he`, `zh-yue` is `yue`, and `en-BU` is `en-MM`. Making a
    /// canonical tag canonical changes nothing. A tag stays as it is where
    /// its canonical form would be longer than [`Tag::MOST_BYTES`].
    #[must_use]
    pub fn canonical(&self) -> Self {
        let text = replaced(self);
        find(registry::TAGS, &text)
            .unwrap_or(&text)
            .parse()
            .unwrap_or_else(|_| self.clone())
    }
}

/// The tag in lower case, with each of its parts replaced. The whole is
/// looked up after its parts, because a replaced part may leave a tag that
/// is deprecated as a whole.
fn replaced(tag: &Tag) -> String {
    let lower = |part: Option<&str>| part.map(str::to_ascii_lowercase);
    let (language, extlang) = match (lower(tag.language()), lower(tag.extlang())) {
        (Some(language), Some(extlang)) if registry::extends(&language, &extlang) => {
            (Some(extlang), None)
        }
        as_written => as_written,
    };

    let mut variants = Vec::new();
    for variant in tag.variants() {
        let variant = current(registry::VARIANTS, variant.to_ascii_lowercase());
        if !variants.contains(&variant) {
            variants.push(variant);
        }
    }

    let mut subtags = Vec::new();
    subtags.extend(language.map(|language| current(registry::LANGUAGES, language)));
    subtags.extend(extlang);
    subtags.extend(lower(tag.script()));
    subtags.extend(lower(tag.region()).map(|region| current(registry::REGIONS, region)));
    subtags.extend(variants);
    subtags.extend(sorted(tag.extensions()));
    subtags.extend(lower(tag.rest()));
    subtags.join("-")
}

/// What `subtag` is called, by the replacements `among`.
fn current(among: &'static str, subtag: String) -> String {
    find(among, &subtag).map_or(subtag, str::to_owned)
}

/// Each extension with its contents, in the order of their letters.
fn sorted(extensions: Option<&str>) -> Vec<String> {
    let mut sorted: Vec<String> = Vec::new();
    for subtag in extensions.into_iter().flat_map(|text| text.split('-')) {
        match sorted.last_mut().filter(|_| subtag.len() > 1) {
            Some(extension) => {
                extension.push('-');
                extension.push_str(subtag);
            }
            None => sorted.push(subtag.to_owned()),
        }
    }
    sorted.sort_unstable();
    sorted
}

#[cfg(test)]
mod tests;
