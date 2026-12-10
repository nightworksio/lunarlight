//! Text that only a credential is written as.

use std::ops::Range;
use std::sync::LazyLock;

use regex::bytes::{Regex, RegexBuilder};

use crate::block;
use crate::error::RuleError;

mod syntax;

/// The shapes that ship: a name, a pattern, and for some a proof.
///
/// Each is anchored on a prefix that only a credential carries, so an ordinary
/// line is never touched. Where the prefix is also written in prose or in a
/// program's own names (`Basic`, `sk_test_` at the end of `task_test_`), the
/// proof is what tells a random value from a word.
///
/// The patterns are written so that Rust, PCRE and JavaScript read them alike:
/// no flags, no look-around, no `\w`, `\s` or `\b`, whose members differ, and
/// no bounded count over a class that holds more than ASCII. That is why a
/// word in any case is spelled out.
///
/// They read in linear time in all three, also where PCRE and JavaScript go
/// back to try another way and Rust does not. A place where a search may start
/// and fail reads no further than the next such place: a value stops at what
/// begins another, and a proof is asked only where a match begins.
///
/// None of them has a word boundary in front. One would let a token through
/// wherever it follows an escape: in `token%3D…` and in a literal `\n…` the
/// character before the token is a letter. Where a token's own characters could
/// begin another one, as in a run of `eyJ`, the escapes are named instead.
pub(crate) const SHAPES: &[(&str, &str, Option<&str>)] = &[
    // The one shape that goes on past its line. `block` reads it, and this is
    // where it begins.
    (block::NAME, block::PATTERN, None),
    // The header, as a line and as a pair in JSON or a dumped map. What
    // follows the scheme goes whatever it looks like.
    (
        "authorization",
        r#"[Aa][Uu][Tt][Hh][Oo][Rr][Ii][Zz][Aa][Tt][Ii][Oo][Nn][\]\\"' \t]*[:=][>\[\\"' \t]*(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([^\x00-\x20"'\\]+)"#,
        None,
    ),
    // Without the header's name, `Basic` and `bearer` are English words and
    // what follows is usually another one.
    (
        "scheme",
        r"(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([A-Za-z0-9._~+/=|-]{8,})",
        Some(RANDOM),
    ),
    // A connection string carries its password in front of the host, which no
    // key reaches. Up to the last `@` of the authority, because that is the
    // one every client splits on.
    (
        "login",
        r#"://([^\x00-\x20/?#:@"<>]*:[^\x00-\x20/?#"<>]+)@"#,
        None,
    ),
    // What an OAuth client is given for a token, and what signs a link. Both are
    // ordinary words outside a query or a form, so one of its signs is asked for.
    (
        "query",
        r"[?&](?:[Cc]ode|[Ss]ig(?:nature)?)=([A-Za-z0-9._~%+/=*-]{16,})",
        Some(RANDOM),
    ),
    (
        "query",
        r"(?:code|sig(?:nature)?)=([A-Za-z0-9._~%+/*-]{16,}=*)&",
        Some(RANDOM),
    ),
    (
        "netrc",
        r#"machine[ \t]+[^ \t]+[ \t]+login[ \t]+[^ \t]+[ \t]+password[ \t]+([^ \t"'\\]+)"#,
        None,
    ),
    // A JWT: a header of JSON, so `eyJ`, and either a payload and a
    // signature, or the four parts of an encrypted one, whose encrypted key is
    // empty where the key was agreed beforehand. The longer is tried first, so
    // that no part of an encrypted one is left showing.
    (
        "jwt",
        r"(?:^|[^A-Za-z0-9_-]|\\[nrt]|%[0-9A-Fa-f]{2})(eyJ[A-Za-z0-9_-]{10,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+|[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}))",
        None,
    ),
    (
        "github",
        r"gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}",
        None,
    ),
    ("gitlab", r"glpat-[A-Za-z0-9._-]{20,}", None),
    (
        "google",
        r"ya29\.[A-Za-z0-9._-]{10,}|GOCSPX-[A-Za-z0-9_-]{10,}|AIza[A-Za-z0-9_-]{30,}",
        None,
    ),
    ("slack", r"xox[abeoprs]-[A-Za-z0-9-]{10,}", None),
    (
        "stripe",
        r"(?:[rs]k_(?:live|test)|whsec)_[A-Za-z0-9+/=]{10,}",
        Some(RANDOM),
    ),
    (
        "aws",
        r"A(?:KIA|SIA)[A-Z0-9]{16,}",
        Some(r"^A(?:KIA|SIA)[A-Z]*[0-9]"),
    ),
    // A signed token of `lunarlight-token`'s form. Its first part, `llt1`, is
    // there for scanners to find, and every part after it is held to the form,
    // so a dotted name that starts with it is left alone.
    (
        "lunarlight_token",
        r"llt1\.[A-Za-z0-9_-]{1,64}\.[A-Za-z0-9_-]{1,64}\.(?:0|[1-9][0-9]{0,10})\.[1-9][0-9]{0,10}\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{0,171}\.[A-Za-z0-9_-]{43,86}",
        None,
    ),
];

/// What a random value has and a word does not: a digit beside a letter, or
/// capitals inside it more than once. Once is how a product is spelled.
pub(crate) const RANDOM: &str = r"[0-9][A-Za-z]|[A-Za-z][0-9]|[a-z][A-Z].*[a-z][A-Z]";

