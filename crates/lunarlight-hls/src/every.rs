//! Every address a player might find in a text, whether or not the text is
//! a playlist.
//!
//! [`read`](crate::read) refuses what RFC 8216 refuses, and finds the
//! addresses the RFC says are there. A proxy in front of a server that
//! writes its playlists its own way has another question: players take more
//! than the RFC does, a text that is refused plays nowhere, and an address
//! that is left as it is goes around the proxy. So here nothing of how the
//! text is written is refused, and whatever any player may take for an
//! address is one:
//!
//! - each line that is not blank and opens with no `#`, without the spaces,
//!   the tabs and the byte order mark around it;
//! - in each line that opens with `#EXT` in any case, a tag known or not,
//!   each quoted value of an attribute named `URI`, in any case, or with a
//!   name that ends in `-URI`, as `SERVER-URI` and `X-ASSET-URI` do, and of
//!   `X-ASSET-LIST`.
//!
//! So it finds every address [`read`](crate::read) finds in a playlist it
//! reads, and others beside them. An address that is not quoted where one
//! is asked for, and one in a comment, is none.
//!
//! A line ends at a lone `\r` too, since a player that ends one there finds
//! an address after it, and one that does not reads a part of a line that
//! was no address to it.

use std::fmt;
use std::ops::Range;

use lunarlight_http::reference::resolve;
use lunarlight_lines::{Ends, split};
use lunarlight_secret::SecretText;

use crate::error::{Error, Kind};
use crate::options::{Limits, Options};
use crate::playlist::{Address, Role};
use crate::read::{DEFINE, VARIANT, based, opened};
use crate::variables::{self, Unreplaced, Variables};
use crate::write::written;

/// What is read off both ends of a line.
const AROUND: [char; 3] = [' ', '\t', '\u{feff}'];

/// What may stand between an attribute's name, its `=` and its quote.
const BETWEEN: [char; 2] = [' ', '\t'];

/// What every tag opens with.
const TAG: &str = "#EXT";

/// Every address of a text, as [`read_every`] finds them.
///
/// They may carry tokens, so its `Debug` says how many there are, and
/// nothing of what they say.
#[derive(Clone)]
pub struct Every<'t> {
    text: &'t str,
    addresses: Vec<Address>,
    limits: Limits,
}

impl<'t> Every<'t> {
    /// The text they were found in.
    #[must_use]
    pub const fn text(&self) -> &'t str {
        self.text
    }

    /// Every address, in the order they are written. One that is an
    /// attribute names its tag and itself in capitals.
    #[must_use]
    pub fn addresses(&self) -> &[Address] {
        &self.addresses
    }

    /// The text with each address `replace` gives a new one for written as
    /// that, and every other byte as it was read, as
    /// [`Playlist::rewrite`](crate::Playlist::rewrite) writes a playlist.
    ///
    /// # Errors
    ///
    /// As [`Playlist::rewrite`](crate::Playlist::rewrite).
    pub fn rewrite(
        &self,
        replace: impl FnMut(&Address) -> Option<String>,
    ) -> Result<String, Error> {
        written(self.text, &self.addresses, self.limits, replace)
    }
}

impl fmt::Debug for Every<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Every")
            .field("addresses", &self.addresses.len())
            .finish_non_exhaustive()
    }
}

