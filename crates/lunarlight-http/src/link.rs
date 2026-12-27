//! The links a response points onward with (RFC 8288).

use std::fmt;
use std::iter::Peekable;
use std::str::CharIndices;

use lunarlight_secret::{Secret, SecretText};

use crate::field::{self, Reading, tchar};

/// The most bytes of `Link` read, all its lines together. A page of results
/// links to a handful of others; a field this long is not describing them.
pub const MOST_BYTES: usize = 16 << 10;

/// The most links read from one response.
pub const MOST_LINKS: usize = 64;

/// The most parameters read on one link.
pub const MOST_PARAMETERS: usize = 16;

/// The parameters whose values are shown.
///
/// Each describes the link in a grammar of its own that leaves no room for a
/// credential. Any other may carry one: `anchor` is a URI, and a service may
/// sign it as readily as the target.
const SHOWN: &[&str] = &["hreflang", "media", "rel", "rev", "title", "title*", "type"];

/// One link a response points onward with: where it leads, and what it is to
/// the response.
///
/// The target is held as written, unresolved: a relative one is read against
/// the URL that was asked for, or against the link's `anchor`, and only the
/// caller has those. It is held as a secret, because a service that links to
/// the next page of a listing often signs that link. Its `Debug` shows it
/// redacted.
#[derive(Clone, PartialEq, Eq)]
pub struct Link {
    target: SecretText,
    relations: Vec<String>,
    parameters: Vec<(String, SecretText)>,
}

impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Link")
            .field("target", &self.target.without_credentials())
            .field("relations", &self.relations)
            .field("parameters", &self.parameters)
            .finish()
    }
}

impl Link {
    /// Every link in `text`, one value of a `Link` field or all its values
    /// joined by commas, in the order they were written.
    ///
    /// # Errors
    ///
    /// Where the text is longer than [`MOST_BYTES`], holds more than
    /// [`MOST_LINKS`] links or a link with more than [`MOST_PARAMETERS`]
    /// parameters, or is not written as RFC 8288 says, as [`LinkError`]
    /// says.
    pub fn parse(text: &str) -> Result<Vec<Self>, LinkError> {
        read(text, Rule::Strict)
    }

    /// Every link in `text` that can be read, in the order they were
    /// written, each link that cannot passed over.
    ///
    /// Some services write a field with one link no reader takes, a target
    /// with a space in it or a parameter with no name, beside the links a
    /// caller wants, such as the next page of a listing. A link not written
    /// as RFC 8288 says, or with more than [`MOST_PARAMETERS`] parameters,
    /// is passed over to the next comma outside a target and a quoted
    /// string, and the rest are read as [`parse`](Self::parse) reads them.
    /// A target is one where a link starts, and a quoted string one where a
    /// parameter's value starts: a `<` or a `"` anywhere else is a
    /// character like any other. A target or a quoted string left open runs
    /// to the end of the text, and so is passed over with all that follows
    /// it: where it would have ended cannot be told.
    ///
    /// # Errors
    ///
    /// Where the text is longer than [`MOST_BYTES`], or holds more than
    /// [`MOST_LINKS`] links that can be read, as [`LinkError`] says: the
    /// bounds are the same as for a strict reading, and a field past them is
    /// refused whole.
    pub fn parse_lenient(text: &str) -> Result<Vec<Self>, LinkError> {
        read(text, Rule::Lenient)
    }

    /// Every link in `text` as it is written, its target unchecked, in the
    /// order they were written: for a caller that judges each target
    /// itself, so that a target no strict reading takes reaches it to be
    /// refused in its own words, rather than passed over unsaid.
    ///
    /// The text is split into links as [`parse_lenient`](Self::parse_lenient)
    /// splits it, at each comma outside a target and a quoted string, and a
    /// part written as `<target>` and the parameters each `;` leads is a
    /// link: any other part is passed over, and so is one with more than
    /// [`MOST_PARAMETERS`] parameters. The target is whatever stands
    /// between the `<` and the first `>`, a space, a control character or
    /// another `<` among it, so it is held apart from a [`Link`]'s, as a
    /// [`WrittenLink`]'s [`target_unchecked`](WrittenLink::target_unchecked).
    /// The parameters are read as for any link: each named in any case, and
    /// the relations those of the first `rel`, split at white space and
    /// matched in any case.
    ///
    /// # Errors
    ///
    /// Where the text is longer than [`MOST_BYTES`], or holds more than
    /// [`MOST_LINKS`] links that can be read, as [`LinkError`] says: the
    /// bounds are the same as for the other readings, and a field past them
    /// is refused whole.
    pub fn parse_as_written(text: &str) -> Result<Vec<WrittenLink>, LinkError> {
        read(text, Rule::AsWritten).map(|links| links.into_iter().map(WrittenLink).collect())
    }

