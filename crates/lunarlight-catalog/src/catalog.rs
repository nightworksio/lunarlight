//! The files of a catalog, together.

use crate::read::File;
use crate::{Entry, Error, ErrorKind, Limits, Settings, Translation, source};

/// The file that says what a catalog is of.
pub const SETTINGS: &str = "catalog.toml";

/// The file of the messages in English, which every translation is made
/// from.
pub const SOURCE: &str = "en.toml";

/// The messages of one crate or one application: its settings, its messages
/// in English, and each translation of them.
///
/// ```
/// use lunarlight_catalog::{Catalog, Limits};
///
/// let catalog = Catalog::read(
///     [
///         ("catalog.toml", "prefix = \"acme\""),
///         ("en.toml", "[closed]\nnote = \"On the door.\"\nmessage = \"it is closed\""),
///         ("nl.toml", "[closed]\nmessage = \"gesloten\"\nstate = \"draft\"\nsource = \"0\""),
///     ],
///     Limits::new(),
/// )?;
/// assert_eq!(catalog.messages()[0].id(), "closed");
/// let found: Vec<_> = lunarlight_catalog::check(&catalog)
///     .iter()
///     .map(ToString::to_string)
///     .collect();
/// assert_eq!(
///     found,
///     [
///         "nl.toml: acme.closed: the English was reworded after it was translated; its source is 858ab065acb4faaf",
///         "nl.toml: acme.closed: no reader of the language has approved it",
///     ]
/// );
/// # Ok::<(), lunarlight_catalog::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    settings: Settings,
    messages: Vec<Entry>,
    translations: Vec<Translation>,
}

impl Catalog {
    /// The catalog whose `files` these are, each its name in the catalog's
    /// directory and its text, within `limits`: [`SETTINGS`], [`SOURCE`],
    /// and a file for each other language, named by its tag. The caller
    /// reads the disk, or whatever else it keeps them on.
    ///
    /// What is read is the shape of each file. What its messages say is
    /// [`check`](crate::check)'s, which finds everything at once.
    ///
    /// # Errors
    ///
    /// The first thing wrong with a file, in the order the settings, the
    /// English and then the other files as they are given.
    pub fn read<'f>(
        files: impl IntoIterator<Item = (&'f str, &'f str)>,
        limits: Limits,
    ) -> Result<Self, Error> {
        let files = files.into_iter().map(|(name, text)| File { name, text });
        let (own, others): (Vec<_>, Vec<_>) =
            files.partition(|file| [SETTINGS, SOURCE].contains(&file.name));
        let needed = |name: &'static str| {
            let found = own.iter().copied().find(|file| file.name == name);
            found.ok_or_else(|| File { name, text: "" }.error(ErrorKind::NoFile, &[]))
        };
        Ok(Self {
            settings: Settings::read(needed(SETTINGS)?, limits)?,
            messages: source::read(needed(SOURCE)?, limits)?,
            translations: others
                .into_iter()
                .map(|file| Translation::read(file, limits))
                .collect::<Result<_, _>>()?,
        })
    }

    /// What the catalog is of.
    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Its messages in English, in the order the file has them.
    #[must_use]
    pub fn messages(&self) -> &[Entry] {
        &self.messages
    }

    /// Its translations, in the order their files were given.
    #[must_use]
    pub fn translations(&self) -> &[Translation] {
        &self.translations
    }

    /// The message `id`, without the prefix, in English.
    #[must_use]
    pub fn message(&self, id: &str) -> Option<&Entry> {
        self.messages.iter().find(|entry| entry.id() == id)
    }

    /// `id` as it is said, the prefix before it: `locale.tag.too_long`.
    #[must_use]
    pub fn whole_id(&self, id: &str) -> String {
        format!("{}.{id}", self.settings.prefix())
    }
}

#[cfg(test)]
mod tests;
