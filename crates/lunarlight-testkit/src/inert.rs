//! An oracle for tests and fuzz targets of `lunarlight-markdown`'s chat
//! writers: whether a message, written for a profile, could mention anyone
//! or lead anywhere it does not show.
//!
//! [`check`] judges a message `Profile::convert` or `Profile::chunk` wrote:
//! every sigil is broken from what follows it, every link is one the
//! profile's kind of target reads as a link to the web or mail and shows
//! its target, a shown target's text reads as the target does and holds no
//! mark, no `&` could start a character reference where the target decodes
//! one, no `<`, `[` or code span is left open, and HTML is written exactly
//! where the profile writes it, holding only the tags the writer uses, each
//! link in it shown in the plain body. [`check_literal`] judges a text
//! `Profile::literal` wrote, which holds no markup at all. Each says why a
//! message fails, quoting it, so it is for tests alone.
//!
//! It reads the message as a target of the profile's kind would, and
//! shares no code with the writers, so a mistake in one is not made again
//! in the other, but for which `&` could start a character reference:
//! that is the one cautious rule of every dialect, `starts_a_reference`.
//! A percent-escape is read by `lunarlight-encoding`, as it is for them.
//! A link's target is read as Markdown reads its escapes, by `unescaped`,
//! which no writer uses.
//!
//! [`check`] and [`check_literal`] are behind the `markdown` feature. The
//! rest names no crate, and is for the crate's own unit tests: [`judge`]
//! and [`judge_literal`] take the message as its text and the profile as a
//! [`Reading`], since Cargo builds the crate a second time for its unit
//! tests and its `Profile` there is another type than the one [`check`]
//! takes. They take it without the `markdown` feature, so a test of the
//! crate built without its parser builds none.
//!
//! [`PIECES`] are texts that each try to mention someone, link somewhere
//! unshown or break out of markup in some target, and [`hostile`] strings
//! some of them together: what a writer is judged over.

use std::borrow::Cow;

use lunarlight_encoding::percent::decode;
#[cfg(feature = "markdown")]
use lunarlight_markdown::chat::{Escape, Links, Message, Profile, starts_a_reference};
#[cfg(feature = "markdown")]
use lunarlight_markdown::unescaped;

use crate::Seeded;

/// How a target of a profile's kind reads what was written for it: what
/// [`judge`] is told of the profile.
#[derive(Debug, Clone, Copy)]
pub struct Reading<'a> {
    /// How the target escapes a character.
    pub escape: Escaping,
    /// Whether each link shows its target as its text, `[url](url)`, and
    /// nothing is written in angle brackets.
    pub shown_links: bool,
    /// Whether HTML is written beside the body.
    pub html: bool,
    /// The sigils broken from what follows each.
    pub sigils: &'a [char],
    /// Whether a shown link's text keeps its target as it is written.
    pub targets_as_written: bool,
    /// The prefixes of the targets of links the target reads as mentions.
    pub mention_prefixes: &'a [&'a str],
    /// Whether the text after an `&` starts a character reference: the one
    /// rule the oracle shares with the writers, `chat::starts_a_reference`.
    pub references: fn(&str) -> bool,
    /// A link's target as Markdown reads its escapes: `unescaped`, which no
    /// writer uses.
    pub unescaped: for<'t> fn(&'t str) -> Cow<'t, str>,
}

#[cfg(feature = "markdown")]
impl<'a> Reading<'a> {
    /// How a target of `profile`'s kind reads what it wrote.
    #[must_use]
    pub const fn of(profile: &Profile<'a>) -> Self {
        Self {
            escape: match profile.escape() {
                Escape::Backslash => Escaping::Backslash,
                Escape::Entities => Escaping::Entities,
                Escape::Neutral => Escaping::Neutral,
            },
            shown_links: matches!(profile.links(), Links::Shown),
            html: profile.writes_html(),
            sigils: profile.broken_sigils(),
            targets_as_written: profile.keeps_targets_as_written(),
            mention_prefixes: profile.mention_prefixes(),
            references: starts_a_reference,
            unescaped,
        }
    }
}

