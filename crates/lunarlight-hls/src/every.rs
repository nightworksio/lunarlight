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
//!   each value of an attribute named `URI`, in any case, or with a name that
//!   ends in `-URI`, as `SERVER-URI` and `X-ASSET-URI` do, and of
//!   `X-ASSET-LIST`, in quotes or not;
//! - the whole value of a tag whose name ends in `PREFETCH`, as
//!   `EXT-X-PREFETCH` names the segment to come, and of any other that opens
//!   with a scheme and `://`.
//!
//! So it finds every address [`read`](crate::read) finds in a playlist it
//! reads, and others beside them.
//!
//! A value with no quotes, or whose quote nothing closes, runs to the next
//! comma or the end of its line, whatever it holds, a quote or a space
//! among them: a player that ends it sooner reads a part of what is
//! replaced, and never what is left. A new address is written there in
//! quotes, and one that is kept is left as it is.
//!
//! What a player would have to read otherwise than any of these is not
//! found: an address in a comment, in the title of an `EXTINF`, or in an
//! attribute of another name, such as the `tvg-logo` and `url-tvg` of a list
//! of channels.
//!
//! A line ends at a lone `\r` too, since a player that ends one there finds
//! an address after it, and one that does not reads a part of a line that
//! was no address to it.

use std::borrow::Cow;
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

/// The attributes an `EXT-X-DEFINE` defines a variable with.
const DEFINING: [&str; 4] = ["NAME", "VALUE", "IMPORT", "QUERYPARAM"];

/// How the name ends of a tag whose value is the address of what is to come.
const PREFETCH: &str = "PREFETCH";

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

    /// Every address, in the order they are written. One in a tag names it,
    /// and the attribute it is the value of, in capitals.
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
/// each `URI` of a tag, known or not, in quotes or not.
///
/// A variable is replaced where the text defines it on an earlier line, as
/// [`read`](crate::read) replaces one, and an address that refers to one it
/// does not define, or whose variables hold nothing, is given as it is
/// written. The role of a line is [`Role::Variant`] where it is the first
/// after an `EXT-X-STREAM-INF`. The whole value of a tag is of
/// [`Role::Attribute`], and names its tag and no attribute.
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
/// let text = "\u{feff}#EXT-X-SUBS:LANG=en, uri = en.vtt\n\tseg.ts?{$unknown}\n# URI=\"left\"\n";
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
        // The empty line after the last line end is no line, and a text of
        // nothing has none.
        if line.whole.is_empty() {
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

/// What an address, or the value of an attribute, is written as: places in
/// the text it was found in.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Value {
    /// What a new address takes the place of.
    span: Range<usize>,
    /// What it says, without the quote nothing closes that it may open with.
    inside: Range<usize>,
    /// Whether it is an attribute's, with no quotes around it.
    unquoted: bool,
}

impl Value {
    /// What is written at `span`, and nothing around it.
    const fn whole(span: Range<usize>) -> Self {
        let inside = span.start..span.end;
        Self {
            span,
            inside,
            unquoted: false,
        }
    }
}

