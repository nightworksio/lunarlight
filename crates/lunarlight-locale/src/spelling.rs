//! A language tag as other systems spell it, read and written back.

use crate::tag::{alphanumeric, letters, malformed, region, text, variant};
use crate::{Tag, TagError};

/// A system that writes a language its own way: `pt_BR` for the language
/// tag `pt-BR` in a POSIX locale, and `pt-rBR` in an Android resource.
///
/// [`read`](Spelling::read) takes a text in the system's spelling and gives
/// the tag it means, and [`write`](Spelling::write) gives the text back.
/// Writing a tag and reading the text gives the same tag. Reading a text and
/// writing its tag gives the same text, up to case, which means nothing in a
/// tag either, except where a system has a second form of one language: each
/// says which, and reads it, and writes the first.
///
/// A tag holds parts a system has no place for, and a system has parts no
/// tag holds. Either is refused with [`TagError::Unspellable`], rather than
/// left out or read as something near it: a translation found under a name
/// that means another language is worse than none.
///
/// ```
/// use lunarlight_locale::{Spelling, Tag};
///
/// let tag = Spelling::Posix.read("sr_RS@latin")?;
/// assert_eq!(tag.as_str(), "sr-Latn-RS");
/// assert_eq!(Spelling::Android.write(&tag)?, "b+sr+Latn+RS");
///
/// let hant: Tag = "zh-Hant-TW".parse()?;
/// assert!(Spelling::Posix.write(&hant).is_err());
/// assert_eq!(Spelling::Underscored.write(&hant)?, "zh_Hant_TW");
///
/// let (tag, spelling) = Spelling::read_any("pt-rBR")?;
/// assert_eq!((tag.as_str(), spelling), ("pt-BR", Spelling::Android));
/// # Ok::<(), lunarlight_locale::TagError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Spelling {
    /// A POSIX locale name, as `LANG`, `setlocale` and gettext's catalogs
    /// have it: `language[_territory][.codeset][@modifier]`, such as `pt_BR`
    /// and `sr_RS@latin`.
    ///
    /// The language has two or three letters, and the territory is a region.
    /// The modifier is a script where it names one (`latin` is `Latn`,
    /// `cyrillic` is `Cyrl`, `devanagari` is `Deva`, `arabic` is `Arab`) and
    /// otherwise a variant, as in `ca_ES@valencia`. A modifier that is
    /// neither, such as the currency of `de_DE@euro`, is refused, and so are
    /// `C` and `POSIX`, which name no language. A tag with a script the list
    /// does not name, with both a script and a variant, or with more than
    /// one variant, has no POSIX name: [`Spelling::Underscored`] spells every
    /// tag.
    ///
    /// A codeset names how the text is encoded, which is no part of a
    /// language. UTF-8 is read, however it is written (`UTF-8`, `utf8`), and
    /// never written: it is what every text here is already, so nothing is
    /// lost. Any other codeset is refused, because it says the caller's
    /// bytes are not UTF-8, and a bare language would hide that.
    Posix,
    /// An Android resource qualifier for a language: `pt` and `pt-rBR`, or
    /// the BCP 47 form with `+` between its subtags, `b+sr+Latn` and
    /// `b+es+419`. It is the qualifier alone, without `values-` or the
    /// qualifiers around it.
    ///
    /// Android holds a language of two or three letters, a script, a region
    /// and one variant. A tag is written in the first form when it can be,
    /// because older devices read only that one, and the BCP 47 form of
    /// such a tag, `b+pt+BR`, is read as well. The language `car` is always
    /// written in the second form, because Android reads `car` alone as the
    /// car dock.
    Android,
    /// The tag with `_` between its subtags, such as `zh_Hant_TW`, as many
    /// translation frameworks name their files. It spells every tag.
    Underscored,
    /// The tag itself, as BCP 47 writes it, with `-` between its subtags:
    /// `pt-BR`, `zh-Hant-TW`. It spells every tag, and is here so that
    /// [`read_any`](Spelling::read_any) can say a name was written so.
    Bcp47,
}

/// The scripts a POSIX locale names in its `@modifier`, as in `sr@latin`,
/// with the subtag of each.
const SCRIPTS: [(&str, &str); 4] = [
    ("Latn", "latin"),
    ("Cyrl", "cyrillic"),
    ("Deva", "devanagari"),
    ("Arab", "arabic"),
];