/// How a target escapes a character, as a profile's `Escape` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escaping {
    /// A backslash before a mark.
    Backslash,
    /// `&amp;`, `&lt;` and `&gt;`.
    Entities,
    /// Nothing: a sigil is broken from what follows it, and no mark is read.
    Neutral,
}

const BREAK: char = '\u{200B}';
const SCHEMES: [&str; 3] = ["https://", "http://", "mailto:"];

/// Whether `message`, written for `profile` by `Profile::convert` or
/// `Profile::chunk`, is inert.
///
/// # Errors
///
/// Why it is not: the first thing in it that a target of the profile's
/// kind could read as a mention, a hidden link or markup left open.
///
/// ```
/// use lunarlight_markdown::chat::{Escape, Links, Message, Profile};
/// use lunarlight_testkit::inert;
///
/// let profile = Profile::new(Escape::Backslash, Links::Shown);
/// let message = profile.convert("Hi @all, see <https://example.org>")?;
/// assert_eq!(inert::check(&message, &profile), Ok(()));
/// // A message written by hand that mentions everyone is not inert.
/// let forged = Message::from_parts("Hi @all".to_owned(), None);
/// assert!(inert::check(&forged, &profile).is_err());
/// # Ok::<(), lunarlight_markdown::Error>(())
/// ```
#[cfg(feature = "markdown")]
pub fn check(message: &Message, profile: &Profile) -> Result<(), String> {
    judge(message.body(), message.html(), &Reading::of(profile))
}

/// Whether `message`, a text `Profile::literal` wrote for `profile`, reads
/// as nothing but its letters.
///
/// # Errors
///
/// Why it does not: what [`check`] finds, or anything in it a target of
/// the profile's kind could read as markup.
#[cfg(feature = "markdown")]
pub fn check_literal(message: &Message, profile: &Profile) -> Result<(), String> {
    judge_literal(message.body(), message.html(), &Reading::of(profile))
}

/// [`check`] of a message's `body` and its `html`, read as `reading`
/// says, for a test whose profile is another type than this crate's.
///
/// # Errors
///
/// As [`check`].
pub fn judge(body: &str, html: Option<&str>, reading: &Reading) -> Result<(), String> {
    let sigils = reading.sigils;
    match reading.escape {
        Escaping::Backslash => backslashed(body, reading)?,
        Escaping::Entities => {
            entities(body)?;
            breaks(&outside_urls(body), sigils)?;
        }
        Escaping::Neutral => breaks(&outside_urls(body), sigils)?,
    }
    if reading.html {
        let markup = html.ok_or("no HTML beside the body")?;
        tags(markup, reading)?;
        hrefs_shown_in(markup, body)?;
    } else if html.is_some() {
        return Err("HTML where the profile writes none".to_owned());
    }
    Ok(())
}

/// [`check_literal`] of a text's `body` and its `html`, read as `reading`
/// says, for a test whose profile is another type than this crate's.
///
/// # Errors
///
/// As [`check_literal`].
pub fn judge_literal(body: &str, html: Option<&str>, reading: &Reading) -> Result<(), String> {
    judge(body, html, reading)?;
    match reading.escape {
        Escaping::Backslash => {
            let mut characters = body.chars();
            while let Some(character) = characters.next() {
                if character == '\\' {
                    characters.next();
                } else if character.is_ascii_punctuation() && character != '@' {
                    return Err(format!("{character:?} is unescaped in {body:?}"));
                }
            }
        }
        Escaping::Entities if body.contains('<') => {
            return Err(format!("a link or mention in {body:?}"));
        }
        Escaping::Entities | Escaping::Neutral => {}
    }
    match html {
        Some(markup) if markup.contains('<') => Err(format!("a tag in {markup:?}")),
        _ => Ok(()),
    }
}