    /// Where the link leads, as it was written.
    #[must_use]
    pub const fn target(&self) -> &SecretText {
        &self.target
    }

    /// What the link is to the response, each relation as it was written: the
    /// first `rel` parameter, split where it holds more than one. A link may
    /// be several things at once, as `rel="next last"` says.
    pub fn relations(&self) -> impl Iterator<Item = &str> {
        self.relations.iter().map(String::as_str)
    }

    /// Whether the link is `relation` to the response, such as `next`,
    /// `deprecation` or `sunset`.
    ///
    /// A relation is matched whatever its case (RFC 8288, section 2.1),
    /// a registered name and one written as a URI alike.
    #[must_use]
    pub fn is(&self, relation: &str) -> bool {
        self.relations
            .iter()
            .any(|held| held.eq_ignore_ascii_case(relation))
    }

    /// The value of the parameter `name`, such as `type` or `title`, or
    /// nothing where it was not written. The first where it was written more
    /// than once, as RFC 8288 has `rel` read.
    ///
    /// A parameter written without a value has an empty one. A value is held
    /// as a secret unless its parameter cannot carry one, as `type` and
    /// `title` cannot.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&SecretText> {
        field::parameter(&self.parameters, name)
    }

    /// Every parameter, in the order written, each name in lower case: names
    /// carry no case.
    pub fn parameters(&self) -> std::slice::Iter<'_, (String, SecretText)> {
        self.parameters.iter()
    }
}

/// One link as it is written, its target unchecked, as
/// [`Link::parse_as_written`] reads it.
///
/// Its target may hold what no URI reference does, a space, a control
/// character or a `<`, so it is no [`Link`], and is reached through
/// [`target_unchecked`](Self::target_unchecked) alone: a caller that
/// follows it judges it first. It is held as a secret, as a [`Link`]'s is,
/// and its `Debug` shows it redacted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenLink(Link);

impl WrittenLink {
    /// Where the link leads, as it was written and unchecked: whatever
    /// stands between its `<` and its first `>`.
    #[must_use]
    pub const fn target_unchecked(&self) -> &SecretText {
        self.0.target()
    }

    /// What the link is to the response, as [`Link::relations`] says.
    pub fn relations(&self) -> impl Iterator<Item = &str> {
        self.0.relations()
    }

    /// Whether the link is `relation` to the response, whatever its case,
    /// as [`Link::is`] says.
    #[must_use]
    pub fn is(&self, relation: &str) -> bool {
        self.0.is(relation)
    }

    /// The value of the parameter `name`, as [`Link::parameter`] says.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&SecretText> {
        self.0.parameter(name)
    }

    /// Every parameter, as [`Link::parameters`] says.
    pub fn parameters(&self) -> std::slice::Iter<'_, (String, SecretText)> {
        self.0.parameters()
    }
}

/// How a field's links are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// As RFC 8288 writes them, the field refused at the first that is not.
    Strict,
    /// As RFC 8288 writes them, each that is not passed over.
    Lenient,
    /// As the lenient reading reads them, with the target unchecked.
    AsWritten,
}

/// Every link in `text`, read by `rule`.
fn read(text: &str, rule: Rule) -> Result<Vec<Link>, LinkError> {
    if text.len() > MOST_BYTES {
        return Err(LinkError::TooLong);
    }
    let mut links = Vec::new();
    for element in elements(text) {
        // An empty element of a list is read past (RFC 9110, section
        // 5.6.1).
        if element.trim_start_matches([' ', '\t']).is_empty() {
            continue;
        }
        // Strictly, a field of more links than are read is refused before
        // the one past the bound is looked at; otherwise only a link that
        // can be read counts, so the bound is checked once one is.
        if rule == Rule::Strict && links.len() == MOST_LINKS {
            return Err(LinkError::TooMany);
        }
        match link_in(element, rule != Rule::AsWritten) {
            Ok(_) if links.len() == MOST_LINKS => return Err(LinkError::TooMany),
            Ok(link) => links.push(link),
            Err(refused) if rule == Rule::Strict => return Err(refused),
            Err(_) => {}
        }
    }
    Ok(links)
}

