//! The messages in English: `en.toml`.

use lunarlight_crypto::Hash;
use lunarlight_encoding::encode_hex;
use lunarlight_said::Marking;

use crate::read::{File, Table, named};
use crate::{Error, ErrorKind, Limits};

/// What an argument is, by the word a catalog writes: the kinds of
/// `lunarlight_said::Argument`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ArgumentKind {
    /// A text, which is written as it is.
    Text,
    /// Words the application wrote itself, such as a phrase of its own
    /// settings, which every language writes as they are.
    Phrase,
    /// A whole number.
    Whole,
    /// A decimal, as it is written.
    Decimal,
    /// An instant.
    Instant,
    /// A length of time.
    Lasting,
    /// A size in bytes.
    Bytes,
    /// Several texts.
    List,
    /// A name of a closed set, which no language translates.
    Name,
    /// Another message.
    Message,
}

// `ArgumentKind::named`, by the word a catalog writes.
lunarlight_named::named!(ArgumentKind);

impl ArgumentKind {
    /// Every kind.
    pub const ALL: [Self; 10] = [
        Self::Text,
        Self::Phrase,
        Self::Whole,
        Self::Decimal,
        Self::Instant,
        Self::Lasting,
        Self::Bytes,
        Self::List,
        Self::Name,
        Self::Message,
    ];

    /// The word a catalog writes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Phrase => "phrase",
            Self::Whole => "whole",
            Self::Decimal => "decimal",
            Self::Instant => "instant",
            Self::Lasting => "lasting",
            Self::Bytes => "bytes",
            Self::List => "list",
            Self::Name => "name",
            Self::Message => "message",
        }
    }
}

/// Whose a text is that a message is given, so that no sentence of our own
/// is put into another in English.
///
/// A sentence that is handed over as a text stays in English inside a
/// message in any other language. One of our own is a message itself, an
/// argument of the kind [`Message`](ArgumentKind::Message), and words the
/// application wrote itself are a [`Phrase`](ArgumentKind::Phrase). What is
/// left is one of these two, and a catalog says which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Holds {
    /// A name, the same in every language: of a header, a setting, a host or
    /// a path.
    Name,
    /// The words of somebody else, such as a server or an operating system,
    /// in whatever language they come. A message a reader may see them in
    /// introduces them, by a colon or in quotes, so that they read as
    /// theirs.
    Words,
}

/// An argument a message declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    name: String,
    kind: ArgumentKind,
    marking: Marking,
    holds: Option<Holds>,
    most: Option<u64>,
}

impl Declared {
    /// The name the message knows it by.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it is.
    #[must_use]
    pub const fn kind(&self) -> ArgumentKind {
        self.kind
    }

    /// Whether whoever reads the message may see it. A catalog says so of
    /// every argument, and one that does not is refused.
    #[must_use]
    pub const fn marking(&self) -> Marking {
        self.marking
    }

    /// Whose text it is, where it is one and says so.
    #[must_use]
    pub const fn holds(&self) -> Option<Holds> {
        self.holds
    }

    /// The most characters the message writes of it, where it says: what a
    /// message that has a [most](Entry::most) of its own is measured by.
    /// It counts what the message writes, its function's work included,
    /// such as the quotes of a quoted text, a number's separators or the
    /// words of a length of time in each language. Of a message it is the
    /// most that message writes, at its longest variant.
    #[must_use]
    pub const fn most(&self) -> Option<u64> {
        self.most
    }
}

/// A message in English, as `en.toml` has it:
///
/// ```toml
/// [tag.too_long]
/// note = "A language tag, such as nl-BE, was longer than one is read."
/// message = "the language tag is longer than {$most :integer useGrouping=never} bytes"
/// arguments.most = { kind = "whole", shown = "public" }
/// ```
///
/// One shown where a text longer than some length is cut says that most,
/// and the most of each of its arguments:
///
/// ```toml
/// [snooze]
/// note = "A button that puts a reminder off, for as long as it says."
/// message = "Snooze {$lasts}"
/// most = 75
/// arguments.lasts = { kind = "lasting", shown = "public", most = 20 }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    id: String,
    note: String,
    message: String,
    most: Option<u64>,
    arguments: Vec<Declared>,
}

impl Entry {
    /// Its id, without the prefix of the catalog: `tag.too_long`.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// What a translator is told of it: where it is said, and of what.
    #[must_use]
    pub fn note(&self) -> &str {
        &self.note
    }

    /// The message, in `MessageFormat` 2.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The most characters it is in any language, where it says: each
    /// Unicode scalar value one, counted on the text as it is sent, its
    /// longest variant with each argument as long as its own
    /// [most](Declared::most) says. A place that cuts what is longer, such
    /// as a chat's button, is where a message says one.
    #[must_use]
    pub const fn most(&self) -> Option<u64> {
        self.most
    }

    /// The arguments it declares, in the order they are given in.
    #[must_use]
    pub fn arguments(&self) -> &[Declared] {
        &self.arguments
    }

    /// What a translation of it says it was made from: [`source_of`] its
    /// message.
    #[must_use]
    pub fn source(&self) -> String {
        source_of(&self.message)
    }
}

/// How many bytes of the hash of a message a translation names it by.
const SOURCE_BYTES: usize = 8;

/// What a translation of the English `message` writes as its `source`: the
/// first 16 digits of the message's SHA-256, in hexadecimal. A message that
/// is reworded has another, so a translation made from the old words is
/// found.
///
/// ```
/// assert_eq!(lunarlight_catalog::source_of(""), "e3b0c44298fc1c14");
/// ```
#[must_use]
pub fn source_of(message: &str) -> String {
    let mut digest = Hash::Sha256.digest(message.as_bytes());
    digest.truncate(SOURCE_BYTES);
    encode_hex(&digest)
}

/// The messages `file` holds.
pub(crate) fn read(file: File<'_>, limits: Limits) -> Result<Vec<Entry>, Error> {
    let root = file.root(limits)?;
    let mut entries = Vec::new();
    Table::of(file, Vec::new(), &root)?.messages(limits, &entry, &mut entries)?;
    Ok(entries)
}

fn entry(table: &Table<'_>) -> Result<Entry, Error> {
    table.only(&["note", "message", "most", "arguments"])?;
    let arguments = table.tables("arguments")?;
    Ok(Entry {
        id: table.path().join("."),
        note: table.needed("note")?.to_owned(),
        message: table.needed("message")?.to_owned(),
        most: table.count("most")?,
        arguments: arguments
            .iter()
            .map(|(name, table)| declared(name, table))
            .collect::<Result<_, _>>()?,
    })
}

fn declared(name: &str, table: &Table<'_>) -> Result<Declared, Error> {
    table.only(&["kind", "shown", "holds", "most"])?;
    if !named(name) {
        return Err(table.refused(ErrorKind::BadName));
    }
    let kind = ArgumentKind::named(table.needed("kind")?);
    let marking = match table.needed("shown")? {
        "public" => Marking::Public,
        "private" => Marking::Private,
        _ => return Err(table.error(ErrorKind::UnknownWord, "shown")),
    };
    let holds = match table.text("holds")? {
        None => None,
        Some("name") => Some(Holds::Name),
        Some("words") => Some(Holds::Words),
        Some(_) => return Err(table.error(ErrorKind::UnknownWord, "holds")),
    };
    Ok(Declared {
        name: name.to_owned(),
        kind: kind.ok_or_else(|| table.error(ErrorKind::UnknownWord, "kind"))?,
        marking,
        holds,
        most: table.count("most")?,
    })
}

#[cfg(test)]
mod tests;