/// An address as it was found.
struct Found {
    line: usize,
    role: Role,
    tag: Option<String>,
    attribute: Option<String>,
    value: Value,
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
            return Err(Error::new(
                Kind::TooManyLines { most: limit },
                self.text,
                at,
            ));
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
            return self.found(Found {
                line,
                role,
                tag: None,
                attribute: None,
                value: Value::whole(start..end),
            });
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
        if tag == VARIANT {
            self.variant = true;
        }
        let defines = tag == DEFINE;
        let takes = |name: &str| is_address(name) || (defines && DEFINING.contains(&name));
        let mut values = values(self.part(list..span.end), list, takes);
        if defines {
            self.define(&values)?;
        }
        values.retain(|(name, value)| is_address(name) && !value.inside.is_empty());
        let whole = self.whole(list..span.end);
        let ahead = tag.ends_with(PREFETCH) && values.is_empty();
        if !whole.is_empty() && (ahead || has_scheme(self.part(whole.clone()))) {
            return self.found(Found {
                line,
                role: Role::Attribute,
                tag: Some(tag),
                attribute: None,
                value: Value::whole(whole),
            });
        }
        let mut first = true;
        for (name, value) in values {
            if !std::mem::take(&mut first) {
                self.beside = self.beside.saturating_add(1);
                self.counted(line, value.inside.start)?;
            }
            self.found(Found {
                line,
                role: Role::Attribute,
                tag: Some(tag.clone()),
                attribute: Some(name),
                value,
            })?;
        }
        Ok(())
    }

    /// Where the whole value of a tag is, of which `span` is all after its
    /// name.
    fn whole(&self, span: Range<usize>) -> Range<usize> {
        let after = self.part(span.clone()).trim_start_matches(BETWEEN);
        let value = after.strip_prefix(':').unwrap_or(after);
        let value = value.trim_start_matches(BETWEEN);
        span.end.saturating_sub(value.len())..span.end
    }

    /// Keeps the address `found`.
    fn found(&mut self, found: Found) -> Result<(), Error> {
        let Value {
            span,
            inside,
            unquoted,
        } = found.value;
        let mut reference = self.replaced(inside.clone())?;
        // Variables that hold nothing leave no address to replace one with.
        if reference.is_empty() {
            self.part(inside).clone_into(&mut reference);
        }
        let resolved = resolve(self.base.unwrap_or(&reference), &reference);
        self.addresses.push(Address {
            line: found.line,
            span,
            role: found.role,
            tag: found.tag.map(Cow::Owned),
            attribute: found.attribute.map(Cow::Owned),
            unquoted,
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
                Err(Error::new(Kind::TooExpanded { most: limit }, self.text, at))
            }
        }
    }

    /// The variable an `EXT-X-DEFINE` of `values` defines, where it defines
    /// one that no line before it did.
    fn define(&mut self, values: &[(String, Value)]) -> Result<(), Error> {
        let get = |wanted: &str| {
            values
                .iter()
                .find(|(name, _)| name == wanted)
                .map(|(_, value)| value.inside.clone())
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

/// Whether `value` opens with a scheme and `://`, as the address of a host
/// does.
fn has_scheme(value: &str) -> bool {
    value.split_once("://").is_some_and(|(scheme, _)| {
        let mut characters = scheme.chars();
        characters
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
            && characters.all(|one| one.is_ascii_alphanumeric() || matches!(one, '+' | '-' | '.'))
    })
}

/// The value of every attribute in `list` whose name, in capitals, `takes`
/// says is asked for, with that name. The first byte of `list` is byte
/// `offset` of the text it is in.
///
/// What a quoted value holds is never read for another attribute, whatever
/// the name of its own. What a value with no quotes holds is, where its name
/// is not asked for, since only who knows that attribute knows where it ends.
fn values(list: &str, offset: usize, takes: impl Fn(&str) -> bool) -> Vec<(String, Value)> {
    let mut values = Vec::new();
    let at = |place: usize| offset.saturating_add(place);
    let mut place = 0_usize;
    while let Some(equals) = after(list, place, '=') {
        let next = equals.saturating_add(1);
        let named = name_before(list, place, equals);
        let name = list
            .get(named.clone())
            .unwrap_or_default()
            .to_ascii_uppercase();
        let rest = list.get(next..).unwrap_or_default();
        let value = rest.trim_start_matches(BETWEEN);
        let opens = list.len().saturating_sub(value.len());
        let quoted = value.starts_with('"');
        let inside = opens.saturating_add(usize::from(quoted));
        let closes = (quoted && !name.is_empty())
            .then(|| closing(list, inside))
            .flatten();
        if let Some(close) = closes {
            if takes(&name) {
                values.push((name, Value::whole(at(inside)..at(close))));
            }
            place = close.saturating_add(1);
        } else if takes(&name) && is_parted(list, place, named.start) {
            let comma = value
                .find(',')
                .map_or(list.len(), |comma| opens.saturating_add(comma));
            let written = list.get(opens..comma).unwrap_or_default();
            let ends = opens.saturating_add(written.trim_end_matches(BETWEEN).len());
            values.push((
                name,
                Value {
                    span: at(opens)..at(ends),
                    inside: at(inside.min(ends))..at(ends),
                    unquoted: true,
                },
            ));
            place = comma;
        } else {
            place = next;
        }
    }
    values
}

/// Where the first `character` of `list` is, from `place` on.
fn after(list: &str, place: usize, character: char) -> Option<usize> {
    let found = list.get(place..)?.find(character)?;
    Some(place.saturating_add(found))
}

/// Where the attribute's name right before the `=` at `equals` is, from
/// `place` on, which is nowhere where there is none.
fn name_before(list: &str, place: usize, equals: usize) -> Range<usize> {
    let before = list.get(place..equals).unwrap_or_default();
    let named = before.trim_end_matches(BETWEEN);
    let start = named.trim_end_matches(in_name).len();
    place.saturating_add(start)..place.saturating_add(named.len())
}

/// Whether a name that starts at `start` is parted from what is before it, or
/// follows right after the quoted value that ended at `place`. A `uri=` in the
/// query of an address is no attribute.
fn is_parted(list: &str, place: usize, start: usize) -> bool {
    let before = list.get(..start).unwrap_or_default();
    before.ends_with([',', ':', ' ', '\t']) || (start == place && before.ends_with('"'))
}

/// The quote that closes the value whose first character is at `inside`, or
/// `None` where nothing does: where there is none, and where the next one
/// opens the value of another attribute, as in `URI="a,NAME="b"`.
fn closing(list: &str, inside: usize) -> Option<usize> {
    let close = after(list, inside, '"')?;
    let held = list.get(inside..close)?.trim_end_matches(BETWEEN);
    let rest = list.get(close.saturating_add(1)..)?;
    let ended = rest.is_empty() || rest.starts_with([',', ' ', '\t']);
    (ended || !held.ends_with('=')).then_some(close)
}

/// Whether `character` may stand in an attribute's name, in either case.
const fn in_name(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '-'
}

#[cfg(test)]
mod tests;
