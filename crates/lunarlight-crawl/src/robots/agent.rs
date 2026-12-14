//! The rules of a robots.txt that apply to one crawler, and what they say
//! of a path.

use std::time::Duration;

use super::{Availability, Group, Name, Robots, Rule};
use crate::path::{encoded, matches};

/// The path of the robots.txt itself, as it is matched: RFC 9309 always
/// allows it.
const ROBOTS_TXT: &str = "/robots.txt";

/// Which groups of a robots.txt apply to a crawler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Grouping {
    /// As RFC 9309's section 2.2.1 has it: the groups that name the
    /// crawler, merged into one, or, where none does, the groups of `*`.
    /// A group of its own is all a crawler is told, so a site that gives a
    /// crawler a few rules of its own lets it go wherever they do not say.
    #[default]
    Named,
    /// The groups that name the crawler and the groups of `*`, merged into
    /// one, as some crawlers read a file: a site that gives a crawler a few
    /// `Allow` rules of its own and closes the rest with `User-agent: *` and
    /// `Disallow: /` is read as closed but for those.
    Merged,
}

impl Grouping {
    /// Its name, in `snake_case`, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Named => "named",
            Self::Merged => "merged",
        }
    }
}

/// What a robots.txt says of a path, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Verdict<'r> {
    /// A rule matched, the most specific of those that did: the one with
    /// the most bytes, an `Allow` before a `Disallow` of as many. The path
    /// is allowed where it is an `Allow`.
    Matched(&'r Rule),
    /// No rule matched, so the path is allowed.
    Unmatched,
    /// The path is `/robots.txt`, which RFC 9309 always allows.
    RobotsTxt,
    /// There is no robots.txt, so the path is allowed.
    Unavailable,
    /// The robots.txt could not be reached, so the path is disallowed.
    Unreachable,
    /// The path is longer than [`Limits::most_path_bytes`](crate::Limits::most_path_bytes),
    /// so it is disallowed rather than matched in part.
    TooLong,
    /// The rules took every step of
    /// [`Limits::most_steps`](crate::Limits::most_steps) before they
    /// were all matched, so the path is disallowed: a rule not matched to
    /// its end might have been the one that disallows it.
    Spent,
}

impl<'r> Verdict<'r> {
    /// Whether the path may be fetched.
    #[must_use]
    pub const fn allowed(&self) -> bool {
        match self {
            Self::Matched(rule) => rule.allows(),
            Self::Unmatched | Self::RobotsTxt | Self::Unavailable => true,
            Self::Unreachable | Self::TooLong | Self::Spent => false,
        }
    }

    /// Its name, in `snake_case`, the same in every language.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Matched(_) => "matched",
            Self::Unmatched => "unmatched",
            Self::RobotsTxt => "robots_txt",
            Self::Unavailable => "unavailable",
            Self::Unreachable => "unreachable",
            Self::TooLong => "too_long",
            Self::Spent => "spent",
        }
    }

    /// The rule that decided, where one did.
    #[must_use]
    pub const fn rule(&self) -> Option<&'r Rule> {
        match self {
            Self::Matched(rule) => Some(*rule),
            _ => None,
        }
    }
}

/// The rules of a robots.txt that apply to one crawler, from
/// [`Robots::agent`]: those of the groups that apply to it, in the order
/// the file writes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent<'r> {
    robots: &'r Robots,
    groups: Vec<&'r Group>,
    named: bool,
    delay: Option<u64>,
}

impl<'r> Agent<'r> {
    /// The groups of `robots` that apply to the crawler whose product token
    /// is `token`, in lower case, gathered as `grouping` says.
    pub(super) fn new(robots: &'r Robots, token: &str, grouping: Grouping) -> Self {
        let names = |group: &Group| {
            !token.is_empty()
                && group
                    .names
                    .iter()
                    .any(|name| matches!(name, Name::Product(held) if held == token))
        };
        let star = |group: &Group| group.names.contains(&Name::Star);
        let any_named = robots.groups.iter().any(names);
        let groups: Vec<&Group> = robots
            .groups
            .iter()
            .filter(|&group| match grouping {
                Grouping::Named if any_named => names(group),
                Grouping::Named => star(group),
                Grouping::Merged => names(group) || star(group),
            })
            .collect();
        let delay = groups.iter().filter_map(|group| group.delay).max();
        Self {
            robots,
            groups,
            named: any_named,
            delay,
        }
    }

    /// Whether a group names the crawler, rather than the crawler being
    /// told only what `*` is.
    #[must_use]
    pub const fn named(&self) -> bool {
        self.named
    }

    /// How long to wait between two requests: the largest crawl delay of
    /// the groups that apply, where one says any.
    #[must_use]
    pub fn crawl_delay(&self) -> Option<Duration> {
        self.delay.map(Duration::from_millis)
    }

    /// What the rules say of `path`, the path of an address and its query,
    /// as the request asks for it: `/shop/cart?id=1`. An empty path is
    /// `/`.
    ///
    /// The path is percent-encoded as RFC 9309 compares it, and held to
    /// [`Limits::most_path_bytes`](crate::Limits::most_path_bytes). Each
    /// rule is matched with one place to go back to, so it costs at most
    /// its length times the path's, and every rule together at most
    /// [`Limits::most_steps`](crate::Limits::most_steps).
    #[must_use]
    pub fn check(&self, path: &str) -> Verdict<'r> {
        match self.robots.availability {
            Availability::Unreachable => return Verdict::Unreachable,
            Availability::Unavailable => return Verdict::Unavailable,
            Availability::Read => {}
        }
        let limits = self.robots.limits;
        // The encoding stops just past the longer of the bound and
        // `/robots.txt`: one it stops is longer than both, so it is
        // neither the robots.txt nor a path that is answered, and the
        // rest of a long path is never encoded.
        let most = limits.most_path_bytes().max(ROBOTS_TXT.len());
        let path = encoded(if path.is_empty() { "/" } else { path }, true, most);
        if path == ROBOTS_TXT {
            return Verdict::RobotsTxt;
        }
        if path.len() > limits.most_path_bytes() {
            return Verdict::TooLong;
        }
        let mut left = limits.most_steps();
        let mut best: Option<&'r Rule> = None;
        let robots = self.robots;
        let rules = self
            .groups
            .iter()
            .flat_map(|group| robots.rules.get(group.rules.clone()).unwrap_or_default());
        for rule in rules {
            let Some(matched) = matches(&rule.encoded, path.as_bytes(), &mut left) else {
                return Verdict::Spent;
            };
            let better = best.is_none_or(|held| {
                rule.octets() > held.octets()
                    || (rule.octets() == held.octets() && rule.allows && !held.allows)
            });
            if matched && better {
                best = Some(rule);
            }
        }
        best.map_or(Verdict::Unmatched, Verdict::Matched)
    }

    /// Whether the crawler may fetch `path`: whether
    /// [`check`](Self::check) says it is [`allowed`](Verdict::allowed).
    #[must_use]
    pub fn allows(&self, path: &str) -> bool {
        self.check(path).allowed()
    }
}
