//! A robots.txt, read as RFC 9309 reads it, within bounds.

mod agent;
#[cfg(test)]
mod tests;

use std::ops::Range;

pub use agent::{Agent, Grouping, Verdict};

use crate::limits::Limits;
use crate::path::encoded;

/// What RFC 9309 counts as white space around a record's key and value.
const SPACE: [char; 2] = [' ', '\t'];

/// The most a crawl delay says, in seconds: what a site writes past it, it
/// means as never, and a count of milliseconds stays exact in every
/// language's numbers.
pub const MOST_CRAWL_DELAY_SECONDS: u64 = 1_000_000_000;

/// Whether a robots.txt was read, and if not, what its answer means.
///
/// RFC 9309's section 2.3.1 reads the status of the answer to
/// `/robots.txt`: a file that was read says what it says; one that is
/// unavailable, a 4xx, says nothing, so everything may be fetched; one that
/// is unreachable, a 5xx or no answer, cannot say, so nothing may.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Availability {
    /// The answer was a success, and its text was read.
    Read,
    /// The answer was a 4xx other than 429, or a redirect the caller did
    /// not follow to its end: there is no robots.txt, and every path is
    /// allowed.
    Unavailable,
    /// The answer was a 5xx or a 429, or there was none: the site cannot
    /// say what it allows, and every path is disallowed.
    Unreachable,
}

impl Availability {
    /// Its name, in `snake_case`, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Unavailable => "unavailable",
            Self::Unreachable => "unreachable",
        }
    }
}

/// A rule of a group: a path it allows or disallows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Rule {
    allows: bool,
    /// The pattern as it is matched, percent-encoded as a path is.
    encoded: String,
    /// The pattern as the file writes it, its white space trimmed.
    pattern: String,
    line: usize,
}

impl Rule {
    /// Whether it is an `Allow`, rather than a `Disallow`.
    #[must_use]
    pub const fn allows(&self) -> bool {
        self.allows
    }

    /// Its pattern as the file writes it, its white space trimmed.
    #[must_use]
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// The line it is on, counted from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// How specific it is: RFC 9309's "most octets" of its pattern, as it
    /// is matched.
    fn octets(&self) -> usize {
        self.encoded.len()
    }
}

/// Whom a `User-agent` line names.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Name {
    /// `*`: every crawler that no group names.
    Star,
    /// A product token, in lower case. It is empty where the line starts
    /// with no character a token is made of, and names no crawler then.
    Product(String),
}

impl Name {
    /// Whom the value of a `User-agent` line names.
    fn of(value: &str) -> Self {
        if value.starts_with('*') {
            Self::Star
        } else {
            Self::Product(token(value))
        }
    }
}

/// The product token `agent` starts with, in lower case: its run of the
/// letters, `_` and `-` RFC 9309 makes a token of, so that `ExampleBot`,
/// `examplebot/1.0` and `ExampleBot (+https://example.com/bot)` are one.
pub(crate) fn token(agent: &str) -> String {
    agent
        .chars()
        .take_while(|char| char.is_ascii_alphabetic() || matches!(char, '_' | '-'))
        .map(|char| char.to_ascii_lowercase())
        .collect()
}

/// A group: the crawlers its `User-agent` lines name, the rules that
/// follow them, and its crawl delay.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Group {
    names: Vec<Name>,
    /// Where its rules are among the file's: a group's rules follow each
    /// other.
    rules: Range<usize>,
    /// In milliseconds.
    delay: Option<u64>,
}

/// A robots.txt, read: its groups and their rules, the sitemaps it names,
/// and whether it was read at all.
///
/// A file is read line by line. A record is a key, a `:` and a value, with
/// a `#` and what follows it a comment, and a line that is no record is
/// passed over. A run of `User-agent` lines starts a group, which takes the
/// `Allow`, `Disallow` and `Crawl-delay` lines that follow; a `User-agent`
/// line after one of those starts the next group. Blank lines, `Sitemap`
/// lines and records of any other key end nothing, as RFC 9309 has a record
/// it does not define leave the groups as they are. A rule before every
/// `User-agent` line is in no group, and is not read.
///
/// `Crawl-delay` is no part of RFC 9309, and sites write it for the
/// crawlers that read it: a number of seconds, with a fraction or without,
/// read to the millisecond. A group with several holds the largest.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Robots {
    availability: Availability,
    groups: Vec<Group>,
    rules: Vec<Rule>,
    sitemaps: Vec<String>,
    cut: bool,
    skipped: usize,
    limits: Limits,
}

