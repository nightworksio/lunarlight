//! What CLDR calls a language, in English and in that language, and the
//! language a name is of, from `data/names.txt`.
//!
//! The names are each language CLDR names in English: some seven hundred,
//! with the languages it names with a script or a region, as `zh-Hant` and
//! `pt-BR`. Names in every other language would be a hundred times as
//! large, and a program carries this file whole.

use crate::Tag;
use crate::cldr::{find, line};

/// The names.
const NAMES: &str = include_str!("../data/names.txt");

/// The key of each language, in the order of their bytes.
const KEYS: &str = line(NAMES, "keys");

/// The English name of each key, in their order, with `|` between them.
const ENGLISH: &str = line(NAMES, "english");

/// The name of each key in its own language, likewise, or nothing.
const OWN: &str = line(NAMES, "own");

/// What each character that is not ASCII is matched as, where that is
/// other characters.
const FOLD: &str = line(NAMES, "fold");

impl Tag {
    /// What CLDR calls the language in English: `Dutch` for `nl`, `Flemish`
    /// for `nl-BE`, and `Traditional Chinese` for `zh-Hant-TW`.
    ///
    /// The tag is first made [`canonical`](Tag::canonical), so `iw` is
    /// named as `he` is. Its name is CLDR's for the first of its language
    /// with its script and region, with its region, with its script, and
    /// alone, that CLDR names, as UTS #35 finds a locale's display name.
    /// A region CLDR does not name the language with is left unsaid: no
    /// name of a region is carried. A tag without a language, as `x-ours`,
    /// has no name.
    ///
    /// ```
    /// use lunarlight_locale::Tag;
    ///
    /// assert_eq!("pt-BR".parse::<Tag>()?.english_name(), Some("Brazilian Portuguese"));
    /// assert_eq!("nl-SR".parse::<Tag>()?.english_name(), Some("Dutch"));
    /// # Ok::<(), lunarlight_locale::TagError>(())
    /// ```
    #[must_use]
    pub fn english_name(&self) -> Option<&'static str> {
        name(ENGLISH, self)
    }

    /// What CLDR calls the language in that language: `Nederlands` for
    /// `nl`, and `français` for `fr`, in lower case as CLDR writes it.
    ///
    /// It is found as [`english_name`](Tag::english_name) is, and a
    /// language CLDR has no locale of, as `tl`, has none.
    #[must_use]
    pub fn own_name(&self) -> Option<&'static str> {
        name(OWN, self)
    }

    /// The language `name` is the English or the own name of, as CLDR names
    /// it: `nl` for `Dutch` and for `Nederlands`, `pt-BR` for `Brazilian
    /// Portuguese`.
    ///
    /// A name is matched without its case and its accents, so `NORSK BOKMAL`
    /// is `nb`. Each character is folded as `data/README.md` says, which
    /// every implementation does with the same table, and the name must be
    /// the whole of `name`: the spaces around it are the caller's to take
    /// away. No two languages have a name that folds the same.
    ///
    /// ```
    /// use lunarlight_locale::Tag;
    ///
    /// assert_eq!(Tag::named("volapuk").map(|tag| tag.to_string()), Some("vo".to_owned()));
    /// assert_eq!(Tag::named("Klingon "), None);
    /// ```
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        // Folded once, so that a long text is read once and no more, and
        // each name is held to it no further than its own length.
        let wanted: String = folded(name).collect();
        if wanted.is_empty() {
            return None;
        }
        let position = [ENGLISH, OWN].into_iter().find_map(|names| {
            names
                .split('|')
                .position(|held| !held.is_empty() && folded(held).eq(wanted.chars()))
        })?;
        KEYS.split(' ').nth(position)?.parse().ok()
    }
}

/// The name among `names` of the longest form of `tag` that has one.
fn name(names: &'static str, tag: &Tag) -> Option<&'static str> {
    let tag = tag.canonical();
    let language = tag.language()?;
    let forms = [
        (tag.script(), tag.region()),
        (None, tag.region()),
        (tag.script(), None),
        (None, None),
    ];
    // A form of a part the tag does not have is the shorter form after it,
    // asked twice, which changes nothing.
    forms.into_iter().find_map(|(script, region)| {
        let key = [Some(language), script, region]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("-");
        let position = KEYS.split(' ').position(|held| held == key)?;
        names
            .split('|')
            .nth(position)
            .filter(|name| !name.is_empty())
    })
}

/// `text` as a name is matched: ASCII letters in lower case, and every other
/// character as the folding table says, or as it is where the table does not
/// hold it.
fn folded(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().flat_map(|character| {
        let mut buffer = [0; 4];
        let fold = if character.is_ascii() {
            None
        } else {
            find(FOLD, character.encode_utf8(&mut buffer))
        };
        let kept = fold.is_none().then(|| character.to_ascii_lowercase());
        fold.unwrap_or_default().chars().chain(kept)
    })
}

#[cfg(test)]
mod tests;