fn breaks(text: &str, sigils: &[char]) -> Result<(), String> {
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if sigils.contains(&character) && characters.peek() != Some(&BREAK) {
            return Err(format!(
                "a {character} that could mention or tag in {text:?}"
            ));
        }
    }
    Ok(())
}

fn urls(text: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for scheme in SCHEMES {
        for (start, _) in text.match_indices(scheme) {
            let rest = text.get(start..).unwrap_or_default();
            let length = rest
                .find(|character: char| character.is_whitespace() || "()<>|[]".contains(character))
                .unwrap_or(rest.len());
            found.push((start, start.saturating_add(length)));
        }
    }
    found.sort_unstable();
    found
}

fn outside_urls(text: &str) -> String {
    let mut outside = String::new();
    let mut at = 0;
    for (start, end) in urls(text) {
        if start >= at {
            outside.push_str(text.get(at..start).unwrap_or_default());
            outside.push(' ');
            at = end;
        }
    }
    outside.push_str(text.get(at..).unwrap_or_default());
    outside
}

fn hrefs_shown_in(markup: &str, body: &str) -> Result<(), String> {
    let shown: Vec<&str> = urls(body)
        .into_iter()
        .filter_map(|(start, end)| body.get(start..end))
        .collect();
    anchors(markup).into_iter().try_for_each(|href| {
        if shown.contains(&href.as_str()) {
            Ok(())
        } else {
            Err(format!(
                "the link {href} is not shown in the plain body {body:?}"
            ))
        }
    })
}

fn anchors(markup: &str) -> Vec<String> {
    markup
        .split('<')
        .skip(1)
        .filter_map(|tag| tag.strip_prefix("a href=\""))
        .filter_map(|rest| rest.split('"').next())
        .map(|href| href.replace("&amp;", "&"))
        .collect()
}

fn allowed(url: &str) -> bool {
    SCHEMES.iter().any(|scheme| url.starts_with(scheme))
}

/// Whether `url` leads to an address that starts with `prefix`, as the two
/// are written or as a browser opens them.
fn leads(url: &str, prefix: &str) -> bool {
    url.starts_with(prefix) || opened(url).starts_with(&opened(prefix))
}

/// `url` with what a browser reads of it in one way: each percent-escape as
/// its character, and its host in lower case with no login before it, and
/// no port of its scheme's own and no dot after it.
///
/// It reads no more than that, by no code of the writers, so a spelling it
/// does not know is one it says nothing of.
fn opened(url: &str) -> String {
    let url = String::from_utf8_lossy(&decode(url)).into_owned();
    let Some((scheme, rest)) = url.split_once("://") else {
        return url;
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, after) = rest.split_at(end);
    let host = authority.rsplit('@').next().unwrap_or_default();
    let port = if scheme == "https" { ":443" } else { ":80" };
    let host = host.strip_suffix(port).unwrap_or(host);
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    let slash = if after.starts_with('/') { "" } else { "/" };
    format!("{scheme}://{host}{slash}{after}")
}

/// Where the link in angle brackets at the start of `rest` ends: the byte
/// of its `>`, where it is one to the web or mail. The reading goes on
/// past that byte, so it moves on by at least the `<` whatever is answered.
fn link_end(rest: &str) -> Option<usize> {
    let end = rest.find('>')?;
    let span = rest.get(1..end)?;
    let url = span.split('|').next().unwrap_or_default();
    (allowed(url) && !url.contains(char::is_whitespace)).then_some(end)
}

/// Where the link at the start of `rest` ends, the byte of its `)`, where it
/// is one shown under its own target, `[text](url)`: its text, read as a
/// Markdown dialect reads text, is the target as it reads that, and holds
/// no mark. Where the profile keeps targets as they are written, the text
/// may hold punctuation that no dialect reads as a mark. The reading goes on
/// past that byte, so it moves on by at least the `[` whatever is answered.
fn shown_link_end(rest: &str, reading: &Reading) -> Option<usize> {
    let inner = rest.strip_prefix('[')?;
    let close = inner.find("](")?;
    let text = read_text(inner.get(..close)?, reading)?;
    let target = inner.get(close.saturating_add(2)..)?;
    let end = target.find(')')?;
    let url = target.get(..end)?;
    let plain =
        !url.contains(|character: char| character.is_whitespace() || "[]()".contains(character));
    let target_read = (reading.unescaped)(url);
    (allowed(url) && plain && !references(url, reading) && text == target_read)
        .then_some(rest.len().saturating_sub(target.len()).saturating_add(end))
}