/// The shapes that ship, compiled the first time they are asked for and once
/// for the whole process.
static STANDARD: LazyLock<Result<Vec<Shape>, RuleError>> = LazyLock::new(|| {
    SHAPES
        .iter()
        .map(|(name, pattern, proof)| {
            let shape = Shape::new(name, pattern)?;
            proof.map_or(Ok(shape.clone()), |proof| shape.proven_by(proof))
        })
        .collect()
});

/// Text that only a credential is written as, as a pattern.
///
/// The pattern is read within one line and never across a line break or a
/// marker, over bytes, with classes that are ASCII. (A private key, which ships,
/// is the one that goes on.) Its first group is what is removed, so that what is
/// around it stays readable; without a group, all of the match is. One search
/// takes time linear in the line, whatever the pattern. One that has to look far past what it removes,
/// such as `a.*b|a`, does so for everything it removes.
///
/// A pattern keeps to what the Rust, PCRE and JavaScript engines read alike,
/// and is refused, as [`RuleError::Pattern`], where it does not:
///
/// - characters, which are matched as their UTF-8 bytes;
/// - `.` for any byte but a line break, and `^` and `$` for the start and the
///   end of the text, with no count after them;
/// - the escapes `\d`, `\w` and `\s` in their ASCII sense, `\t`, `\n`, `\v`,
///   `\f`, `\r`, `\xHH`, and a backslash before an ASCII sign to mean the sign;
/// - classes `[…]` and `[^…]` of ASCII characters, ranges and those escapes,
///   with no `[` within and no `&&`, `--` or `~~`;
/// - groups `(…)` and `(?:…)`, and `|` between alternatives;
/// - `*`, `+`, `?`, `{n}`, `{n,}` and `{n,m}`, each also with `?` after it.
///
/// Refused are flags such as `(?i)`, look-around, back-references, named
/// groups, `\b`, `\D`, `\W`, `\S`, `\x{…}` and other escapes, a count of a
/// count such as `a**`, `{,n}`, POSIX classes, characters past ASCII within a
/// class, groups more than 100 deep, and a pattern that makes more than 1 800
/// steps when its counts are written out, such as `(?:a{900}){3}`. A step is
/// a byte or a class, an anchor, an alternative, and what a count or a
/// group that captures adds.
///
/// A shape is compiled when it is made, and cloning one shares what was
/// compiled.
#[derive(Debug, Clone)]
pub struct Shape {
    name: String,
    pattern: Regex,
    proof: Option<Regex>,
    /// Whether what it finds may go on past its line.
    block: bool,
}

impl Shape {
    /// The shape `name`, which is what a report calls it, matched by
    /// `pattern`.
    ///
    /// The pattern of the private key that ships is the private key, whatever
    /// the shape is called: what it finds goes on to the key's end.
    ///
    /// # Errors
    ///
    /// [`RuleError::Pattern`] where `pattern` cannot be read.
    pub fn new(name: &str, pattern: &str) -> Result<Self, RuleError> {
        Ok(Self {
            name: name.to_owned(),
            pattern: read(name, pattern)?,
            proof: None,
            block: pattern == block::PATTERN,
        })
    }

    /// The same shape, firing only where `proof` is found in what it would
    /// remove.
    ///
    /// The second look a pattern without look-ahead cannot take: `Basic` and
    /// eight letters is a header in one line and `Basic subscription` in the
    /// next.
    ///
    /// # Errors
    ///
    /// [`RuleError::Pattern`] where `proof` cannot be read.
    pub fn proven_by(self, proof: &str) -> Result<Self, RuleError> {
        let proof = Some(read(&self.name, proof)?);
        Ok(Self { proof, ..self })
    }

    /// The shapes that ship, for a list that adds to them or leaves some out.
    ///
    /// # Errors
    ///
    /// [`RuleError::Pattern`], which none of them is: it is answered rather
    /// than hidden, because a shape left out in silence is a leak.
    pub fn standard() -> Result<Vec<Self>, RuleError> {
        STANDARD.clone()
    }

    /// What a report calls it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn is_block(&self) -> bool {
        self.block
    }

    /// Where in `line` there is something to remove.
    ///
    /// Each search goes on from where the last one ended, so together they are
    /// linear as long as none looks further than it removes. No shape that ships
    /// does, and their tests count it.
    pub(crate) fn found(&self, line: &[u8]) -> impl Iterator<Item = Range<usize>> {
        self.pattern
            .captures_iter(line)
            .filter_map(|found| found.get(1).or_else(|| found.get(0)))
            .filter(|found| !found.is_empty() && self.proves(found.as_bytes()))
            .map(|found| found.range())
    }

    fn proves(&self, found: &[u8]) -> bool {
        self.proof
            .as_ref()
            .is_none_or(|proof| proof.is_match(found))
    }
}

/// A shape's `pattern`, read as every engine reads it, and compiled.
fn read(name: &str, pattern: &str) -> Result<Regex, RuleError> {
    let written = syntax::written(pattern).map_err(|reason| RuleError::Pattern {
        name: name.to_owned(),
        reason,
    })?;
    compiled(name, &written)
}

/// `pattern` compiled without Unicode, so a class means the same here as it
/// does in PCRE and in JavaScript without their `u` flags, and no table of
/// Unicode's is carried to a Worker.
pub(crate) fn compiled(name: &str, pattern: &str) -> Result<Regex, RuleError> {
    RegexBuilder::new(pattern)
        .unicode(false)
        .build()
        .map_err(|error| RuleError::Pattern {
            name: name.to_owned(),
            reason: error.to_string(),
        })
}

#[cfg(test)]
mod tests;