/// `element`, one element of the list, read whole as a link: `<target>`
/// and its parameters, and nothing after them but white space. Where
/// `checked`, the target is held to the grammar of a URI reference.
fn link_in(element: &str, checked: bool) -> Result<Link, LinkError> {
    let mut reading = Reading(element);
    reading.space();
    let link = reading.link(checked)?;
    reading.space();
    if reading.done() {
        Ok(link)
    } else {
        Err(LinkError::Malformed)
    }
}

/// Whether `target` is held to the grammar of a URI reference as a link's
/// target is: no white space, control character or `<` in it, as a strict
/// reading takes one.
pub(crate) fn is_reference(target: &str) -> bool {
    !target.contains(|c: char| c == '<' || c.is_whitespace() || c.is_control())
}

/// What is left of a field, read a character at a time.
type Chars<'t> = Peekable<CharIndices<'t>>;

/// The elements of the list `text`, in order, each up to the comma that
/// ends it, an empty one among them where two commas stand together.
///
/// A comma ends an element where it stands outside a target and a quoted
/// string, and each of those is read where the grammar has one: a target
/// where an element starts, after any white space, running to its first
/// `>`, and a quoted string where a parameter's value starts, after its
/// name, `=` and any white space, running to its closing quote, each `\`
/// in it escaping the character after it. A `<` or a `"` anywhere else is
/// a character like any other, so a stray one in a link that cannot be read
/// does not take the links after it with it. A target or a quoted string
/// left open runs to the end of the text, and so takes all that follows
/// it: where it would have ended cannot be told.
fn elements(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let (element, after) = element(rest?);
        rest = after;
        Some(element)
    })
}

/// The element `text` starts with, and what follows the comma that ends it
/// where one does, as [`elements`] reads them.
fn element(text: &str) -> (&str, Option<&str>) {
    let mut chars = text.char_indices().peekable();
    skip(&mut chars, |c| c == ' ' || c == '\t');
    if chars.next_if(|&(_, c)| c == '<').is_some() && !chars.any(|(_, c)| c == '>') {
        return (text, None);
    }
    while let Some((at, c)) = chars.next() {
        match c {
            ',' => {
                let (element, after) = text.split_at(at);
                return (element, after.get(1..));
            }
            ';' if !past_value(&mut chars) => return (text, None),
            _ => {}
        }
    }
    (text, None)
}

/// Past a parameter's name and the start of its value, after its `;`, and
/// past the whole value where it is a quoted string. Whether that string,
/// where there is one, is closed.
fn past_value(chars: &mut Chars<'_>) -> bool {
    skip(chars, |c| c == ' ' || c == '\t');
    let named = chars.peek().is_some_and(|&(_, c)| tchar(c));
    skip(chars, tchar);
    skip(chars, |c| c == ' ' || c == '\t');
    if !named || chars.next_if(|&(_, c)| c == '=').is_none() {
        return true;
    }
    skip(chars, |c| c == ' ' || c == '\t');
    if chars.next_if(|&(_, c)| c == '"').is_none() {
        return true;
    }
    while let Some((_, c)) = chars.next() {
        match c {
            '"' => return true,
            '\\' => {
                chars.next();
            }
            _ => {}
        }
    }
    false
}

/// Past every character next that `wanted` takes.
fn skip(chars: &mut Chars<'_>, wanted: impl Fn(char) -> bool) {
    while chars.next_if(|&(_, c)| wanted(c)).is_some() {}
}

/// Why the links a response points onward with could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LinkError {
    /// The field is longer than [`MOST_BYTES`].
    TooLong,
    /// It holds more than [`MOST_LINKS`] links, or a link more than
    /// [`MOST_PARAMETERS`] parameters.
    TooMany,
    /// It is not written as RFC 8288 says.
    Malformed,
}

impl LinkError {
    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::TooMany => "too_many",
            Self::Malformed => "malformed",
        }
    }
}

/// The reason, and never the field: it holds the targets, and a target may be
/// signed.
impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLong => "its links are longer than are read",
            Self::TooMany => "it has more links, or parameters on a link, than are read",
            Self::Malformed => "its links are not written as RFC 8288 says",
        })
    }
}

impl std::error::Error for LinkError {}

/// Why the next page a response names is not followed, as
/// [`Response::next_page`](crate::Response::next_page) reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum NextPageError {
    /// Its `Link` fields cannot be read, as the [`LinkError`] says.
    Links(LinkError),
    /// The next page is at another origin than the page that names it,
    /// the one it is at where it has one: an origin holds no credential,
    /// so it is shown. A page that is no URL a reference is resolved
    /// against leads to none, and a next page with a login in it is at
    /// none.
    Elsewhere(Option<String>),
}