impl Robots {
    /// The robots.txt `text`, read within `limits`.
    ///
    /// A byte order mark at its start is passed over. The text is read up
    /// to the last line end within its first [`Limits::most_bytes`], and
    /// [`cut`](Self::cut) says when it went on past them: a line cut in two
    /// could say less than it was written to say, as a `Disallow: /admin`
    /// cut to `Disallow: /` says more.
    #[must_use]
    pub fn read(text: &str, limits: Limits) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let (text, cut) = within(text, limits.most_bytes());
        let mut reading = Reading {
            robots: Self {
                cut,
                ..Self::empty(Availability::Read, limits)
            },
            naming: false,
        };
        for (line, number) in lines(text).zip(1..) {
            reading.line(line, number);
        }
        reading.robots
    }

    /// What the answer to `/robots.txt` says, by its `status` and its
    /// `text`, as RFC 9309's section 2.3.1 reads it: a 2xx is read, a 3xx
    /// the caller did not follow to its end and a 4xx other than 429 are
    /// [`Availability::Unavailable`], and a 429, a 5xx and any other status
    /// [`Availability::Unreachable`].
    #[must_use]
    pub fn answered(status: u16, text: &str, limits: Limits) -> Self {
        match status {
            200..=299 => Self::read(text, limits),
            300..=399 | 400..=428 | 430..=499 => Self::empty(Availability::Unavailable, limits),
            _ => Self::empty(Availability::Unreachable, limits),
        }
    }

    /// A robots.txt that got no answer at all, a refused connection or a
    /// time out: [`Availability::Unreachable`], so every path is
    /// disallowed.
    #[must_use]
    pub fn unreachable() -> Self {
        Self::empty(Availability::Unreachable, Limits::new())
    }

    /// A robots.txt there is none of: [`Availability::Unavailable`], so
    /// every path is allowed.
    #[must_use]
    pub fn unavailable() -> Self {
        Self::empty(Availability::Unavailable, Limits::new())
    }

    fn empty(availability: Availability, limits: Limits) -> Self {
        Self {
            availability,
            groups: Vec::new(),
            rules: Vec::new(),
            sitemaps: Vec::new(),
            cut: false,
            skipped: 0,
            limits,
        }
    }

    /// Whether it was read, and if not, what its answer means.
    #[must_use]
    pub const fn availability(&self) -> Availability {
        self.availability
    }

    /// The addresses of the sitemaps it names, as it writes them, in order.
    #[must_use]
    pub fn sitemaps(&self) -> &[String] {
        &self.sitemaps
    }

    /// Whether the text went on past [`Limits::most_bytes`], so that what
    /// follows the last line end within them was not read.
    #[must_use]
    pub const fn cut(&self) -> bool {
        self.cut
    }

    /// How many rules were not read for their length, their wildcards or
    /// the number of rules before them. A caller that would rather not
    /// guess what they said stays away from a site that has some.
    #[must_use]
    pub const fn skipped(&self) -> usize {
        self.skipped
    }

    /// The rules that apply to the crawler whose product token `agent`
    /// starts with, gathered as `grouping` says.
    #[must_use]
    pub fn agent(&self, agent: &str, grouping: Grouping) -> Agent<'_> {
        Agent::new(self, &token(agent), grouping)
    }

    /// Whether the crawler `agent` may fetch `path`, the groups gathered as
    /// RFC 9309 gathers them: [`Agent::allows`] of
    /// [`agent`](Self::agent) with [`Grouping::Named`].
    #[must_use]
    pub fn allows(&self, agent: &str, path: &str) -> bool {
        self.agent(agent, Grouping::Named).allows(path)
    }
}

/// The longest start of `text` of at most `most` bytes that ends at a line
/// end, and whether that is less than all of it.
fn within(text: &str, most: usize) -> (&str, bool) {
    if text.len() <= most {
        return (text, false);
    }
    let head = text.as_bytes().get(..most).unwrap_or_default();
    let end = head
        .iter()
        .rposition(|byte| matches!(byte, b'\n' | b'\r'))
        .map_or(0, |at| at.saturating_add(1));
    (text.get(..end).unwrap_or_default(), true)
}