impl Spelling {
    /// The word this system is named by in every language, as the vectors
    /// and the bindings name it: `posix`, `android`, `underscored` or
    /// `bcp47`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Posix => "posix",
            Self::Android => "android",
            Self::Underscored => "underscored",
            Self::Bcp47 => "bcp47",
        }
    }

    /// The system [`name`](Self::name) names so, in lower case as it
    /// writes it, or `None`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        [Self::Posix, Self::Android, Self::Underscored, Self::Bcp47]
            .into_iter()
            .find(|spelling| spelling.name() == name)
    }

    /// The language `text` spells in this system.
    ///
    /// The language need not exist: [`Tag::validate`] asks the registry.
    ///
    /// # Errors
    ///
    /// [`TagError::TooLong`] for a text longer than [`Tag::MOST_BYTES`],
    /// [`TagError::Malformed`] for one that is not spelled as this system
    /// spells a language, and [`TagError::Unspellable`] for one with a part
    /// no tag holds, or that means a tag this system cannot write back.
    pub fn read(self, text: &str) -> Result<Tag, TagError> {
        if text.len() > Tag::MOST_BYTES {
            return Err(TagError::TooLong);
        }
        let tag: Tag = match self {
            Self::Posix => posix(text)?,
            Self::Android => android(text)?,
            Self::Underscored => hyphenated(text, '_')?,
            Self::Bcp47 => text.to_owned(),
        }
        .parse()?;
        // A text that reads as a tag this system cannot write would not
        // come back: `zh@hakka` reads as the grandfathered `zh-hakka`,
        // whose parts mean nothing apart.
        self.write(&tag)?;
        Ok(tag)
    }

    /// The language `bytes` spell in this system, as an environment variable
    /// or a file name hands them over.
    ///
    /// # Errors
    ///
    /// [`TagError::TooLong`] for more than [`Tag::MOST_BYTES`] bytes, whatever
    /// they hold, [`TagError::NotUtf8`] for bytes that are not UTF-8, and
    /// otherwise as [`read`](Self::read) refuses the text.
    pub fn read_bytes(self, bytes: &[u8]) -> Result<Tag, TagError> {
        self.read(text(bytes)?)
    }

    /// The language `text` spells, in whichever of these systems wrote it,
    /// and that system: for a name found where any of them may have
    /// written it, such as a file of a catalog, read once rather than
    /// tried in each system in turn.
    ///
    /// The system is told by the marks only it makes, so a name is read by
    /// one system alone and its refusal is that system's:
    ///
    /// - a `@` or a `.`, and the names `C` and `POSIX`, are POSIX's:
    ///   `sr_RS@latin`, `pt_BR.UTF-8`, and `C`, which is refused;
    /// - a `b+` that opens it, and a region after an `r`, written in upper
    ///   case as Android's files write it, are Android's: `b+sr+Latn` and
    ///   `pt-rBR`. A region in lower case is not told so, because BCP 47
    ///   reads `sgn-rsl` as a language with an extended one;
    /// - a `_` is POSIX's where POSIX reads the name, as it does `pt_BR`,
    ///   and otherwise the underscored tag's, as `zh_Hant_TW` is. Of two
    ///   systems that write a name alike, the one that writes fewer tags is
    ///   told, as it says more of where the name came from;
    /// - anything else is [`Spelling::Bcp47`]'s: `pt-BR`, and a language
    ///   alone, such as `pt`, which every system writes alike.
    ///
    /// The system told writes the tag back as [`read`](Self::read) says,
    /// so a caller writes another language as its other names are
    /// written. A name that every system writes alike says little of
    /// that, and a caller that has several names finds the systems each of
    /// them is read by with [`read`](Self::read).
    ///
    /// ```
    /// use lunarlight_locale::Spelling;
    ///
    /// for (text, tag, spelling) in [
    ///     ("pt_BR", "pt-BR", Spelling::Posix),
    ///     ("sr_RS@latin", "sr-Latn-RS", Spelling::Posix),
    ///     ("pt-rBR", "pt-BR", Spelling::Android),
    ///     ("b+pt+BR", "pt-BR", Spelling::Android),
    ///     ("zh_Hant_TW", "zh-Hant-TW", Spelling::Underscored),
    ///     ("pt-BR", "pt-BR", Spelling::Bcp47),
    /// ] {
    ///     let (read, told) = Spelling::read_any(text)?;
    ///     assert_eq!((read.as_str(), told), (tag, spelling));
    /// }
    /// # Ok::<(), lunarlight_locale::TagError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`TagError::TooLong`] for a text longer than [`Tag::MOST_BYTES`], and
    /// otherwise as the system told refuses it in [`read`](Self::read), the
    /// underscored tag's where neither POSIX nor it reads a name with a
    /// `_`.
    pub fn read_any(text: &str) -> Result<(Tag, Self), TagError> {
        if text.len() > Tag::MOST_BYTES {
            return Err(TagError::TooLong);
        }
        let spelling = if text.contains(['@', '.']) || text == "C" || text == "POSIX" {
            Self::Posix
        } else if text.starts_with("b+") || text.starts_with("B+") || android_region(text) {
            Self::Android
        } else if text.contains('_') {
            if let Ok(tag) = Self::Posix.read(text) {
                return Ok((tag, Self::Posix));
            }
            Self::Underscored
        } else {
            Self::Bcp47
        };
        spelling.read(text).map(|tag| (tag, spelling))
    }

    /// The language `bytes` spell, and the system that wrote them, as
    /// [`read_any`](Self::read_any) tells it, as a file name hands them
    /// over.
    ///
    /// # Errors
    ///
    /// [`TagError::TooLong`] for more than [`Tag::MOST_BYTES`] bytes, whatever
    /// they hold, [`TagError::NotUtf8`] for bytes that are not UTF-8, and
    /// otherwise as [`read_any`](Self::read_any) refuses the text.
    pub fn read_any_bytes(bytes: &[u8]) -> Result<(Tag, Self), TagError> {
        Self::read_any(text(bytes)?)
    }

    /// `tag` as this system spells it.
    ///
    /// # Errors
    ///
    /// [`TagError::Unspellable`], with the first part of the tag this system
    /// has no place for.
    pub fn write(self, tag: &Tag) -> Result<String, TagError> {
        match self {
            Self::Posix => write_posix(tag),
            Self::Android => write_android(tag),
            Self::Underscored => Ok(tag.as_str().replace('-', "_")),
            Self::Bcp47 => Ok(tag.as_str().to_owned()),
        }
    }
}