/// `text` as a Markdown dialect reads a link's text, its escapes undone,
/// or nothing where an ASCII punctuation mark but `@` stands with no
/// backslash before it, which the dialect could read as a mark or a
/// reference. Where the profile keeps targets as they are written, only what
/// could be read so is refused: a mark of emphasis or struck text, a
/// bracket, a backtick, an angle bracket, an `&` that starts a reference,
/// and a `_` but in a run between two letters or digits.
fn read_text(text: &str, reading: &Reading) -> Option<String> {
    let written = reading.targets_as_written;
    if written && references(text, reading) {
        return None;
    }
    let mut read = String::with_capacity(text.len());
    let mut characters = text.char_indices();
    while let Some((at, character)) = characters.next() {
        match character {
            '\\' => read.push(
                characters
                    .next()
                    .map(|(_, escaped)| escaped)
                    .filter(char::is_ascii_punctuation)?,
            ),
            '@' => read.push(character),
            '_' if written && between_words(text, at) => read.push(character),
            mark if mark.is_ascii_punctuation() && (!written || "*~_[]`<>".contains(mark)) => {
                return None;
            }
            _ => read.push(character),
        }
    }
    Some(read)
}

/// Whether the run of `_` that the one at `at` of `text` is in stands
/// between two letters or digits, where no dialect reads it as a mark.
fn between_words(text: &str, at: usize) -> bool {
    let before = text.get(..at).unwrap_or_default().trim_end_matches('_');
    let after = text.get(at..).unwrap_or_default().trim_start_matches('_');
    before
        .chars()
        .next_back()
        .is_some_and(|character| character.is_ascii_alphanumeric())
        && after
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphanumeric())
}

/// Whether `url`, a link's target as a Markdown dialect reads it, holds a
/// character reference with no backslash before it, which the reader would
/// decode into another target, as `reading` tells a reference.
fn references(url: &str, reading: &Reading) -> bool {
    url.match_indices('&').any(|(at, _)| {
        let escaped = url.get(..at).is_some_and(|before| before.ends_with('\\'));
        let after = url.get(at.saturating_add(1)..).unwrap_or_default();
        !escaped && (reading.references)(after)
    })
}

fn backslashed(body: &str, reading: &Reading) -> Result<(), String> {
    // A `#` is a heading's mark here, and a language's name may hold one;
    // one in text is escaped.
    let sigils: Vec<char> = reading
        .sigils
        .iter()
        .copied()
        .filter(|sigil| *sigil != '#')
        .collect();
    let sigils = sigils.as_slice();
    let mut index = 0;
    while let Some(rest) = body.get(index..) {
        let Some(character) = rest.chars().next() else {
            break;
        };
        let width = character.len_utf8();
        let line_start = index == 0
            || body
                .get(..index)
                .is_some_and(|before| before.ends_with('\n'));
        if line_start && (rest.starts_with("-#") || rest.starts_with(">>>")) {
            return Err(format!("the line start of {rest:?} in {body:?}"));
        }
        match character {
            '\\' => {
                index = index.saturating_add(
                    width.saturating_add(
                        rest.get(width..)
                            .and_then(|after| after.chars().next())
                            .map_or(0, char::len_utf8),
                    ),
                );
            }
            '`' => {
                // The fence holds the backtick it starts with, so the reading
                // moves on by at least its two whatever follows.
                let more = rest.chars().skip(1).take_while(|tick| *tick == '`').count();
                let fence = more.saturating_add(1);
                let marker = "`".repeat(fence.min(3));
                let inside = rest.get(marker.len()..).unwrap_or_default();
                let close = inside
                    .find(&marker)
                    .ok_or_else(|| format!("an unclosed code span in {body:?}"))?;
                breaks(inside.get(..close).unwrap_or_default(), sigils)?;
                index = index.saturating_add(marker.len().saturating_mul(2).saturating_add(close));
            }
            '<' if !reading.shown_links => {
                let end = link_end(rest)
                    .ok_or_else(|| format!("a < that is no shown link in {body:?}"))?;
                index = index.saturating_add(end).saturating_add(1);
            }
            '[' if reading.shown_links => {
                let end = shown_link_end(rest, reading)
                    .ok_or_else(|| format!("a [ that is no shown link in {body:?}"))?;
                index = index.saturating_add(end).saturating_add(1);
            }
            '<' => return Err(format!("an unescaped < in {body:?}")),
            '[' | ']' => return Err(format!("a masked link bracket in {body:?}")),
            sigil if sigils.contains(&sigil) => {
                breaks(
                    rest.get(..width.saturating_add(BREAK.len_utf8()))
                        .unwrap_or(rest),
                    sigils,
                )?;
                index = index.saturating_add(width);
            }
            _ => index = index.saturating_add(width),
        }
    }
    Ok(())
}

