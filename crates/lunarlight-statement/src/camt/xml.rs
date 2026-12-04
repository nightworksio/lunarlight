//! Reading an XML document as a stream, and one element of it as a tree.
//!
//! A statement is untrusted, and XML has two ways to make a small file
//! large or to make a parser fetch something: a document type that
//! declares entities, and references to them. Neither is supported here. A
//! document type is refused where it stands, and a reference resolves only
//! when it is one of the five XML itself defines or a character by its
//! number, so nothing a document declares is ever expanded.
//!
//! The document is read an event at a time. Only one element is ever held
//! as a tree: an entry, a balance or the account, each of which is small
//! and bounded by the ceilings.

use quick_xml::Reader;
use quick_xml::events::{BytesRef, BytesStart, Event};

use crate::ceiling::Ceilings;
use crate::error::Error;
use crate::text::{line_of, stated};

/// One element: its name without a prefix, the text directly inside it,
/// its `Ccy` attribute and the elements it holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Node {
    /// The local name, so `ns2:Ntry` is `Ntry`.
    pub name: String,
    /// The text directly inside the element, as written.
    pub text: String,
    /// The currency an amount element names in its `Ccy` attribute.
    pub currency: Option<String>,
    /// The elements directly inside it, in the order of the file.
    pub children: Vec<Self>,
    /// Where the element opens, in bytes from the start of the text.
    pub at: usize,
}

impl Node {
    /// The first child named `name`.
    pub(crate) fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|child| child.name == name)
    }

    /// Every child named `name`, in the order of the file.
    pub(crate) fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.children.iter().filter(move |child| child.name == name)
    }

    /// The element `path` leads to, taking the first child of each name.
    pub(crate) fn at(&self, path: &[&str]) -> Option<&Self> {
        path.iter().try_fold(self, |node, name| node.child(name))
    }

    /// The text of the element `path` leads to, or `None` when there is no
    /// such element or it holds nothing but whitespace.
    pub(crate) fn stated(&self, path: &[&str]) -> Option<String> {
        stated(&self.at(path)?.text)
    }
}

/// One step through a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Piece {
    /// An element opened. The node has its name, its `Ccy` and where it
    /// stands, and nothing inside it yet.
    Open(Node),
    /// The element that was open closed.
    Close,
    /// Text inside the open element.
    Text(String),
    /// The document ended, with every element closed.
    End,
}

/// The five entities XML defines. Any other name was declared by a
/// document type, which is refused.
fn predefined(name: &str) -> Option<char> {
    match name {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "apos" => Some('\''),
        "quot" => Some('"'),
        _ => None,
    }
}

/// A document being read.
pub(crate) struct Source<'a> {
    text: &'a str,
    reader: Reader<&'a [u8]>,
    ceilings: &'a Ceilings,
    depth: usize,
}

impl<'a> Source<'a> {
    /// A reader at the start of `text`.
    pub(crate) fn new(text: &'a str, ceilings: &'a Ceilings) -> Self {
        let mut reader = Reader::from_str(text);
        // `<Amt/>` is an element that opened and closed, and reading it as
        // that leaves one way an element ends.
        reader.config_mut().expand_empty_elements = true;
        Self {
            text,
            reader,
            ceilings,
            depth: 0,
        }
    }

    /// The line the byte `at` is on.
    pub(crate) fn line(&self, at: usize) -> usize {
        line_of(self.text, at)
    }

    /// How far the reader has come, in bytes.
    fn position(&self) -> usize {
        usize::try_from(self.reader.buffer_position()).unwrap_or(usize::MAX)
    }

    /// The line the reader has come to.
    fn here(&self) -> usize {
        self.line(self.position())
    }

    /// The element `start` opens.
    fn open(&mut self, start: &BytesStart<'_>, at: usize) -> Result<Piece, Error> {
        let line = self.line(at);
        self.depth += 1;
        if self.depth > self.ceilings.depth {
            return Err(Error::TooDeep {
                limit: self.ceilings.depth,
            });
        }
        let mut currency = None;
        for attribute in start.attributes() {
            let attribute = attribute.map_err(|_| Error::Malformed { line })?;
            if attribute.key.local_name().as_ref() == "Ccy" {
                currency = Some(attribute.value.into_owned());
            }
        }
        let name = start.local_name().as_ref().to_owned();
        Ok(Piece::Open(Node {
            name,
            currency,
            at,
            ..Node::default()
        }))
    }

    /// The character a reference stands for.
    fn resolve(&self, reference: &BytesRef<'_>) -> Result<Piece, Error> {
        let line = self.here();
        let numbered = reference
            .resolve_char_ref()
            .map_err(|_| Error::Malformed { line })?;
        let character = numbered.or_else(|| predefined(reference));
        let character = character.ok_or(Error::Entity { line })?;
        Ok(Piece::Text(character.to_string()))
    }

    /// The next step through the document.
    ///
    /// # Errors
    ///
    /// [`Error::Dtd`] at a document type, [`Error::Entity`] at a reference
    /// XML does not define, [`Error::TooDeep`] past the depth ceiling, and
    /// [`Error::Malformed`] where the document is not well formed or ends
    /// with an element open.
    pub(crate) fn piece(&mut self) -> Result<Piece, Error> {
        loop {
            let before = self.position();
            let event = self.reader.read_event().map_err(|_| {
                let at = usize::try_from(self.reader.error_position()).unwrap_or(usize::MAX);
                Error::Malformed {
                    line: self.line(at),
                }
            })?;
            return match event {
                Event::Start(start) => self.open(&start, before),
                Event::End(_) => {
                    self.depth = self.depth.saturating_sub(1);
                    Ok(Piece::Close)
                }
                Event::Text(text) => Ok(Piece::Text((*text).to_owned())),
                Event::CData(text) => Ok(Piece::Text((*text).to_owned())),
                Event::GeneralRef(reference) => self.resolve(&reference),
                Event::DocType(_) => Err(Error::Dtd {
                    line: self.line(before),
                }),
                Event::Eof if self.depth > 0 => Err(Error::Malformed { line: self.here() }),
                Event::Eof => Ok(Piece::End),
                // A declaration, a comment or a processing instruction says
                // nothing about the statement. With empty elements expanded
                // the reader answers no `Empty`.
                _ => continue,
            };
        }
    }

    /// Everything inside the element `root` opened, as a tree.
    ///
    /// # Errors
    ///
    /// What [`piece`](Self::piece) refuses, and [`Error::FieldTooLong`]
    /// when the text of one element passes the field ceiling.
    pub(crate) fn subtree(&mut self, root: Node) -> Result<Node, Error> {
        let mut above: Vec<Node> = Vec::new();
        let mut current = root;
        loop {
            match self.piece()? {
                Piece::Open(node) => above.push(std::mem::replace(&mut current, node)),
                Piece::Text(text) => {
                    if current.text.len() + text.len() > self.ceilings.field {
                        let (line, limit) = (self.here(), self.ceilings.field);
                        return Err(Error::FieldTooLong { line, limit });
                    }
                    current.text.push_str(&text);
                }
                // The document cannot end inside an element: `piece`
                // refuses that, so `End` never comes here.
                Piece::Close | Piece::End => {
                    let Some(mut parent) = above.pop() else {
                        return Ok(current);
                    };
                    parent.children.push(current);
                    current = parent;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