/// Whether `text` holds Android's mark of a region as its second subtag:
/// an `r` and two more ASCII characters, the first a letter in upper case,
/// as in `pt-rBR`. Android reads the `r` in either case, and so does this.
/// An extended language that starts with an `r` is written in lower case,
/// as `sgn-rsl`, and is not told so; what follows the `r` is Android's to
/// refuse.
fn android_region(text: &str) -> bool {
    let qualifier = text.split('-').nth(1).unwrap_or_default();
    matches!(qualifier.as_bytes(), [b'r' | b'R', first, _] if first.is_ascii_uppercase())
}

/// The tag a POSIX locale name spells, with hyphens.
fn posix(text: &str) -> Result<String, TagError> {
    let (text, modifier) = text
        .split_once('@')
        .map_or((text, None), |(text, modifier)| (text, Some(modifier)));
    let (name, codeset) = text
        .split_once('.')
        .map_or((text, None), |(name, codeset)| (name, Some(codeset)));
    if name == "C" || name == "POSIX" {
        return Err(unspellable(name));
    }
    let (language, territory) = name
        .split_once('_')
        .map_or((name, None), |(language, territory)| {
            (language, Some(territory))
        });
    if !short(language) {
        return Err(malformed(language));
    }
    if let Some(territory) = territory.filter(|territory| !region(territory)) {
        return Err(malformed(territory));
    }
    match codeset {
        Some("") => return Err(malformed("")),
        Some(codeset) if !utf8(codeset) => return Err(unspellable(codeset)),
        _ => {}
    }
    let mut subtags = vec![language];
    let mut variants = None;
    // gettext's modifier names a script, which follows the language, or a
    // variant, which follows the rest.
    if let Some(modifier) = modifier {
        match SCRIPTS
            .iter()
            .find(|(_, named)| named.eq_ignore_ascii_case(modifier))
        {
            Some((script, _)) => subtags.push(script),
            None if variant(modifier) => variants = Some(modifier),
            None if alphanumeric(modifier) && !modifier.is_empty() => {
                return Err(unspellable(modifier));
            }
            None => return Err(malformed(modifier)),
        }
    }
    subtags.extend(territory);
    subtags.extend(variants);
    Ok(subtags.join("-"))
}