/// The lines of `text`, each without its end: `\r\n`, `\r` or `\n`, as
/// RFC 9309 ends a line. A text that ends with a line end has no empty line
/// after it.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
        let line = rest.get(..end).unwrap_or_default();
        let after = rest.get(end..).unwrap_or_default();
        rest = after
            .strip_prefix("\r\n")
            .or_else(|| after.strip_prefix('\r'))
            .or_else(|| after.strip_prefix('\n'))
            .unwrap_or(after);
        Some(line)
    })
}

/// A crawl delay of `value` seconds, in milliseconds: digits, and a `.`
/// and digits after them if it has a fraction, which is read to the
/// millisecond. Anything else is no delay.
fn delay(value: &str) -> Option<u64> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, "1"));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(whole) || !digits(fraction) {
        return None;
    }
    let seconds = whole.bytes().fold(0, |seconds: u64, byte| {
        seconds
            .saturating_mul(10)
            .saturating_add(u64::from(byte.saturating_sub(b'0')))
            .min(MOST_CRAWL_DELAY_SECONDS)
    });
    let millis = if value.contains('.') && seconds < MOST_CRAWL_DELAY_SECONDS {
        fraction
            .bytes()
            .chain([b'0'; 3])
            .take(3)
            .fold(0, |millis: u64, byte| {
                millis
                    .saturating_mul(10)
                    .saturating_add(u64::from(byte.saturating_sub(b'0')))
            })
    } else {
        0
    };
    Some(seconds.saturating_mul(1000).saturating_add(millis))
}

/// A file being read.
struct Reading {
    robots: Robots,
    /// Whether the last record of a group was a `User-agent` line, so that
    /// the next one names a crawler of the same group.
    naming: bool,
}

impl Reading {
    /// Reads the line `line`, which is the `number`th.
    fn line(&mut self, line: &str, number: usize) {
        let record = line.split_once('#').map_or(line, |(before, _)| before);
        let Some((key, value)) = record.split_once(':') else {
            return;
        };
        let value = value.trim_matches(SPACE);
        match key.trim_matches(SPACE).to_ascii_lowercase().as_str() {
            "user-agent" => self.user_agent(value),
            "allow" => self.rule(true, value, number),
            "disallow" => self.rule(false, value, number),
            "crawl-delay" => self.crawl_delay(value),
            "sitemap" if !value.is_empty() => self.robots.sitemaps.push(value.to_owned()),
            _ => {}
        }
    }

    fn user_agent(&mut self, value: &str) {
        let robots = &mut self.robots;
        if !self.naming {
            let at = robots.rules.len();
            robots.groups.push(Group {
                names: Vec::new(),
                rules: at..at,
                delay: None,
            });
            self.naming = true;
        }
        if let Some(group) = robots.groups.last_mut() {
            group.names.push(Name::of(value));
        }
    }

    fn rule(&mut self, allows: bool, value: &str, line: usize) {
        let robots = &mut self.robots;
        if robots.groups.is_empty() {
            return;
        }
        self.naming = false;
        // An empty pattern matches nothing: RFC 9309's empty `Disallow`
        // allows what it would have disallowed.
        if value.is_empty() {
            return;
        }
        let limits = robots.limits;
        // A pattern longer than the bound is skipped, so its encoding
        // stops just past it.
        let pattern = encoded(value, false, limits.most_rule_bytes());
        let wildcards = pattern.bytes().filter(|byte| *byte == b'*').count();
        if robots.rules.len() >= limits.most_rules()
            || pattern.len() > limits.most_rule_bytes()
            || wildcards > limits.most_wildcards()
        {
            robots.skipped = robots.skipped.saturating_add(1);
            return;
        }
        robots.rules.push(Rule {
            allows,
            encoded: pattern,
            pattern: value.to_owned(),
            line,
        });
        let end = robots.rules.len();
        if let Some(group) = robots.groups.last_mut() {
            group.rules.end = end;
        }
    }

    fn crawl_delay(&mut self, value: &str) {
        let Some(group) = self.robots.groups.last_mut() else {
            return;
        };
        self.naming = false;
        if let Some(said) = delay(value) {
            group.delay = Some(group.delay.map_or(said, |held| held.max(said)));
        }
    }
}