/// Every address a player might find in `bytes`, whether or not they are a
/// playlist, within `options`: each line that is no tag and no comment, and
/// each quoted `URI` of a tag, known or not.
///
/// A variable is replaced where the text defines it on an earlier line, as
/// [`read`](crate::read) replaces one, and an address that refers to one it
/// does not define, or whose variables hold nothing, is given as it is
/// written. The role of a line is
/// [`Role::Variant`] where it is the first after an `EXT-X-STREAM-INF`.
///
/// # Errors
///
/// Only what bounds the work, or leaves no text to write again:
/// [`Kind::TooLarge`]; [`Kind::TooManyLines`], for which each address of a
/// tag past its first counts as a line; [`Kind::TooExpanded`];
/// [`Kind::Encoding`]; and [`Kind::RelativeBase`].
///
/// ```
/// use lunarlight_hls::{Options, read_every};
///
/// let text = "\u{feff}#EXT-X-SUBS:LANG=en, uri = \"en.vtt\"\n\tseg.ts?{$unknown}\n# URI=\"left\"\n";
/// let every = read_every(text.as_bytes(), &Options::new())?;
/// let written = every.rewrite(|address| Some(format!("/proxy/{}", address.line())))?;
/// assert_eq!(written, "\u{feff}#EXT-X-SUBS:LANG=en, uri = \"/proxy/1\"\n\t/proxy/2\n# URI=\"left\"\n");
/// # Ok::<(), lunarlight_hls::Error>(())
/// ```
pub fn read_every<'t>(bytes: &'t [u8], options: &Options) -> Result<Every<'t>, Error> {
    let limits = options.limits;
    let text = opened(bytes, limits)?;
    let exposed = options.address.as_ref().map(SecretText::expose);
    let base = exposed.as_deref().map(String::as_str);
    based(base, text)?;
    let mut finder = Finder {
        text,
        options,
        base,
        budget: limits.most_expanded(),
        variables: Variables::new(),
        addresses: Vec::new(),
        variant: false,
        beside: 0,
    };
    for line in split(text, Ends::All) {
        // The empty line after the last line end is no line.
        if line.number > 1 && line.whole.is_empty() {
            break;
        }
        finder.counted(line.number, line.whole.start)?;
        finder.line(line.number, line.content)?;
    }
    Ok(Every {
        text,
        addresses: finder.addresses,
        limits,
    })
}

/// A quoted value of a tag: its attribute's name, and what is between its
/// quotes, as places in the text it was found in.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Quoted {
    name: Range<usize>,
    inside: Range<usize>,
}

/// What is held between one line and the next.
struct Finder<'t, 'o> {
    text: &'t str,
    options: &'o Options,
    base: Option<&'o str>,
    /// The bytes references may still add.
    budget: usize,
    variables: Variables,
    addresses: Vec<Address>,
    /// Whether the next line that is an address is a variant's.
    variant: bool,
    /// How many addresses stood in a tag beside another.
    beside: usize,
}

impl Finder<'_, '_> {
    fn part(&self, span: Range<usize>) -> &str {
        self.text.get(span).unwrap_or_default()
    }

    /// Holds the lines up to `line`, and the addresses that count as one, to
    /// the most there may be. Without the addresses, a long line of short
    /// ones would be answered with the playlist's own address once for each.
    fn counted(&self, line: usize, at: usize) -> Result<(), Error> {
        let limit = self.options.limits.most_lines();
        if line.saturating_add(self.beside) > limit {
            return Err(Error::new(Kind::TooManyLines { limit }, self.text, at));
        }
        Ok(())
    }

    /// One line, as its content `span` holds it.
    fn line(&mut self, line: usize, span: Range<usize>) -> Result<(), Error> {
        let content = self.part(span.clone()).trim_start_matches(AROUND);
        let start = span.end.saturating_sub(content.len());
        let end = start.saturating_add(content.trim_end_matches(AROUND).len());
        if start == end {
            return Ok(());
        }
        if !content.starts_with('#') {
            let role = if std::mem::take(&mut self.variant) {
                Role::Variant
            } else {
                Role::Segment
            };
            return self.found(line, start..end, role, None);
        }
        let tag = content
            .get(..TAG.len())
            .is_some_and(|open| open.eq_ignore_ascii_case(TAG));
        if tag {
            self.tag(line, start..end)
        } else {
            Ok(())
        }
    }

    /// The tag at `span`, whose first character is its `#`.
    fn tag(&mut self, line: usize, span: Range<usize>) -> Result<(), Error> {
        let named = span.start.saturating_add(1);
        let after = self.part(named..span.end);
        let length = after.find([':', ' ', '\t']).unwrap_or(after.len());
        let list = named.saturating_add(length);
        let tag = self.part(named..list).to_ascii_uppercase();
        let values = quoted(self.part(list..span.end), list);
        if tag == VARIANT {
            self.variant = true;
        }
        if tag == DEFINE {
            self.define(&values)?;
        }
        let mut first = true;
        for value in values {
            let name = self.part(value.name).to_ascii_uppercase();
            if value.inside.is_empty() || !is_address(&name) {
                continue;
            }
            if !std::mem::take(&mut first) {
                self.beside = self.beside.saturating_add(1);
                self.counted(line, value.inside.start)?;
            }
            self.found(
                line,
                value.inside,
                Role::Attribute,
                Some((tag.as_str(), name)),
            )?;
        }
        Ok(())
    }

