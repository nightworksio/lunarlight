//! `Lunarlight\Crawl\Limits`: how much of a robots.txt and of a sitemap is
//! read, and how much work one question of a robots.txt may cost.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::failure;
use crate::php::whole;

/// How much of a robots.txt and of a sitemap is read, and how much work
/// one question of a robots.txt may cost.
///
/// Both files are written by the site a crawler visits, which may be the
/// site that least wants it to come, so each is read as a stranger's text.
/// A rule past its bounds is not read, and `Robots::$skipped` counts it; a
/// path past its bound, or a question that spends its steps, is answered
/// as disallowed. A sitemap past its bytes or its entries is refused whole.
/// Every count of bytes is of UTF-8.
#[php_class]
#[php(name = "Lunarlight\\Crawl\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(pub(super) lunarlight_crawl::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of a robots.txt that are read, unless the limits say
    /// otherwise: 500 KiB, as RFC 9309 asks a crawler to read at least.
    const MOST_BYTES: i64 = 512_000;

    /// The most rules of a robots.txt that are read, every group's
    /// together, unless the limits say otherwise.
    const MOST_RULES: i64 = 10_000;

    /// The most bytes of a rule's pattern, percent-encoded as it is
    /// matched, unless the limits say otherwise.
    const MOST_RULE_BYTES: i64 = 2048;

    /// The most wildcards of a rule, unless the limits say otherwise.
    const MOST_WILDCARDS: i64 = 16;

    /// The most bytes of a path asked about, percent-encoded as it is
    /// matched, unless the limits say otherwise.
    const MOST_PATH_BYTES: i64 = 4096;

    /// The most steps one question of a robots.txt takes, every rule's
    /// together, unless the limits say otherwise.
    const MOST_STEPS: i64 = 1_000_000;

    /// The most bytes of a sitemap, as the sitemap protocol has it: 50 MiB.
    const MOST_SITEMAP_BYTES: i64 = 52_428_800;

    /// The most entries of a sitemap, as the sitemap protocol has it.
    const MOST_ENTRIES: i64 = 50_000;

    /// The reader's own limits, each its `MOST_` constant.
    pub fn __construct() -> Self {
        Self(lunarlight_crawl::Limits::new())
    }

    /// The same limits, reading at most `bytes` bytes of a robots.txt, its
    /// byte order mark left out. The lines past them are not read, nor the
    /// line they cut.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn bytes(&self, bytes: i64) -> PhpResult<Self> {
        Ok(Self(self.0.bytes(bound(bytes)?)))
    }

    /// The same limits, reading at most `rules` rules of a robots.txt.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `rules` is below 0.
    pub fn rules(&self, rules: i64) -> PhpResult<Self> {
        Ok(Self(self.0.rules(bound(rules)?)))
    }

    /// The same limits, reading a rule only where its pattern is at most
    /// `bytes` long, once it is percent-encoded as it is matched.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn rule_bytes(&self, bytes: i64) -> PhpResult<Self> {
        Ok(Self(self.0.rule_bytes(bound(bytes)?)))
    }

    /// The same limits, reading a rule only where it has at most
    /// `wildcards` wildcards.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `wildcards` is below 0.
    pub fn wildcards(&self, wildcards: i64) -> PhpResult<Self> {
        Ok(Self(self.0.wildcards(bound(wildcards)?)))
    }

    /// The same limits, disallowing a path longer than `bytes` once it is
    /// percent-encoded, rather than matching it in part.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn path_bytes(&self, bytes: i64) -> PhpResult<Self> {
        Ok(Self(self.0.path_bytes(bound(bytes)?)))
    }

    /// The same limits, a question taking at most `steps` steps of the
    /// matcher, every rule's together, and disallowing the path past them.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `steps` is below 0.
    pub fn steps(&self, steps: i64) -> PhpResult<Self> {
        Ok(Self(self.0.steps(bound(steps)?)))
    }

    /// The same limits, refusing a sitemap of more than `bytes` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn sitemap_bytes(&self, bytes: i64) -> PhpResult<Self> {
        Ok(Self(self.0.sitemap_bytes(bound(bytes)?)))
    }

    /// The same limits, refusing a sitemap of more than `entries` entries,
    /// those without an address among them.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `entries` is below 0.
    pub fn entries(&self, entries: i64) -> PhpResult<Self> {
        Ok(Self(self.0.entries(bound(entries)?)))
    }

    /// The most bytes of a robots.txt that are read.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// The most rules of a robots.txt that are read.
    pub fn most_rules(&self) -> i64 {
        whole(self.0.most_rules())
    }

    /// The most bytes of a rule that is read.
    pub fn most_rule_bytes(&self) -> i64 {
        whole(self.0.most_rule_bytes())
    }

    /// The most wildcards of a rule that is read.
    pub fn most_wildcards(&self) -> i64 {
        whole(self.0.most_wildcards())
    }

    /// The most bytes of a path that is matched.
    pub fn most_path_bytes(&self) -> i64 {
        whole(self.0.most_path_bytes())
    }

    /// The most steps of one question.
    pub fn most_steps(&self) -> i64 {
        whole(self.0.most_steps())
    }

    /// The most bytes of a sitemap that is read.
    pub fn most_sitemap_bytes(&self) -> i64 {
        whole(self.0.most_sitemap_bytes())
    }

    /// The most entries of a sitemap that is read.
    pub fn most_entries(&self) -> i64 {
        whole(self.0.most_entries())
    }
}

impl Limits {
    /// The limits PHP handed over, or the reader's own where it handed none.
    pub(super) fn or_own(limits: Option<&Self>) -> lunarlight_crawl::Limits {
        limits.map_or_else(lunarlight_crawl::Limits::new, |limits| limits.0)
    }
}

/// `given` as a bound, which is a count from 0.
fn bound(given: i64) -> PhpResult<usize> {
    let below = failure::value_error(format!("a limit is a count from 0, not {given}"));
    usize::try_from(given).or(Err(below))
}