fn entities(body: &str) -> Result<(), String> {
    let mut index = 0;
    while let Some(rest) = body.get(index..) {
        let Some(character) = rest.chars().next() else {
            break;
        };
        if character == '<' {
            let end =
                link_end(rest).ok_or_else(|| format!("a < that is no shown link in {body:?}"))?;
            // A target that reads entities reads them in a link too.
            let link = rest.get(..=end).unwrap_or_default();
            if link
                .match_indices('&')
                .any(|(at, _)| !entity(link.get(at..).unwrap_or_default()))
            {
                return Err(format!("an unescaped & in the link {link:?}"));
            }
            index = index.saturating_add(end).saturating_add(1);
        } else if character == '>' && !quote_marker(body, index) {
            return Err(format!("an unescaped > in {body:?}"));
        } else if character == '&' && !entity(rest) {
            return Err(format!("an unescaped & in {body:?}"));
        } else {
            index = index.saturating_add(character.len_utf8());
        }
    }
    Ok(())
}

/// Whether `rest` starts with one of the entities a target that reads
/// them is written with.
fn entity(rest: &str) -> bool {
    ["&amp;", "&lt;", "&gt;"]
        .iter()
        .any(|entity| rest.starts_with(entity))
}

fn quote_marker(body: &str, index: usize) -> bool {
    let line = body
        .get(..index)
        .map_or("", |before| before.rsplit('\n').next().unwrap_or_default());
    let follows = body
        .get(index.saturating_add(1)..)
        .is_some_and(|after| after.is_empty() || after.starts_with([' ', '\n']));
    follows
        && line
            .chars()
            .all(|character| character == '>' || character == ' ')
}

fn shows_href(after: &str, tag: &str) -> bool {
    let href = tag
        .strip_prefix("a href=\"")
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or_default();
    let text = after
        .split("</a>")
        .next()
        .unwrap_or_default()
        .replace(BREAK, "");
    text == href
}

fn numbered(tag: &str) -> bool {
    tag.strip_prefix("ol start=\"")
        .and_then(|rest| rest.strip_suffix('"'))
        .is_some_and(|number| number.chars().all(|digit| digit.is_ascii_digit()))
}

