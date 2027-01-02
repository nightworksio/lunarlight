//! The list of a built app's files: what a build writes and a server reads,
//! one definition of both.

use std::borrow::Cow;
use std::collections::BTreeMap;

use lunarlight_crypto::Digest;
use lunarlight_encoding::decode_hex_lower;
use lunarlight_http::EntityTag;
use lunarlight_json::{Options, parse_unique, strict};
use serde::{Deserialize, Serialize};

use crate::asset::Keeping;
use crate::content::{Coding, Content, Form};
use crate::error::{Error, Kind};

/// The version of the list this crate reads and writes.
pub const VERSION: u32 = 1;

/// The files of a built app: its page, and each file beside it with the path
/// it is served at, what it is and how long it is kept.
///
/// A build writes it as JSON beside the files, and
/// [`Spa::of`](crate::Spa::of) makes an app of it and of their bytes. Each
/// file is named in it with its length and the SHA-256 of its bytes, so a
/// server hashes nothing. The same list is the same text, byte for byte.
///
/// ```
/// use lunarlight_spa::{Entry, Keeping, List};
///
/// let list = List::new(Entry::of("index.html", b"<p>notes</p>")).with(
///     "/app-3f9c2a1b.js",
///     "text/javascript",
///     Keeping::Year,
///     Entry::of("app-3f9c2a1b.js", b"start()"),
/// );
/// assert_eq!(List::read(&list.write())?, list);
/// let names: Vec<&str> = list.names().collect();
/// assert_eq!(names, ["index.html", "app-3f9c2a1b.js"]);
/// # Ok::<(), lunarlight_spa::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct List {
    version: u32,
    page: Entry,
    files: Vec<Listed>,
}

/// A file beside the page, as the list names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Listed {
    pub(crate) path: String,
    pub(crate) media: String,
    pub(crate) kept: Keeping,
    pub(crate) content: Entry,
}

/// What the list says of one file: the file it is in, and those it is packed
/// in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    plain: Part,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    packed: BTreeMap<Coding, Part>,
}

/// One file on disk: its name, how long it is, and the SHA-256 of it in
/// lower-case hexadecimal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    file: String,
    length: u64,
    sha256: String,
}

impl Part {
    /// The part `file`, which holds `bytes`.
    fn of(file: &str, bytes: &[u8]) -> Self {
        Self {
            file: file.to_owned(),
            length: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            sha256: Digest::of(bytes).hex(),
        }
    }

    /// The form of its bytes, which `read` gives by the file's name.
    ///
    /// # Errors
    ///
    /// [`Kind::Missing`] where `read` gives none, [`Kind::Length`] where
    /// they are of another length, and [`Kind::List`] where its digest is
    /// not written as one.
    fn form<B: Into<Cow<'static, [u8]>>>(
        &self,
        read: &mut impl FnMut(&str) -> Option<B>,
    ) -> Result<Form, Error> {
        let refused = |kind| Error::new(kind, self.file.as_str());
        let digest = decode_hex_lower(&self.sha256);
        let digest = digest.and_then(|digest| <[u8; 32]>::try_from(digest).ok());
        let tag = EntityTag::of_sha256(&digest.ok_or_else(|| refused(Kind::List))?);
        let bytes = read(&self.file).ok_or_else(|| refused(Kind::Missing))?;
        let form = Form::tagged(bytes.into(), tag);
        if form.length() != self.length {
            return Err(refused(Kind::Length));
        }
        Ok(form)
    }
}

impl Entry {
    /// The entry of the file named `file`, which holds `bytes`.
    #[must_use]
    pub fn of(file: &str, bytes: &[u8]) -> Self {
        Self {
            plain: Part::of(file, bytes),
            packed: BTreeMap::new(),
        }
    }

    /// The same, packed in `coding` in the file named `file`, which holds
    /// `bytes`.
    #[must_use]
    pub fn packed(mut self, coding: Coding, file: &str, bytes: &[u8]) -> Self {
        self.packed.insert(coding, Part::of(file, bytes));
        self
    }

    /// Its content, the bytes of each file read by `read`.
    pub(crate) fn content<B: Into<Cow<'static, [u8]>>>(
        &self,
        read: &mut impl FnMut(&str) -> Option<B>,
    ) -> Result<Content, Error> {
        let mut content = Content::new(self.plain.form(read)?);
        for (coding, part) in &self.packed {
            content.packed.push((*coding, part.form(read)?));
        }
        Ok(content)
    }

    /// The name of each file it is in.
    fn names(&self) -> impl Iterator<Item = &str> {
        let parts = [&self.plain].into_iter().chain(self.packed.values());
        parts.map(|part| part.file.as_str())
    }
}

impl List {
    /// The list of an app of `page` alone.
    #[must_use]
    pub const fn new(page: Entry) -> Self {
        Self {
            version: VERSION,
            page,
            files: Vec::new(),
        }
    }

    /// The same, with the file `content` served at `path` as `media` and
    /// kept as `kept` says.
    #[must_use]
    pub fn with(mut self, path: &str, media: &str, kept: Keeping, content: Entry) -> Self {
        self.files.push(Listed {
            path: path.to_owned(),
            media: media.to_owned(),
            kept,
            content,
        });
        self
    }

