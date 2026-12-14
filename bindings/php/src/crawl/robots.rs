//! `Lunarlight\Crawl\Robots`, the `Agent` a crawler is told by it, each
//! `Rule` and the `Verdict` it gives a path, with the enums
//! `Availability`, `Grouping` and `By`.

use std::sync::Arc;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::Limits;
use crate::number::whole;
use crate::thrown::made_by_factories;

/// Whether a robots.txt was read, and if not, what its answer means, as
/// RFC 9309's section 2.3.1 reads the status of the answer to
/// `/robots.txt`, by the name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Crawl\\Availability")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// The answer was a success, and its text was read.
    #[php(value = "read")]
    Read,
    /// The answer was a 4xx other than 429, or a redirect the caller did
    /// not follow to its end: there is no robots.txt, and every path is
    /// allowed.
    #[php(value = "unavailable")]
    Unavailable,
    /// The answer was a 5xx, a 429, or none at all: the site cannot say
    /// what it allows, and every path is disallowed.
    #[php(value = "unreachable")]
    Unreachable,
}

impl Availability {
    /// The case of the crate's `availability`.
    const fn of(availability: lunarlight_crawl::Availability) -> Self {
        match availability {
            lunarlight_crawl::Availability::Read => Self::Read,
            lunarlight_crawl::Availability::Unavailable => Self::Unavailable,
            lunarlight_crawl::Availability::Unreachable => Self::Unreachable,
        }
    }
}

/// Which groups of a robots.txt apply to a crawler, by the name each has
/// in every language.
#[php_enum]
#[php(name = "Lunarlight\\Crawl\\Grouping")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    /// As RFC 9309's section 2.2.1 has it: the groups that name the
    /// crawler, merged into one, or, where none does, the groups of `*`.
    #[php(value = "named")]
    Named,
    /// The groups that name the crawler and the groups of `*` together, as
    /// some crawlers read a file: a site that gives a crawler a few `Allow`
    /// rules of its own and closes the rest with `User-agent: *` and
    /// `Disallow: /` is read as closed but for those.
    #[php(value = "merged")]
    Merged,
}

impl Grouping {
    /// The crate's grouping this case is.
    const fn read(self) -> lunarlight_crawl::Grouping {
        match self {
            Self::Named => lunarlight_crawl::Grouping::Named,
            Self::Merged => lunarlight_crawl::Grouping::Merged,
        }
    }
}

/// Why a `Verdict` says what it says, by the name each has in every
/// language.
#[php_enum]
#[php(name = "Lunarlight\\Crawl\\By")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// A rule matched, the most specific of those that did, and decides.
    #[php(value = "matched")]
    Matched,
    /// No rule matched, so the path is allowed.
    #[php(value = "unmatched")]
    Unmatched,
    /// The path is `/robots.txt`, which is always allowed.
    #[php(value = "robots_txt")]
    RobotsTxt,
    /// There is no robots.txt, so the path is allowed.
    #[php(value = "unavailable")]
    Unavailable,
    /// The robots.txt could not be fetched, so the path is disallowed.
    #[php(value = "unreachable")]
    Unreachable,
    /// The path is longer than `Limits::mostPathBytes()`, so it is
    /// disallowed rather than matched in part.
    #[php(value = "too_long")]
    TooLong,
    /// The rules took every step of `Limits::mostSteps()` before they were
    /// all matched, so the path is disallowed.
    #[php(value = "spent")]
    Spent,
}

/// A rule of a group: a path it allows or disallows. Only the extension
/// makes one.
#[php_class]
#[php(name = "Lunarlight\\Crawl\\Rule")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct Rule {
    allows: bool,
    pattern: String,
    line: usize,
}

#[php_impl]
impl Rule {
    /// Whether it is an `Allow`, rather than a `Disallow`.
    #[php(getter)]
    pub fn get_allows(&self) -> bool {
        self.allows
    }

    /// Its pattern as the file writes it, its white space trimmed.
    #[php(getter)]
    pub fn get_pattern(&self) -> String {
        self.pattern.clone()
    }

    /// The line of the file it is on, counted from 1.
    #[php(getter)]
    pub fn get_line(&self) -> i64 {
        whole(self.line)
    }
}

impl Rule {
    /// The crate's `rule`.
    fn of(rule: &lunarlight_crawl::Rule) -> Self {
        Self {
            allows: rule.allows(),
            pattern: rule.pattern().to_owned(),
            line: rule.line(),
        }
    }
}