    /// An address found at `span`.
    fn found(
        &mut self,
        line: usize,
        span: Range<usize>,
        role: Role,
        named: Option<(&str, String)>,
    ) -> Result<(), Error> {
        let mut reference = self.replaced(span.clone())?;
        // Variables that hold nothing leave no address to replace one with.
        if reference.is_empty() {
            self.part(span.clone()).clone_into(&mut reference);
        }
        let resolved = resolve(self.base.unwrap_or(&reference), &reference);
        let (tag, attribute) = named.map_or((None, None), |(tag, name)| {
            (Some(tag.to_owned()), Some(name))
        });
        self.addresses.push(Address {
            line,
            span,
            role,
            tag,
            attribute,
            reference,
            resolved,
        });
        Ok(())
    }

    /// What is written at `span`, its variables replaced, or as it is where
    /// one of them is not defined.
    fn replaced(&mut self, span: Range<usize>) -> Result<String, Error> {
        let at = span.start;
        let written = self.text.get(span).unwrap_or_default();
        match variables::substituted(written, &self.variables, &mut self.budget) {
            Ok(replaced) => Ok(replaced.into_owned()),
            Err(Unreplaced::Undefined(_)) => Ok(written.to_owned()),
            Err(Unreplaced::Expanded) => {
                let limit = self.options.limits.most_expanded();
                Err(Error::new(Kind::TooExpanded { limit }, self.text, at))
            }
        }
    }

    /// The variable an `EXT-X-DEFINE` of `values` defines, where it defines
    /// one that no line before it did.
    fn define(&mut self, values: &[Quoted]) -> Result<(), Error> {
        let get = |wanted: &str| {
            values
                .iter()
                .find(|value| self.part(value.name.clone()).eq_ignore_ascii_case(wanted))
                .map(|value| value.inside.clone())
        };
        let (named, value) = (get("NAME"), get("VALUE"));
        let (imported, queried) = (get("IMPORT"), get("QUERYPARAM"));
        let defined = if let (Some(named), Some(value)) = (named, value) {
            Some((named, self.replaced(value)?))
        } else if let Some(name) = imported {
            let held = self.options.imported.as_ref();
            held.and_then(|held| held.get(self.part(name.clone())))
                .map(|value| (name, value.to_owned()))
        } else if let (Some(name), Some(base)) = (queried, self.base) {
            variables::query_parameter(base, self.part(name.clone()))
                .ok()
                .map(|value| (name, value))
        } else {
            None
        };
        if let Some((name, value)) = defined {
            let name = self.text.get(name).unwrap_or_default();
            self.variables.define(name, &value);
        }
        Ok(())
    }
}

/// Whether the attribute `name`, in capitals, holds an address, in whatever
/// tag it stands.
fn is_address(name: &str) -> bool {
    name == "URI" || name.ends_with("-URI") || name == "X-ASSET-LIST"
}

/// Every quoted value of an attribute in `list`, whose first byte is byte
/// `offset` of the text it is in.
///
/// A quote opens a value only after a name and its `=`. Any other is a
/// character of what it stands in, so that a stray one hides no address
/// after it, and what a value holds is never read for another.
fn quoted(list: &str, offset: usize) -> Vec<Quoted> {
    let mut values = Vec::new();
    let mut place = 0_usize;
    let quote = |from: usize| {
        let found = list.get(from..)?.find('"')?;
        Some(from.saturating_add(found))
    };
    while let Some(open) = quote(place) {
        let before = list.get(place..open).unwrap_or_default();
        let named = before
            .trim_end_matches(BETWEEN)
            .strip_suffix('=')
            .map(|named| named.trim_end_matches(BETWEEN))
            .unwrap_or_default();
        let length = named
            .len()
            .saturating_sub(named.trim_end_matches(in_name).len());
        let inside = open.saturating_add(1);
        if length == 0 {
            place = inside;
            continue;
        }
        let Some(close) = quote(inside) else {
            break;
        };
        let ended = offset.saturating_add(place).saturating_add(named.len());
        values.push(Quoted {
            name: ended.saturating_sub(length)..ended,
            inside: offset.saturating_add(inside)..offset.saturating_add(close),
        });
        place = close.saturating_add(1);
    }
    values
}

/// Whether `character` may stand in an attribute's name, in either case.
const fn in_name(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '-'
}

#[cfg(test)]
mod tests;