    /// The list `text` holds.
    ///
    /// It is read as `json` reads a stranger's text, with each key of an
    /// object once and each struct from an object alone: of two members
    /// with one name `serde_json` keeps the later and other readers the
    /// first, so a list that has one would serve one file here and another
    /// where it is read beside this. It is read within as many bytes as it
    /// has, however many files a build lists.
    ///
    /// # Errors
    ///
    /// [`Kind::List`] where it is no JSON of a list, names a member twice,
    /// or is one of a version this crate does not read.
    pub fn read(text: &str) -> Result<Self, Error> {
        /// What is read of a list first: a later version may hold anything
        /// else.
        #[derive(Deserialize)]
        struct Versioned {
            version: u32,
        }
        let within = lunarlight_json::Limits::new().bytes(text.len());
        parse_unique(text, &Options::new().limits(within))
            .map_err(|refused| Error::new(Kind::List, refused.to_string()))?;
        let unread = |error: strict::ReadError| Error::new(Kind::List, error.to_string());
        let Versioned { version } = strict::from_str(text).map_err(unread)?;
        if version != VERSION {
            return Err(Error::new(Kind::List, format!("version {version}")));
        }
        strict::from_str(text).map_err(unread)
    }

    /// The list as JSON, laid out over lines and ending in one.
    #[must_use]
    pub fn write(&self) -> String {
        // Texts, numbers and maps keyed by a word, each of which JSON
        // writes; were one not to, an empty text is no list to any reader.
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        format!("{text}\n")
    }

    /// The name of every file it lists, the page's first, each packed one
    /// after the file it is packed from.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        let entries = self.files.iter().map(|listed| &listed.content);
        [&self.page]
            .into_iter()
            .chain(entries)
            .flat_map(Entry::names)
    }

    /// Its page.
    pub(crate) const fn page(&self) -> &Entry {
        &self.page
    }

    /// Each file beside the page.
    pub(crate) fn files(&self) -> &[Listed] {
        &self.files
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> List {
        let page = Entry::of("index.html", b"<p>").packed(Coding::Brotli, "index.html.br", b"b");
        let script = Entry::of("a.js", b"a()");
        List::new(page).with("/a.js", "text/javascript", Keeping::Asked, script)
    }

    fn refused(text: &str) -> String {
        let error = List::read(text).unwrap_err();
        assert_eq!(error.reason(), Kind::List);
        error.subject().to_owned()
    }

    #[test]
    fn a_list_is_read_as_it_was_written() {
        let written = list().write();
        assert_eq!(List::read(&written), Ok(list()));
        assert!(written.starts_with("{\n  \"version\": 1,\n  \"page\": {\n    \"plain\": {"));
        assert!(written.contains("\"br\": {"));
        assert!(written.contains("\"kept\": \"asked\""));
        assert!(written.ends_with("}\n"));
        let list = list();
        let names: Vec<&str> = list.names().collect();
        assert_eq!(names, ["index.html", "index.html.br", "a.js"]);
    }

    #[test]
    fn a_list_of_another_version_is_named_by_it() {
        assert_eq!(refused(r#"{"version": 2, "pages": []}"#), "version 2");
        assert_eq!(refused("{"), "line 1: the text ends before the value does");
        // What the text holds is in no refusal: it says where the reading
        // stopped alone.
        let pages = refused(r#"{"version": 1, "pages": []}"#);
        assert!(pages.ends_with(": the JSON is not what is read"), "{pages}");
    }

    /// A list that names a member twice, at any depth, is refused where the
    /// later one is, and so is a struct written as a list.
    #[test]
    fn a_list_names_each_member_once() {
        let written = list().write();
        let twice = written.replacen("\"version\": 1,", "\"version\": 1,\n  \"version\": 1,", 1);
        assert_eq!(
            refused(&twice),
            "line 3: an object has a key more than once"
        );
        let nested = written.replacen(
            "\"kept\": \"asked\"",
            "\"kept\": \"asked\", \"kept\": \"asked\"",
            1,
        );
        assert!(refused(&nested).ends_with(": an object has a key more than once"));
        let list = refused("[1]");
        assert!(list.ends_with(": the JSON is not what is read"), "{list}");
    }

    #[test]
    fn a_file_is_held_to_what_the_list_says_of_it() {
        let part = Part::of("a.js", b"a()");
        let read = |bytes: Option<&'static [u8]>| {
            let form = part.form(&mut |name| bytes.filter(|_| name == "a.js"));
            form.map_err(|error| (error.reason(), error.subject().to_owned()))
        };
        let form = read(Some(b"a()")).unwrap();
        assert_eq!(form.etag(), Form::new(&b"a()"[..]).etag());
        let named = |kind| (kind, "a.js".to_owned());
        assert_eq!(read(None).unwrap_err(), named(Kind::Missing));
        assert_eq!(read(Some(b"a")).unwrap_err(), named(Kind::Length));
        for sha256 in ["", "00", "zz"] {
            let part = Part {
                sha256: sha256.to_owned(),
                ..Part::of("a.js", b"a()")
            };
            let form = part.form(&mut |_| Some(&b"a()"[..]));
            assert_eq!(form.unwrap_err().reason(), Kind::List, "{sha256}");
        }
    }
}
