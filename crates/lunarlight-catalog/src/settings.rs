//! What a catalog is of: `catalog.toml`.

use std::collections::BTreeMap;

use crate::read::{File, Table, named};
use crate::{Error, ErrorKind, Limits};

/// A language code is written in, from a catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Target {
    /// A module of a Rust crate, over `lunarlight-said`.
    Rust,
    /// A module of a TypeScript package, over
    /// `@nightworksio/lunarlight-said`.
    TypeScript,
    /// A module of a Python package, whose functions answer the English as a
    /// text: there is no `lunarlight-said` in Python.
    Python,
    /// A file of a Go package, the one its directory is named after, whose
    /// functions answer the English as a text: there is no `lunarlight-said`
    /// in Go.
    Go,
    /// A file of a Swift module, with a type named after the file whose
    /// functions answer the English as a text: there is no `lunarlight-said`
    /// in Swift.
    Swift,
    /// A file of a Java package below `src/main/java`, with a class named
    /// after the file whose functions answer the English as a text: there is
    /// no `lunarlight-said` in Java.
    Java,
}

// `Target::named`, by the word a catalog writes.
lunarlight_named::named!(Target);

impl Target {
    /// Every target.
    pub const ALL: [Self; 6] = [
        Self::Rust,
        Self::TypeScript,
        Self::Python,
        Self::Go,
        Self::Swift,
        Self::Java,
    ];

    /// The word a catalog writes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::Python => "python",
            Self::Go => "go",
            Self::Swift => "swift",
            Self::Java => "java",
        }
    }
}

/// A file of code written from the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub(crate) target: Target,
    pub(crate) file: String,
    pub(crate) groups: Vec<String>,
    pub(crate) without: Vec<String>,
}

impl Written {
    /// What it is written in.
    #[must_use]
    pub const fn target(&self) -> Target {
        self.target
    }

    /// The file, from the directory that holds `messages/`.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The groups whose messages it holds, by their ids without the prefix,
    /// and every message where it names none.
    #[must_use]
    pub fn groups(&self) -> &[String] {
        &self.groups
    }

    /// The groups and messages it leaves out of those, by their ids without
    /// the prefix: what the crate alone says, of something only the crate
    /// does, which nobody who calls the code it is written for can be told.
    #[must_use]
    pub fn without(&self) -> &[String] {
        &self.without
    }
}

/// An id nothing is said under any more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retired {
    since: String,
    successor: Option<String>,
}

impl Retired {
    /// The version or the date it was retired in.
    #[must_use]
    pub fn since(&self) -> &str {
        &self.since
    }

    /// The id said in its place, without the prefix, where one is.
    #[must_use]
    pub fn successor(&self) -> Option<&str> {
        self.successor.as_deref()
    }
}

/// A message whose English another catalog says too, and which a language
/// says otherwise on purpose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Apart {
    from: String,
    because: String,
}

impl Apart {
    /// The whole id of the other catalog's message, its prefix before it.
    #[must_use]
    pub fn from(&self) -> &str {
        &self.from
    }

    /// Why the two are said otherwise, for whoever would make them one.
    #[must_use]
    pub fn because(&self) -> &str {
        &self.because
    }
}

/// What a catalog is of, as its `catalog.toml` says:
///
/// ```toml
/// # What every id of the catalog begins with.
/// prefix = "locale"
///
/// # The groups a stranger reads in English, as a problem's document has them.
/// sentences = ["explained"]
///
/// # The feature of the crate a group of messages is behind.
/// [features]
/// explained = ["problem"]
///
/// # The code written from the catalog, from the directory above this one.
/// [[written]]
/// language = "rust"
/// file = "src/messages.rs"
///
/// [[written]]
/// language = "typescript"
/// file = "../../packages/ts/locale/src/messages.ts"
/// groups = ["tag"]
/// # What the crate alone says, which the file leaves out.
/// without = ["tag.unread"]
///
/// # An id nothing is said under, kept here for good.
/// [retired."tag.too_big"]
/// since = "0.2.0"
/// successor = "tag.too_long"
///
/// # A message another catalog says in the same English, and a language
/// # says otherwise on purpose.
/// [apart."tag.empty"]
/// from = "acme.name.empty"
/// because = "A tag is a word of its own in Dutch, and takes no article."
/// ```
///
/// A message of a group in `sentences` has no private argument, and is
/// written as a `lunarlight_said::Sentence`, which takes none.
///
/// A retired id stays here for as long as the catalog does. A log, a stored
/// document or a client of an older version may hold it, and an id given to
/// another message would say something else there.
///
/// One English text is put into a language one way in every catalog, so a
/// person reads one sentence for it whichever crate said it. A pair kept
/// apart is the exception, and says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    prefix: String,
    sentences: Vec<String>,
    features: Vec<(String, Vec<String>)>,
    written: Vec<Written>,
    retired: BTreeMap<String, Retired>,
    apart: BTreeMap<String, Apart>,
}