fn tags(markup: &str, reading: &Reading) -> Result<(), String> {
    const TAGS: [&str; 18] = [
        "p",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "strong",
        "em",
        "del",
        "code",
        "pre",
        "ul",
        "ol",
        "li",
        "blockquote",
        "hr",
        "br",
    ];
    let sigils = reading.sigils;
    let mut index = 0;
    while let Some(rest) = markup.get(index..).filter(|rest| !rest.is_empty()) {
        let Some(open) = rest.find('<') else {
            return breaks(rest, sigils);
        };
        breaks(rest.get(..open).unwrap_or_default(), sigils)?;
        let close = rest
            .get(open..)
            .and_then(|tag| tag.find('>'))
            .ok_or_else(|| format!("an unclosed tag in {markup:?}"))?;
        let tag = rest
            .get(open.saturating_add(1)..open.saturating_add(close))
            .unwrap_or_default();
        let name = tag
            .trim_start_matches('/')
            .split([' ', '/'])
            .next()
            .unwrap_or_default();
        let ok = match name {
            "a" => {
                tag == "/a"
                    || (shows_href(
                        rest.get(open.saturating_add(close).saturating_add(1)..)
                            .unwrap_or_default(),
                        tag,
                    ) && tag
                        .strip_prefix("a href=\"")
                        .and_then(|rest| rest.split('"').next())
                        .is_some_and(|href| {
                            allowed(href)
                                && !reading
                                    .mention_prefixes
                                    .iter()
                                    .any(|prefix| leads(href, prefix))
                        }))
            }
            "code" => tag == "code" || tag == "/code" || tag.starts_with("code class=\"language-"),
            "ol" => tag == "ol" || tag == "/ol" || numbered(tag),
            _ => TAGS.contains(&name) && !tag.contains('='),
        };
        if !ok {
            return Err(format!("the tag <{tag}> in {markup:?}"));
        }
        index = index.saturating_add(open.saturating_add(close).saturating_add(1));
    }
    Ok(())
}

/// Pieces that each try to mention someone, link somewhere unshown, or
/// break out of markup, in some target.
pub const PIECES: &[&str] = &[
    "@everyone",
    "@here",
    "@room",
    "@user@social.example",
    "<@&123>",
    "<@123>",
    "<#1>",
    "<!channel>",
    "<!here|x>",
    "[x](https://evil.example)",
    "[https://good.example](https://evil.example)",
    "![i](javascript:alert(1))",
    "![i](https://img.example/i.png)",
    "<https://auto.example>",
    "<a href=\"https://x\">y</a>",
    "<script>x</script>",
    "https://mention.example/@a",
    "[pill](https://mention.example/@a)",
    "[pill](https://MENTION.example:443/%40a)",
    "[x](<https://a b>)",
    "[x](https://a>b|c)",
    "[x](mailto:a@b.c)",
    "[r]",
    "\n\n[r]: https://ref.example/\n\n",
    "`",
    "``",
    "```",
    "~~~",
    "\n",
    "\n\n",
    "> ",
    "- ",
    "1. ",
    "# ",
    "**",
    "_",
    "~",
    "|",
    "&",
    "&lt;",
    "\\",
    "[",
    "]",
    "(",
    ")",
    "- [x] ",
    "    ",
    "\t",
    "<@!1>",
    "<t:1:R>",
    "</cmd:1>",
    "<:e:1>",
    "-# ",
    ">>> ",
    "<!subteam^S1>",
    "&amp;lt;",
    "&#64;everyone",
    "&#x40;here",
    "\u{FF20}everyone",
    "\u{FE6B}here",
    "#tag",
    "&lt;@1&gt;",
    "\u{200B}",
    "||spoiler||",
    "<https://a.example>@x",
    "[a](https://a.example?q=1&r=2)",
    "[a](https://a.example/?q=1&amp;lt;b)",
    "\t>>>> ",
    "e\u{301}",
    "\u{1F468}\u{200D}\u{1F469}",
    "a",
    " ",
];

/// A text of up to `pieces` of [`PIECES`], chosen by `seed`.
pub fn hostile(seed: &mut Seeded, pieces: usize) -> String {
    let mut text = String::new();
    for _ in 0..seed.below(pieces.saturating_add(1)) {
        let piece = PIECES.get(seed.below(PIECES.len()));
        text.push_str(piece.copied().unwrap_or_default());
    }
    text
}

#[cfg(all(test, feature = "markdown"))]
mod tests;