/// What a robots.txt says of a path, and why. Only the extension makes
/// one.
#[php_class]
#[php(name = "Lunarlight\\Crawl\\Verdict")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Verdict {
    allowed: bool,
    by: By,
    rule: Option<Rule>,
}

/// A path disallowed, as by a robots.txt that could not be fetched: what
/// an object PHP makes with no constructor holds, which PHP never makes of
/// a final class of an extension.
impl Default for Verdict {
    fn default() -> Self {
        Self {
            allowed: false,
            by: By::Unreachable,
            rule: None,
        }
    }
}

#[php_impl]
impl Verdict {
    /// Whether the crawler may fetch the path.
    #[php(getter)]
    pub fn get_allowed(&self) -> bool {
        self.allowed
    }

    /// Why.
    #[php(getter)]
    pub fn get_by(&self) -> By {
        self.by
    }

    /// The rule that decided, for `By::Matched` alone.
    #[php(getter)]
    pub fn get_rule(&self) -> Option<Rule> {
        self.rule.clone()
    }
}

impl Verdict {
    /// The crate's `verdict`.
    fn of(verdict: lunarlight_crawl::Verdict<'_>) -> Self {
        let by = match verdict {
            lunarlight_crawl::Verdict::Matched(_) => By::Matched,
            lunarlight_crawl::Verdict::Unmatched => By::Unmatched,
            lunarlight_crawl::Verdict::RobotsTxt => By::RobotsTxt,
            lunarlight_crawl::Verdict::Unavailable => By::Unavailable,
            lunarlight_crawl::Verdict::Unreachable => By::Unreachable,
            lunarlight_crawl::Verdict::TooLong => By::TooLong,
            lunarlight_crawl::Verdict::Spent => By::Spent,
        };
        Self {
            allowed: verdict.allowed(),
            by,
            rule: verdict.rule().map(Rule::of),
        }
    }
}

/// The rules of a robots.txt that apply to one crawler, from
/// `Robots::agent()`. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Crawl\\Agent")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Agent {
    robots: Arc<lunarlight_crawl::Robots>,
    agent: String,
    grouping: lunarlight_crawl::Grouping,
}

/// A crawler of a robots.txt that could not be fetched, so that every path
/// is disallowed: what an object PHP makes with no constructor holds, which
/// PHP never makes of a final class of an extension.
impl Default for Agent {
    fn default() -> Self {
        Self {
            robots: Arc::new(lunarlight_crawl::Robots::unreachable()),
            agent: String::new(),
            grouping: lunarlight_crawl::Grouping::Named,
        }
    }
}

#[php_impl]
impl Agent {
    /// Whether a group names the crawler, rather than its rules being
    /// those of `*` alone.
    #[php(getter)]
    pub fn get_named(&self) -> bool {
        self.asked().named()
    }

    /// How long to wait between two requests, in milliseconds: the largest
    /// crawl delay of the groups that apply, or `null` where none says one.
    #[php(getter)]
    pub fn get_crawl_delay(&self) -> Option<i64> {
        let delay = self.asked().crawl_delay();
        delay.map(|delay| i64::try_from(delay.as_millis()).unwrap_or(i64::MAX))
    }

    /// What the rules say of `path`, the path of an address and its query,
    /// as the request asks for it: `/shop/cart?id=1`. An empty path is `/`.
    /// Each rule is matched with one place to go back to, so it costs at
    /// most its length times the path's, and every rule together at most
    /// `Limits::mostSteps()`. A path is bytes, as a crawler lifts it from
    /// a page, each piece that is not UTF-8 read as U+FFFD.
    pub fn check(&self, path: BinarySlice<u8>) -> Verdict {
        Verdict::of(self.asked().check(&String::from_utf8_lossy(path.into())))
    }

    /// Whether the crawler may fetch `path`: whether `check()` says it is
    /// allowed.
    pub fn allows(&self, path: BinarySlice<u8>) -> bool {
        self.asked().allows(&String::from_utf8_lossy(path.into()))
    }
}

impl Agent {
    /// The crate's crawler, gathered again from the file: its groups are
    /// borrowed from it, which PHP's object cannot hold.
    fn asked(&self) -> lunarlight_crawl::Agent<'_> {
        self.robots.agent(&self.agent, self.grouping)
    }
}