impl Settings {
    /// The settings `text` holds.
    pub(crate) fn read(file: File<'_>, limits: Limits) -> Result<Self, Error> {
        let root = file.root(limits)?;
        let table = Table::of(file, Vec::new(), &root)?;
        table.only(&[
            "prefix",
            "sentences",
            "features",
            "written",
            "retired",
            "apart",
        ])?;
        let prefix = table.needed("prefix")?;
        if !named(prefix) {
            return Err(table.error(ErrorKind::BadName, "prefix"));
        }
        let features = match table.below_at("features")? {
            Some(features) => features.lists()?,
            None => Vec::new(),
        };
        let outputs = table.listed("written")?;
        let mut written: Vec<Written> = Vec::new();
        for table in &outputs {
            let output = output(table)?;
            let place = place(&output.file);
            if written
                .iter()
                .any(|before| self::place(&before.file) == place)
            {
                return Err(table.error(ErrorKind::RepeatedFile, "file"));
            }
            written.push(output);
        }
        let retired = table.tables("retired")?;
        let apart = table.tables("apart")?;
        Ok(Self {
            prefix: prefix.to_owned(),
            sentences: table.texts("sentences")?,
            features,
            written,
            retired: retired
                .iter()
                .map(|(id, table)| Ok(((*id).to_owned(), gone(table)?)))
                .collect::<Result<_, Error>>()?,
            apart: apart
                .iter()
                .map(|(id, table)| Ok(((*id).to_owned(), kept_apart(table)?)))
                .collect::<Result<_, Error>>()?,
        })
    }

    /// What every id of the catalog begins with, before a `.`: the crate's
    /// short name, or an application's.
    #[must_use]
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The groups whose messages leave the program in English, by their ids
    /// without the prefix, so none of them has a private argument.
    #[must_use]
    pub fn sentences(&self) -> &[String] {
        &self.sentences
    }

    /// Whether the message `id`, without the prefix, is in one of
    /// [`sentences`](Self::sentences).
    #[must_use]
    pub fn is_sentence(&self, id: &str) -> bool {
        self.sentences.iter().any(|group| within(id, group))
    }

    /// Each group the settings name, with the key it is named under.
    pub(crate) fn groups(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let sentences = self.sentences.iter().map(|group| ("sentences", group));
        let features = self.features.iter().map(|(group, _)| ("features", group));
        let written = self.written.iter().flat_map(Written::groups);
        let without = self.written.iter().flat_map(Written::without);
        let groups = sentences
            .chain(features)
            .chain(written.map(|group| ("written.groups", group)))
            .chain(without.map(|group| ("written.without", group)));
        groups.map(|(key, group)| (key, group.as_str()))
    }

    /// The code written from the catalog.
    #[must_use]
    pub fn written(&self) -> &[Written] {
        &self.written
    }

    /// Each retired id, without the prefix, with what is known of it.
    pub fn retired(&self) -> impl Iterator<Item = (&str, &Retired)> {
        self.retired
            .iter()
            .map(|(id, retired)| (id.as_str(), retired))
    }

    /// Each message, by its id without the prefix, that a language says
    /// otherwise than another catalog's message of the same English, on
    /// purpose.
    pub fn apart(&self) -> impl Iterator<Item = (&str, &Apart)> {
        self.apart.iter().map(|(id, apart)| (id.as_str(), apart))
    }

    /// The features of the crate the message `id`, without the prefix, is
    /// behind, in the order the settings name them: those of every group it
    /// is in.
    #[must_use]
    pub fn features(&self, id: &str) -> Vec<&str> {
        let mut behind: Vec<&str> = Vec::new();
        for (group, features) in &self.features {
            if within(id, group) {
                let new = features.iter().map(String::as_str);
                behind.extend(
                    new.filter(|feature| !behind.contains(feature))
                        .collect::<Vec<_>>(),
                );
            }
        }
        behind
    }

    /// The id said in the place of the retired `id`, both without the
    /// prefix, past each that was retired after it, and nothing where the
    /// last of them has no successor. Each step is to another retired id,
    /// so as many steps as there are of them reach the end, or a circle.
    pub(crate) fn successor(&self, id: &str) -> Option<&str> {
        let mut at = self.retired.get(id)?.successor()?;
        for _ in &self.retired {
            match self.retired.get(at) {
                None => return Some(at),
                Some(next) => at = next.successor()?,
            }
        }
        None
    }

    /// Whether `id`, without the prefix, is retired.
    pub(crate) fn is_retired(&self, id: &str) -> bool {
        self.retired.contains_key(id)
    }
}

/// Whether `id` is `group`, or a message in it.
pub(crate) fn within(id: &str, group: &str) -> bool {
    id.strip_prefix(group)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// The parts of the path `file` that lead anywhere, by which two ways to
/// write one path are the same: `./src/a.rs` is `src/a.rs`, and so is
/// `src/b/../a.rs`.
fn place(file: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    for part in file.split('/') {
        match (part, parts.last()) {
            ("" | ".", _) => {}
            ("..", Some(&before)) if before != ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts
}

fn output(table: &Table<'_>) -> Result<Written, Error> {
    table.only(&["language", "file", "groups", "without"])?;
    let target = Target::named(table.needed("language")?);
    Ok(Written {
        target: target.ok_or_else(|| table.error(ErrorKind::UnknownWord, "language"))?,
        file: table.needed("file")?.to_owned(),
        groups: table.texts("groups")?,
        without: table.texts("without")?,
    })
}

fn gone(table: &Table<'_>) -> Result<Retired, Error> {
    table.only(&["since", "successor"])?;
    Ok(Retired {
        since: table.needed("since")?.to_owned(),
        successor: table.text("successor")?.map(str::to_owned),
    })
}

fn kept_apart(table: &Table<'_>) -> Result<Apart, Error> {
    table.only(&["from", "because"])?;
    Ok(Apart {
        from: table.needed("from")?.to_owned(),
        because: table.needed("because")?.to_owned(),
    })
}

#[cfg(test)]
mod tests;