impl NextPageError {
    /// The reason's name, in `snake_case`: the [`LinkError`]'s where the
    /// links cannot be read, and `elsewhere`.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Links(refused) => refused.kind(),
            Self::Elsewhere(_) => "elsewhere",
        }
    }
}

/// The reason, the origin the next page is at among it, and nothing of the
/// page's path or query, which a service may sign.
impl fmt::Display for NextPageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Links(refused) => refused.fmt(f),
            Self::Elsewhere(Some(origin)) => {
                write!(f, "the next page is at {origin}, not at the page's origin")
            }
            Self::Elsewhere(None) => {
                f.write_str("the next page is at no origin that is the page's")
            }
        }
    }
}

impl std::error::Error for NextPageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Links(refused) => Some(refused),
            Self::Elsewhere(_) => None,
        }
    }
}

/// The next page a response names, as
/// [`Response::next_page_as_written`](crate::Response::next_page_as_written)
/// reads it: one to follow, or the `next` link handed back as it was
/// written, for the caller to refuse in its own words.
#[derive(Clone, PartialEq, Eq)]
pub enum NextPage {
    /// The next page's URL, resolved against the page and at its origin,
    /// given as [`Response::next_page`](crate::Response::next_page) gives
    /// one: its origin shown and the rest held as a secret.
    At(SecretText),
    /// A `next` link whose target is not followed, as it was written, and
    /// why. Nothing words it here: the caller that reads links as written
    /// judges each target itself, and says so in its own words.
    Untaken {
        /// The link, its target as written and unchecked.
        link: WrittenLink,
        /// Why its target is not followed.
        why: Untaken,
    },
}

impl fmt::Debug for NextPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::At(url) => f
                .debug_tuple("At")
                .field(&url.without_credentials())
                .finish(),
            Self::Untaken { link, why } => f
                .debug_struct("Untaken")
                .field("link", link)
                .field("why", why)
                .finish(),
        }
    }
}

/// Why the target of a `next` link read as written is not followed.
///
/// It has no `Display`: a caller that reads links as written words its own
/// refusal, and [`kind`](Self::kind) names the reason alike in every
/// language.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Untaken {
    /// The target is no URI reference: it holds white space, a control
    /// character or a `<`, which a strict reading refuses a link for.
    Unreadable,
    /// The target resolves to another origin than the page that names it,
    /// the one it is at where it has one, as
    /// [`NextPageError::Elsewhere`] says: an origin holds no credential,
    /// so it is given. A page that is no URL a reference is resolved
    /// against leads to none, and a next page with a login in it is at
    /// none.
    Elsewhere(Option<String>),
}

impl Untaken {
    /// The reason's name, in `snake_case`: `unreadable` or `elsewhere`, the
    /// same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::Elsewhere(_) => "elsewhere",
        }
    }
}

/// A link, read from a field.
impl Reading<'_> {
    /// `<target>` and its parameters, the target held, where `checked`, to
    /// the grammar of a URI reference: no white space, control character or
    /// `<` in it.
    fn link(&mut self, checked: bool) -> Result<Link, LinkError> {
        if !self.eat('<') {
            return Err(LinkError::Malformed);
        }
        let (target, rest) = self.0.split_once('>').ok_or(LinkError::Malformed)?;
        if checked && !is_reference(target) {
            return Err(LinkError::Malformed);
        }
        self.0 = rest;
        let mut parameters = Vec::new();
        loop {
            self.space();
            if !self.eat(';') {
                break;
            }
            if parameters.len() == MOST_PARAMETERS {
                return Err(LinkError::TooMany);
            }
            parameters.push(self.parameter()?);
        }
        let relations = parameters
            .iter()
            .find(|(name, _)| name == "rel")
            .map(|(_, value)| {
                value
                    .expose()
                    .split_ascii_whitespace()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Ok(Link {
            target: SecretText::secret(Secret::new(target.to_owned())),
            relations,
            parameters,
        })
    }

    /// `name`, `name=token` or `name="quoted"`, after its `;`.
    fn parameter(&mut self) -> Result<(String, SecretText), LinkError> {
        self.space();
        let name = self
            .token()
            .ok_or(LinkError::Malformed)?
            .to_ascii_lowercase();
        self.space();
        let value = if self.eat('=') {
            self.space();
            if self.eat('"') {
                self.quoted().ok_or(LinkError::Malformed)?
            } else {
                self.token().ok_or(LinkError::Malformed)?.to_owned()
            }
        } else {
            String::new()
        };
        let value = SecretText::secret_if(value, !SHOWN.contains(&name.as_str()));
        Ok((name, value))
    }
}

#[cfg(test)]
mod tests;