/// Whether `codeset` names UTF-8, in any of the ways locales write it. As
/// the C library does, only its letters and digits are compared, in lower
/// case.
fn utf8(codeset: &str) -> bool {
    codeset
        .bytes()
        .filter(u8::is_ascii_alphanumeric)
        .map(|byte| byte.to_ascii_lowercase())
        .eq(*b"utf8")
}

fn write_posix(tag: &Tag) -> Result<String, TagError> {
    let (language, variant) = plain(tag)?;
    let modifier = match (tag.script(), variant) {
        (Some(_), Some(variant)) => return Err(unspellable(variant)),
        (Some(script), None) => SCRIPTS
            .iter()
            .find(|(subtag, _)| *subtag == script)
            .map(|(_, named)| *named)
            .ok_or_else(|| unspellable(script))?,
        // `sr@latin` is read as a script, so a variant of that name would
        // not come back.
        (None, Some(variant)) if SCRIPTS.iter().any(|(_, named)| *named == variant) => {
            return Err(unspellable(variant));
        }
        (None, Some(variant)) => variant,
        (None, None) => "",
    };
    let mut name = language.to_owned();
    if let Some(region) = tag.region() {
        name.push('_');
        name.push_str(region);
    }
    if !modifier.is_empty() {
        name.push('@');
        name.push_str(modifier);
    }
    Ok(name)
}

/// The tag an Android qualifier spells, with hyphens.
fn android(text: &str) -> Result<String, TagError> {
    if let Some(subtags) = text.strip_prefix("b+").or_else(|| text.strip_prefix("B+")) {
        return hyphenated(subtags, '+');
    }
    let (language, region) = text
        .split_once('-')
        .map_or((text, None), |(language, region)| (language, Some(region)));
    if !short(language) || language.eq_ignore_ascii_case("car") {
        return Err(malformed(language));
    }
    let Some(qualifier) = region else {
        return Ok(language.to_owned());
    };
    // Android's `r` tells a region from a language. Android reads every
    // qualifier in lower case, so `R` is the same letter.
    match qualifier
        .strip_prefix(['r', 'R'])
        .filter(|region| region.len() == 2 && letters(region))
    {
        Some(region) => Ok(format!("{language}-{region}")),
        None => Err(malformed(qualifier)),
    }
}

fn write_android(tag: &Tag) -> Result<String, TagError> {
    let (language, variant) = plain(tag)?;
    // Android reads `car` alone as the car dock, and its first form holds
    // a language and a region of two letters and nothing more.
    match (tag.script(), tag.region(), variant) {
        _ if language == "car" => {}
        (None, None, None) => return Ok(language.to_owned()),
        (None, Some(region), None) if region.len() == 2 => {
            return Ok(format!("{language}-r{region}"));
        }
        _ => {}
    }
    Ok(format!("b+{}", tag.as_str().replace('-', "+")))
}

/// The language of a tag that has no more than a language of two or three
/// letters, a script, a region and one variant, and its variant: what POSIX
/// and Android have places for.
fn plain(tag: &Tag) -> Result<(&str, Option<&str>), TagError> {
    let Some(language) = tag.language() else {
        return Err(unspellable(tag.as_str()));
    };
    if language.len() > 3 {
        return Err(unspellable(language));
    }
    let mut variants = tag.variants();
    let variant = variants.next();
    let unheld = tag
        .extlang()
        .or(variants.next())
        .or(tag.extensions())
        .or(tag.private_use());
    match unheld {
        Some(part) => Err(unspellable(part)),
        None => Ok((language, variant)),
    }
}

/// Whether `subtag` is a language of two or three letters, as ISO 639 has
/// them and POSIX and Android read them.
fn short(subtag: &str) -> bool {
    letters(subtag) && (2..=3).contains(&subtag.len())
}

/// `text` with hyphens for the `separator` between its subtags. A hyphen in
/// it is refused, because this system separates something else with it.
fn hyphenated(text: &str, separator: char) -> Result<String, TagError> {
    match text.split(separator).find(|subtag| subtag.contains('-')) {
        Some(subtag) => Err(malformed(subtag)),
        None => Ok(text.replace(separator, "-")),
    }
}

fn unspellable(part: &str) -> TagError {
    TagError::Unspellable {
        part: part.to_owned(),
    }
}

#[cfg(test)]
mod tests;