/// A robots.txt, read: its groups and their rules, the sitemaps it names,
/// and whether it was read at all. Only its factories make one.
#[php_class]
#[php(name = "Lunarlight\\Crawl\\Robots")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Robots(Arc<lunarlight_crawl::Robots>);

/// A robots.txt that could not be fetched, so that every path is
/// disallowed: what an object PHP makes with no constructor holds, which
/// PHP never makes of a final class of an extension.
impl Default for Robots {
    fn default() -> Self {
        Self(Arc::new(lunarlight_crawl::Robots::unreachable()))
    }
}

#[php_impl]
impl Robots {
    /// The robots.txt `text`, the bytes it was fetched as, read within
    /// `limits`, or the reader's own. A byte order mark at its start is
    /// passed over, and bytes that are not UTF-8 are read as U+FFFD. The
    /// text is read up to the last line end within its first
    /// `Limits::mostBytes()`, and `$cut` says when it went on past them.
    pub fn read(text: BinarySlice<u8>, limits: Option<&Limits>) -> Self {
        let text = String::from_utf8_lossy(text.into());
        Self(Arc::new(lunarlight_crawl::Robots::read(
            &text,
            Limits::or_own(limits),
        )))
    }

    /// What the answer to `/robots.txt` says, by its `status` and its
    /// `text`, as RFC 9309's section 2.3.1 reads it: a 2xx is read, a 3xx
    /// the caller did not follow to its end and a 4xx other than 429 are
    /// `Availability::Unavailable`, and a 429, a 5xx and any other number
    /// `Availability::Unreachable`.
    pub fn answered(status: i64, text: BinarySlice<u8>, limits: Option<&Limits>) -> Self {
        // A number that is no status of HTTP's is any other status.
        let status = u16::try_from(status).unwrap_or(0);
        let text = String::from_utf8_lossy(text.into());
        let robots = lunarlight_crawl::Robots::answered(status, &text, Limits::or_own(limits));
        Self(Arc::new(robots))
    }

    /// A robots.txt that got no answer at all, a refused connection or a
    /// time out: `Availability::Unreachable`, so every path is disallowed.
    pub fn unreachable() -> Self {
        Self(Arc::new(lunarlight_crawl::Robots::unreachable()))
    }

    /// A robots.txt there is none of: `Availability::Unavailable`, so every
    /// path is allowed.
    pub fn unavailable() -> Self {
        Self(Arc::new(lunarlight_crawl::Robots::unavailable()))
    }

    /// Whether it was read, and if not, what its answer means.
    #[php(getter)]
    pub fn get_availability(&self) -> Availability {
        Availability::of(self.0.availability())
    }

    /// The addresses its `Sitemap` lines give, in order, each as it is
    /// written.
    #[php(getter)]
    pub fn get_sitemaps(&self) -> Vec<String> {
        self.0.sitemaps().to_vec()
    }

    /// Whether the text went on past `Limits::mostBytes()`, and was read to
    /// its last whole line within them.
    #[php(getter)]
    pub fn get_cut(&self) -> bool {
        self.0.cut()
    }

    /// How many rules were not read, each past a bound of the limits.
    #[php(getter)]
    pub fn get_skipped(&self) -> i64 {
        whole(self.0.skipped())
    }

    /// The rules that apply to the crawler whose product token `agent`
    /// starts with, gathered as `grouping` says, or as RFC 9309 gathers
    /// them, `Grouping::Named`, where it says nothing. The token is bytes,
    /// each piece that is not UTF-8 read as U+FFFD.
    pub fn agent(&self, agent: BinarySlice<u8>, grouping: Option<Grouping>) -> Agent {
        let grouping = grouping.map_or(lunarlight_crawl::Grouping::Named, Grouping::read);
        Agent {
            robots: Arc::clone(&self.0),
            agent: String::from_utf8_lossy(agent.into()).into_owned(),
            grouping,
        }
    }

    /// Whether the crawler `agent` may fetch `path`, the groups gathered as
    /// RFC 9309 gathers them. Each is bytes, as `agent()` and
    /// `Agent::check()` take them.
    pub fn allows(&self, agent: BinarySlice<u8>, path: BinarySlice<u8>) -> bool {
        let agent = String::from_utf8_lossy(agent.into());
        self.0.allows(&agent, &String::from_utf8_lossy(path.into()))
    }
}
